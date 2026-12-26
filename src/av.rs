//! Antivirus ligero: firmas SHA-256, motor AMSI del equipo y heurística propia.
use crate::sys;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Level {
    Malware,
    Suspicious,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Fate {
    #[default]
    Pending,
    Quarantined,
    Ignored,
    Failed(String),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finding {
    pub path: PathBuf,
    pub level: Level,
    pub reasons: Vec<String>,
    pub fate: Fate,
}

// ───────── AMSI: consulta al antivirus instalado (Defender u otro)
pub struct Amsi {
    ctx: windows_sys::Win32::System::Antimalware::HAMSICONTEXT,
}
unsafe impl Send for Amsi {}
impl Amsi {
    pub fn new() -> Option<Amsi> {
        let mut ctx = std::ptr::null_mut();
        let r = unsafe { windows_sys::Win32::System::Antimalware::AmsiInitialize(sys::wide("Colibri").as_ptr(), &mut ctx) };
        (r >= 0 && !ctx.is_null()).then_some(Amsi { ctx })
    }
    /// Some(true) = malware, Some(false) = limpio, None = sin motor disponible
    pub fn scan(&self, data: &[u8], name: &str) -> Option<bool> {
        if data.is_empty() {
            return Some(false);
        }
        let mut res = 0;
        let r = unsafe {
            windows_sys::Win32::System::Antimalware::AmsiScanBuffer(
                self.ctx,
                data.as_ptr() as *const _,
                data.len() as u32,
                sys::wide(name).as_ptr(),
                std::ptr::null_mut(),
                &mut res,
            )
        };
        (r >= 0).then_some(res >= 32768)
    }
}
impl Drop for Amsi {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::System::Antimalware::AmsiUninitialize(self.ctx) }
    }
}

/// Firma digital Authenticode válida y de confianza
pub fn signed(p: &Path) -> bool {
    use windows_sys::Win32::Security::WinTrust::*;
    unsafe {
        let w = sys::wide(&p.to_string_lossy());
        let mut fi: WINTRUST_FILE_INFO = std::mem::zeroed();
        fi.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
        fi.pcwszFilePath = w.as_ptr();
        let mut d: WINTRUST_DATA = std::mem::zeroed();
        d.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
        d.dwUIChoice = WTD_UI_NONE;
        d.fdwRevocationChecks = WTD_REVOKE_NONE;
        d.dwUnionChoice = WTD_CHOICE_FILE;
        d.Anonymous.pFile = &mut fi;
        d.dwStateAction = WTD_STATEACTION_VERIFY;
        d.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
        let mut g = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let r = WinVerifyTrust(std::ptr::null_mut(), &mut g, &mut d as *mut _ as *mut _);
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(std::ptr::null_mut(), &mut g, &mut d as *mut _ as *mut _);
        r == 0
    }
}

// ───────── Firmas propias
#[derive(Default)]
pub struct Sigs {
    hashes: HashSet<[u8; 32]>,
}
fn hex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    let mut o = [0; 32];
    for (i, b) in o.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(o)
}
/// SHA-256 del archivo de prueba estándar EICAR
const EICAR: &str = "275a021bbfb6489e54d471899f7db9d1663fc695ec2fe2a2c4538aabf651fd0f";
fn sig_path() -> PathBuf {
    sys::data_dir().join("firmas.txt")
}
impl Sigs {
    pub fn load() -> Sigs {
        let mut s = Sigs::default();
        s.hashes.insert(hex32(EICAR).unwrap());
        if let Ok(t) = std::fs::read_to_string(sig_path()) {
            s.add(&t);
        }
        s
    }
    pub fn add(&mut self, text: &str) -> usize {
        let n = self.hashes.len();
        for t in text.split(|c: char| !c.is_ascii_alphanumeric()) {
            if let Some(h) = hex32(t) {
                self.hashes.insert(h);
            }
        }
        self.hashes.len() - n
    }
    pub fn len(&self) -> usize {
        self.hashes.len()
    }
    pub fn save(&self) -> std::io::Result<()> {
        let mut o = String::with_capacity(self.hashes.len() * 65);
        for h in &self.hashes {
            h.iter().for_each(|b| o.push_str(&format!("{b:02x}")));
            o.push('\n');
        }
        std::fs::write(sig_path(), o)
    }
}

// ───────── Heurística
const EXEC: &[&str] = &["exe", "dll", "scr", "com", "pif", "cpl", "sys", "msi", "ocx"];
const SCRIPT: &[&str] = &["ps1", "psm1", "bat", "cmd", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "lnk", "inf", "reg", "url"];
const DOCS: &[&str] = &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "jpg", "jpeg", "png", "gif", "txt", "mp3", "mp4", "avi", "zip", "rar", "html"];
/// Patrones guardados al revés para que otros antivirus no confundan esta lista con malware.
const PATTERNS: &[(&str, u32, &str)] = &[
    ("ztakimim-ekovni", 90, "Contiene una herramienta de robo de contraseñas"),
    ("gnirtsdaolnwod", 25, "Descarga código de internet"),
    ("elifdaolnwod", 20, "Descarga archivos de internet"),
    ("noisserpxe-ekovni", 25, "Ejecuta código generado al vuelo"),
    (" dnammocdedocne-", 35, "Comando codificado para ocultarse"),
    (" cne-", 30, "Comando codificado para ocultarse"),
    ("neddih elytswodniw-", 20, "Se ejecuta en una ventana oculta"),
    ("neddih w-", 20, "Se ejecuta en una ventana oculta"),
    ("gnirts46esabmorf", 20, "Decodifica datos ocultos en Base64"),
    ("gnirotinomemitlaerelbasid", 70, "Intenta apagar el antivirus"),
    ("htapnoisulcxe- ecnereferppm-dda", 70, "Intenta esconderse del antivirus"),
    ("swodahs eteled nimdassv", 80, "Borra copias de seguridad, típico de ransomware"),
    ("on delbaneyrevocer", 60, "Impide recuperar Windows, típico de ransomware"),
    ("ehcaclru- litutrec", 50, "Usa una herramienta del sistema para descargar"),
    ("edoced- litutrec", 45, "Decodifica un programa oculto"),
    ("ptth athsm", 60, "Ejecuta una página remota como programa"),
    ("//:pct+mutarts", 75, "Se conecta a un minero de criptomonedas"),
    ("girmx", 50, "Contiene un minero de criptomonedas"),
    ("nur\\noisreVtnerruC\\swodniW\\tfosorciM\\erawtfoS", 15, "Se instala en el arranque"),
];
/// Combinación típica de inyección en otros procesos
const INJECT: &[&str] = &["VirtualAllocEx", "WriteProcessMemory", "CreateRemoteThread"];
const SYSTEM_NAMES: &[&str] = &["svchost.exe", "lsass.exe", "csrss.exe", "winlogon.exe", "services.exe", "explorer.exe", "smss.exe", "spoolsv.exe", "wininit.exe", "taskhostw.exe", "dwm.exe"];

fn find(h: &[u8], n: &[u8]) -> bool {
    n.len() <= h.len() && h.windows(n.len()).any(|w| w == n)
}
fn entropy(d: &[u8]) -> f32 {
    let mut c = [0u32; 256];
    d.iter().for_each(|b| c[*b as usize] += 1);
    let n = d.len().max(1) as f32;
    c.iter().filter(|x| **x > 0).map(|x| *x as f32 / n).map(|p| -p * p.log2()).sum()
}
fn under(p: &Path, dir: &Path) -> bool {
    p.to_string_lossy().to_lowercase().starts_with(&(dir.to_string_lossy().to_lowercase() + "\\"))
}
fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn heuristics(p: &Path, d: &[u8]) -> (u32, Vec<String>) {
    let mut score = 0;
    let mut why: Vec<String> = vec![];
    let mut hit = |s: u32, w: &str| {
        // Cada indicio cuenta una vez, aunque se repita en varias secciones o patrones
        if !why.iter().any(|x| x == w) {
            score += s;
            why.push(w.into());
        }
    };
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let e = ext(p);
    let is_exec = EXEC.contains(&e.as_str());
    let is_script = SCRIPT.contains(&e.as_str());
    let parts: Vec<&str> = name.split('.').collect();
    if (is_exec || is_script) && e != "lnk" && parts.len() > 2 && DOCS.contains(&parts[parts.len() - 2].trim()) {
        hit(60, "Finge ser un documento con doble extensión");
    }
    if name.contains('\u{202e}') || name.contains("      ") {
        hit(70, "Disfraza su verdadera extensión");
    }
    if SYSTEM_NAMES.contains(&name.as_str()) && !under(p, &sys::windir()) {
        hit(70, "Usa el nombre de un proceso de Windows fuera de su carpeta");
    }
    let mz = d.starts_with(b"MZ");
    if mz && !is_exec && DOCS.contains(&e.as_str()) {
        hit(75, "Es un programa disfrazado de documento o imagen");
    }
    if is_script && d.len() < 2 << 20 {
        let mut t: String = if d.starts_with(&[0xff, 0xfe]) || e == "lnk" {
            d.iter().filter(|b| **b != 0).map(|b| (*b as char).to_ascii_lowercase()).collect()
        } else {
            String::from_utf8_lossy(d).to_lowercase()
        };
        t = t.replace(['^', '`'], "");
        for (pat, s, w) in PATTERNS {
            let real: String = pat.chars().rev().collect::<String>().to_lowercase();
            if t.contains(&real) {
                hit(*s, w);
            }
        }
        let longest = t.split(|c: char| !(c.is_ascii_alphanumeric() || "+/=".contains(c))).map(str::len).max().unwrap_or(0);
        if longest > 4000 {
            hit(25, "Contiene un bloque grande de datos ofuscados");
        }
    }
    if e == "inf" && name == "autorun.inf" {
        let t = String::from_utf8_lossy(d).to_lowercase();
        if t.contains("open=") || t.contains("shellexecute=") || t.contains("\\command") {
            hit(60, "Arranca un programa al conectar la unidad");
        }
    }
    if mz && d.len() > 0x40 {
        let u16a = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).unwrap_or(0);
        let u32a = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).unwrap_or(0);
        let pe = u32a(0x3c);
        if d.get(pe..pe.saturating_add(4)) == Some(b"PE\0\0") {
            let sec = pe + 24 + u16a(pe + 20);
            for i in 0..u16a(pe + 6).min(40) {
                let s = sec + i * 40;
                let (size, off, flags) = (u32a(s + 16), u32a(s + 20), u32a(s + 36));
                let nm = d.get(s..s + 4).unwrap_or(b"");
                if nm == b"UPX0" || nm == b".vmp" || nm == b".the" {
                    hit(10, "Está comprimido o protegido contra análisis");
                }
                if flags & 0x2000_0000 != 0 {
                    if flags & 0x8000_0000 != 0 {
                        hit(20, "Modifica su propio código");
                    }
                    if size > 4096 {
                        if let Some(b) = d.get(off..off.saturating_add(size).min(d.len())) {
                            if entropy(b) > 7.3 {
                                hit(25, "Su código está cifrado");
                            }
                        }
                    }
                }
            }
            if INJECT.iter().all(|i| find(d, i.as_bytes())) {
                hit(35, "Puede inyectarse en otros programas");
            }
            let l = p.to_string_lossy().to_lowercase();
            if l.contains("\\start menu\\programs\\startup\\") {
                hit(25, "Programa copiado en la carpeta de inicio");
            } else if l.contains("\\appdata\\roaming\\") && l.matches('\\').count() <= 6 {
                hit(15, "Está suelto en una carpeta de datos");
            }
        }
    }
    (score, why)
}

const MAX_FULL: u64 = 64 << 20;
/// Analiza un archivo. Devuelve None si está limpio o no aplica.
pub fn inspect(p: &Path, sigs: &Sigs, amsi: Option<&Amsi>) -> Option<Finding> {
    use std::os::windows::fs::MetadataExt;
    let m = std::fs::metadata(p).ok()?;
    // Omite archivos que solo están en la nube: abrirlos los descargaría
    if !m.is_file() || m.len() == 0 || m.file_attributes() & (0x40_0000 | 0x4_0000 | 0x1000) != 0 {
        return None;
    }
    let mk = |level, reasons| Some(Finding { path: p.to_path_buf(), level, reasons, fate: Fate::Pending });
    let e = ext(p);
    let known = EXEC.contains(&e.as_str()) || SCRIPT.contains(&e.as_str());
    let mut f = std::fs::File::open(p).ok()?;
    let mut d = vec![];
    if !known {
        f.by_ref().take(2).read_to_end(&mut d).ok()?;
        // EICAR y otros archivos pequeños también se comprueban
        if d != b"MZ" && m.len() > 256 {
            return None;
        }
    }
    f.by_ref().take(MAX_FULL).read_to_end(&mut d).ok()?;
    let mut h = Sha256::new();
    h.update(&d);
    std::io::copy(&mut f, &mut h).ok()?;
    let hash: [u8; 32] = h.finalize().into();
    if sigs.hashes.contains(&hash) {
        let w = if Some(hash) == hex32(EICAR) { "Archivo de prueba EICAR (inofensivo)" } else { "Coincide con una firma de malware conocida" };
        return mk(Level::Malware, vec![w.into()]);
    }
    let in_win = under(p, &sys::windir());
    let script = SCRIPT.contains(&e.as_str());
    let (score, mut why) = if in_win { (0, vec![]) } else { heuristics(p, &d) };
    let sig = std::cell::OnceCell::new();
    let is_signed = || *sig.get_or_init(|| signed(p));
    // El motor instalado revisa guiones siempre, y programas solo si no llevan firma válida
    if d.len() <= 32 << 20 && (script || !known || (!in_win && !is_signed())) {
        if amsi.and_then(|a| a.scan(&d, &p.to_string_lossy())) == Some(true) {
            why.insert(0, "El motor antivirus de Windows lo reconoce como malware".into());
            return mk(Level::Malware, why);
        }
    }
    if score >= 60 && !is_signed() {
        return mk(Level::Suspicious, why);
    }
    None
}

// ───────── Análisis
#[derive(Clone)]
pub enum Scope {
    Quick,
    Full,
    Folder(PathBuf),
}
#[derive(Default)]
pub struct Scanner {
    pub running: AtomicBool,
    pub stop: AtomicBool,
    pub files: AtomicU64,
    pub found: Mutex<Vec<Finding>>,
    pub current: Mutex<String>,
    pub started: Mutex<Option<Instant>>,
    /// Duración, archivos y resultado del último análisis terminado
    pub last: Mutex<Option<(f32, u64, bool)>>,
    pub sigs: RwLock<Sigs>,
    pub amsi_ok: AtomicBool,
    pub shield: Mutex<Option<notify::RecommendedWatcher>>,
    pub alerts: Mutex<Vec<String>>,
}

fn quick_targets() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut s = sysinfo::System::new();
    s.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut files: Vec<PathBuf> = s.processes().values().filter_map(|p| p.exe().map(Path::to_path_buf)).collect();
    files.sort();
    files.dedup();
    files.extend(crate::apps::startup_entries().into_iter().filter_map(|e| e.exe));
    (files, watch_dirs())
}
pub fn watch_dirs() -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(u) = sys::env_dir("USERPROFILE") {
        v.extend([u.join("Downloads"), u.join("Desktop"), u.join("OneDrive\\Desktop"), u.join("OneDrive\\Escritorio")]);
    }
    if let Some(a) = sys::env_dir("APPDATA") {
        v.push(a.join(r"Microsoft\Windows\Start Menu\Programs\Startup"));
    }
    if let Some(a) = sys::env_dir("PROGRAMDATA") {
        v.push(a.join(r"Microsoft\Windows\Start Menu\Programs\Startup"));
    }
    if let Some(a) = sys::env_dir("LOCALAPPDATA") {
        v.push(a.join("Temp"));
    }
    v.retain(|p| p.is_dir());
    v
}

impl Scanner {
    pub fn new() -> Arc<Scanner> {
        let s = Arc::new(Scanner { sigs: RwLock::new(Sigs::load()), ..Default::default() });
        s.amsi_ok.store(Amsi::new().is_some(), Relaxed);
        s
    }
    pub fn start(self: &Arc<Self>, scope: Scope) {
        if self.running.swap(true, Relaxed) {
            return;
        }
        self.stop.store(false, Relaxed);
        self.files.store(0, Relaxed);
        self.found.lock().unwrap().retain(|f| matches!(f.fate, Fate::Failed(_)));
        *self.started.lock().unwrap() = Some(Instant::now());
        let me = self.clone();
        std::thread::spawn(move || {
            me.run(scope);
            let t = me.started.lock().unwrap().unwrap().elapsed().as_secs_f32();
            *me.last.lock().unwrap() = Some((t, me.files.load(Relaxed), !me.stop.load(Relaxed)));
            me.running.store(false, Relaxed);
        });
    }
    pub fn run(self: &Arc<Self>, scope: Scope) {
        let (tx, rx) = sync_channel::<PathBuf>(512);
        let rx: Arc<Mutex<Receiver<PathBuf>>> = Arc::new(Mutex::new(rx));
        let n = std::thread::available_parallelism().map(|n| n.get() / 2).unwrap_or(2).clamp(1, 4);
        let workers: Vec<_> = (0..n)
            .map(|_| {
                let (rx, me) = (rx.clone(), self.clone());
                std::thread::spawn(move || {
                    let amsi = Amsi::new();
                    loop {
                        let Ok(p) = rx.lock().unwrap().recv() else { break };
                        if me.stop.load(Relaxed) {
                            continue;
                        }
                        *me.current.lock().unwrap() = p.to_string_lossy().into_owned();
                        let f = inspect(&p, &me.sigs.read().unwrap(), amsi.as_ref());
                        me.files.fetch_add(1, Relaxed);
                        if let Some(f) = f {
                            me.report(f);
                        }
                    }
                })
            })
            .collect();
        let (files, dirs) = match scope {
            Scope::Quick => quick_targets(),
            Scope::Folder(p) => (vec![], vec![p]),
            Scope::Full => (quick_targets().0, sysinfo::Disks::new_with_refreshed_list().iter().map(|d| d.mount_point().to_path_buf()).collect()),
        };
        let q = sys::data_dir().join("Cuarentena");
        let all = files.into_iter().chain(dirs.into_iter().flat_map(|d| {
            walkdir::WalkDir::new(&d)
                .into_iter()
                .filter_entry(move |e| e.depth() == 0 || !crate::cleaner::entry_is_link(e))
                .flatten()
                .filter(|e| e.file_type().is_file())
                .map(|e| e.into_path())
        }));
        for p in all {
            if self.stop.load(Relaxed) {
                break;
            }
            if !p.starts_with(&q) && tx.send(p).is_err() {
                break;
            }
        }
        drop(tx);
        for w in workers {
            let _ = w.join();
        }
    }
    pub fn report(&self, f: Finding) -> bool {
        let mut l = self.found.lock().unwrap();
        if l.iter().any(|x| x.path == f.path && x.fate != Fate::Quarantined) {
            return false;
        }
        l.push(f);
        true
    }
    /// Vigila Descargas, Escritorio, Temporales e Inicio mientras el programa está abierto.
    pub fn set_shield(self: &Arc<Self>, on: bool) -> Result<(), String> {
        use notify::Watcher;
        let mut g = self.shield.lock().unwrap();
        *g = None;
        if !on {
            return Ok(());
        }
        let (tx, rx) = std::sync::mpsc::channel::<PathBuf>();
        let mut w = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
            if let Ok(e) = e {
                if e.kind.is_create() || e.kind.is_modify() {
                    e.paths.into_iter().for_each(|p| {
                        let _ = tx.send(p);
                    });
                }
            }
        })
        .map_err(|e| e.to_string())?;
        for d in watch_dirs() {
            w.watch(&d, notify::RecursiveMode::Recursive).map_err(|e| e.to_string())?;
        }
        *g = Some(w);
        let me = Arc::downgrade(self);
        std::thread::spawn(move || {
            let amsi = Amsi::new();
            while let Ok(p) = rx.recv() {
                // Espera a que termine la descarga y agrupa avisos repetidos
                std::thread::sleep(std::time::Duration::from_millis(900));
                let mut set = HashSet::from([p]);
                set.extend(rx.try_iter());
                let Some(me) = me.upgrade() else { break };
                for p in set {
                    let f = inspect(&p, &me.sigs.read().unwrap(), amsi.as_ref());
                    if let Some(f) = f {
                        let n = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        if me.report(f.clone()) {
                            push_alert(f);
                            me.alerts.lock().unwrap().push(n);
                        }
                    }
                }
            }
        });
        Ok(())
    }
}

// ───────── Avisos del residente para la ventana
fn alerts_path() -> PathBuf {
    sys::data_dir().join("detecciones.json")
}
/// Detecciones del escudo que nadie ha resuelto todavía
pub fn load_alerts() -> Vec<Finding> {
    let v: Vec<Finding> = std::fs::read_to_string(alerts_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    v.into_iter().filter(|f| f.path.exists()).collect()
}
fn save_alerts(v: &[Finding]) {
    if cfg!(test) {
        return;
    }
    // Se escribe aparte y se reemplaza, para que el otro proceso nunca lea un archivo a medias
    let tmp = alerts_path().with_extension("tmp");
    if std::fs::write(&tmp, serde_json::to_string(v).unwrap()).is_ok() {
        let _ = std::fs::rename(tmp, alerts_path());
    }
}
fn push_alert(f: Finding) {
    let mut v = load_alerts();
    v.retain(|x| x.path != f.path);
    v.push(f);
    save_alerts(&v);
}
pub fn drop_alert(p: &Path) {
    let mut v = load_alerts();
    let n = v.len();
    v.retain(|x| x.path != p);
    if v.len() != n {
        save_alerts(&v);
    }
}

// ───────── Cuarentena
#[derive(Serialize, Deserialize, Clone)]
pub struct Held {
    pub id: String,
    pub path: PathBuf,
    pub reason: String,
    pub date: String,
    pub size: u64,
}
const KEY: u8 = 0xA7;
fn qdir() -> PathBuf {
    let d = sys::data_dir().join("Cuarentena");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn protected(p: &Path) -> bool {
    under(p, &sys::windir()) || ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"].iter().filter_map(|v| sys::env_dir(v)).any(|d| under(p, &d))
}
/// Codifica el archivo para que no pueda ejecutarse y retira el original.
pub fn quarantine(p: &Path, reason: &str) -> Result<(), String> {
    if under(p, &sys::windir()) {
        return Err("Está en la carpeta de Windows: quitarlo podría impedir el arranque. Usa el análisis de Defender.".into());
    }
    let mut d = std::fs::read(p).map_err(|e| format!("No se pudo leer: {e}"))?;
    let id = format!("{}_{:08x}", chrono::Local::now().format("%Y%m%d%H%M%S%3f"), d.len());
    let size = d.len() as u64;
    d.iter_mut().for_each(|b| *b ^= KEY);
    let (bin, meta) = (qdir().join(format!("{id}.bin")), qdir().join(format!("{id}.json")));
    std::fs::write(&bin, d).map_err(|e| e.to_string())?;
    let h = Held { id, path: p.to_path_buf(), reason: reason.into(), date: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(), size };
    std::fs::write(&meta, serde_json::to_string(&h).unwrap()).map_err(|e| e.to_string())?;
    let del = || std::fs::remove_file(p);
    if del().is_err() {
        // En ejecución: se detiene el proceso cuyo programa es exactamente ese archivo
        let mut s = sysinfo::System::new();
        s.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        s.processes().values().filter(|x| x.exe() == Some(p)).for_each(|x| {
            x.kill();
        });
        std::thread::sleep(std::time::Duration::from_millis(600));
        if let Err(e) = del() {
            let _ = std::fs::remove_file(bin);
            let _ = std::fs::remove_file(meta);
            return Err(format!("El archivo está en uso o protegido: {e}"));
        }
    }
    Ok(())
}
pub fn held() -> Vec<Held> {
    let mut v: Vec<Held> = std::fs::read_dir(qdir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_str::<Held>(&std::fs::read_to_string(e.path()).ok()?).ok())
        .filter(|h| h.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .collect();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}
/// Restaura al lugar original. Si es una carpeta protegida, lo deja en Documentos.
pub fn restore(h: &Held) -> Result<PathBuf, String> {
    let bin = qdir().join(format!("{}.bin", h.id));
    let mut d = std::fs::read(&bin).map_err(|e| e.to_string())?;
    d.iter_mut().for_each(|b| *b ^= KEY);
    let mut dst = h.path.clone();
    if protected(&dst) || dst.exists() || dst.components().any(|c| c == std::path::Component::ParentDir) {
        let dir = sys::env_dir("USERPROFILE").ok_or("Sin perfil de usuario")?.join("Documents\\Colibri\\Restaurados");
        dst = dir.join(format!("{}_{}", h.id, h.path.file_name().unwrap_or_default().to_string_lossy()));
    }
    if let Some(p) = dst.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(&dst, d).map_err(|e| e.to_string())?;
    purge(h);
    Ok(dst)
}
pub fn purge(h: &Held) {
    let _ = std::fs::remove_file(qdir().join(format!("{}.bin", h.id)));
    let _ = std::fs::remove_file(qdir().join(format!("{}.json", h.id)));
}

#[cfg(test)]
mod t {
    use super::*;
    fn sus(name: &str, d: &[u8]) -> u32 {
        heuristics(Path::new(name), d).0
    }
    fn rev(s: &str) -> String {
        s.chars().rev().collect()
    }
    #[test]
    fn firma_eicar_sin_escribir_en_disco() {
        // Se arma en memoria para que el antivirus del equipo no salte
        let e = rev("*H+H$!ELIF-TSET-SURIVITNA-DRADNATS-RACIE$}7)CC7)^P(45XZP\\4[PA@%P!O5X");
        let h: [u8; 32] = Sha256::digest(e.as_bytes()).into();
        assert!(Sigs::load().hashes.contains(&h));
        if let Some(a) = Amsi::new() {
            println!("AMSI con EICAR: {:?}", a.scan(e.as_bytes(), "prueba.txt"));
            assert_ne!(a.scan(b"hola mundo", "hola.txt"), Some(true));
        }
    }
    #[test]
    fn heuristica() {
        assert!(sus(r"C:\Users\a\Downloads\factura.pdf.exe", b"MZ") >= 60);
        assert!(sus(r"C:\Users\a\svchost.exe", b"MZ") >= 60);
        assert!(sus(r"C:\Users\a\foto.jpg", b"MZ\x90") >= 60);
        assert!(sus("a.bat", rev("swodahs eteled nimdassv").as_bytes()) >= 60);
        assert_eq!(sus(r"C:\Users\a\Downloads\instalador.exe", b"MZ"), 0);
        assert_eq!(sus("respaldo.ps1", b"Copy-Item C:\\datos D:\\copia -Recurse"), 0);
        assert_eq!(sus("nota.v1.2.txt", b"hola"), 0);
    }
    #[test]
    fn instalador_comprimido_no_es_sospechoso() {
        // Como las DLL de InstallShield o UPX: varias secciones escribibles, ejecutables y comprimidas
        let pe = |extra: &[u8]| {
            let n = 4usize;
            let mut d = vec![0u8; 0x400 + n * 0x2000];
            d[..2].copy_from_slice(b"MZ");
            d[0x3c] = 0x80;
            d[0x80..0x84].copy_from_slice(b"PE\0\0");
            d[0x86] = n as u8;
            let mut x = 1u32;
            for b in &mut d[0x400..] {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                *b = (x >> 24) as u8;
            }
            for i in 0..n {
                let s = 0x98 + i * 40;
                d[s..s + 4].copy_from_slice(b"UPX0");
                d[s + 16..s + 20].copy_from_slice(&0x2000u32.to_le_bytes());
                d[s + 20..s + 24].copy_from_slice(&((0x400 + i * 0x2000) as u32).to_le_bytes());
                d[s + 36..s + 40].copy_from_slice(&0xE000_0020u32.to_le_bytes());
            }
            d.extend_from_slice(extra);
            d
        };
        let (n, why) = heuristics(Path::new(r"C:\x\ISSetup.dll"), &pe(b""));
        assert!(n > 0 && n < 60 && why.len() == 3, "{n} {why:?}");
        // Con señales de inyección sí debe avisar
        assert!(sus("ISSetup.dll", &pe(b"VirtualAllocEx WriteProcessMemory CreateRemoteThread")) >= 60);
    }
    #[test]
    fn pe_truncado_no_falla() {
        let mut d = vec![0xffu8; 200];
        d[0] = b'M';
        d[1] = b'Z';
        sus("x.exe", &d);
        d[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        d[0x40..0x44].copy_from_slice(b"PE\0\0");
        sus("x.exe", &d);
    }
    #[test]
    fn importa_firmas() {
        let mut s = Sigs::load();
        let n = s.len();
        assert_eq!(s.add(&format!("# lista\n\"{}\",x\n{}\nbasura", "ab".repeat(32), "ab".repeat(32))), 1);
        assert_eq!(s.len(), n + 1);
    }
    #[test]
    fn cuarentena_ida_y_vuelta() {
        let p = std::env::temp_dir().join(format!("colibri_q_{}.dat", std::process::id()));
        std::fs::write(&p, b"contenido de prueba").unwrap();
        quarantine(&p, "prueba").unwrap();
        assert!(!p.exists());
        let h = held().into_iter().find(|h| h.path == p).unwrap();
        assert_eq!(restore(&h).unwrap(), p);
        assert_eq!(std::fs::read(&p).unwrap(), b"contenido de prueba");
        std::fs::remove_file(p).unwrap();
        assert!(quarantine(&sys::system32().join("cmd.exe"), "x").is_err());
    }
    #[test]
    fn firma_digital() {
        assert!(!signed(&std::env::current_exe().unwrap()));
        let e = Path::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe");
        if e.exists() {
            assert!(signed(e));
        }
    }
    /// Sin falsos positivos en las carpetas del sistema (cargo test -- --ignored)
    #[test]
    #[ignore]
    fn sin_falsos_positivos() {
        let (s, a) = (Sigs::load(), Amsi::new());
        let t = Instant::now();
        let mut n = 0;
        for d in [r"C:\Program Files", r"C:\Program Files (x86)"] {
            for e in walkdir::WalkDir::new(d).into_iter().flatten().filter(|e| e.file_type().is_file()) {
                if t.elapsed().as_secs() > 50 {
                    break;
                }
                n += 1;
                if let Some(f) = inspect(e.path(), &s, a.as_ref()) {
                    println!("{f:?}");
                }
            }
        }
        println!("{n} archivos en {:?}", t.elapsed());
    }
}
