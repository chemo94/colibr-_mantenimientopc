//! Limpieza de archivos temporales. Nunca sigue enlaces ni toca documentos.
use crate::engine::{Job, Kind};
use crate::sys;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub struct Cat {
    pub name: &'static str,
    pub desc: &'static str,
    pub default: bool,
    pub admin: bool,
    pub kind: K,
}
pub enum K {
    /// Rutas (con comodín * de una carpeta) y antigüedad mínima en horas
    Dirs(&'static [&'static str], u64),
    Recycle,
}
const fn c(name: &'static str, desc: &'static str, default: bool, admin: bool, d: &'static [&'static str], h: u64) -> Cat {
    Cat { name, desc, default, admin, kind: K::Dirs(d, h) }
}
pub const CATS: &[Cat] = &[
    c("Temporales del usuario", "Restos de programas e instaladores con más de un día", true, false, &["{LOCALAPPDATA}/Temp"], 24),
    c("Temporales de Windows", "Archivos de trabajo del sistema con más de un día", true, true, &["{WINDIR}/Temp"], 24),
    c("Caché de navegadores", "Chrome, Edge, Firefox, Brave y Opera. Conserva contraseñas, historial y sesiones", true, false, &[
        "{LOCALAPPDATA}/Google/Chrome/User Data/*/Cache", "{LOCALAPPDATA}/Google/Chrome/User Data/*/Code Cache", "{LOCALAPPDATA}/Google/Chrome/User Data/*/GPUCache",
        "{LOCALAPPDATA}/Microsoft/Edge/User Data/*/Cache", "{LOCALAPPDATA}/Microsoft/Edge/User Data/*/Code Cache", "{LOCALAPPDATA}/Microsoft/Edge/User Data/*/GPUCache",
        "{LOCALAPPDATA}/BraveSoftware/Brave-Browser/User Data/*/Cache", "{LOCALAPPDATA}/BraveSoftware/Brave-Browser/User Data/*/Code Cache",
        "{LOCALAPPDATA}/Mozilla/Firefox/Profiles/*/cache2", "{LOCALAPPDATA}/Opera Software/*/Cache"], 0),
    Cat { name: "Papelera de reciclaje", desc: "Vacía la papelera de todos los discos. No se puede deshacer", default: false, admin: false, kind: K::Recycle },
    c("Descargas de Windows Update", "Instaladores que ya se usaron", true, true, &["{WINDIR}/SoftwareDistribution/Download"], 24),
    c("Optimización de distribución", "Copias de actualizaciones para compartir en red", true, true, &["{WINDIR}/ServiceProfiles/NetworkService/AppData/Local/Microsoft/Windows/DeliveryOptimization/Cache"], 0),
    c("Informes de errores", "Reportes de fallos y volcados de programas", true, true, &[
        "{PROGRAMDATA}/Microsoft/Windows/WER/ReportArchive", "{PROGRAMDATA}/Microsoft/Windows/WER/ReportQueue",
        "{LOCALAPPDATA}/Microsoft/Windows/WER/ReportArchive", "{LOCALAPPDATA}/Microsoft/Windows/WER/ReportQueue", "{LOCALAPPDATA}/CrashDumps"], 0),
    c("Volcados de pantallazo azul", "Un técnico puede necesitarlos si la PC se cuelga", false, true, &["{WINDIR}/Minidump", "{WINDIR}/LiveKernelReports"], 0),
    c("Registros antiguos", "Bitácoras de Windows con más de una semana", true, true, &["{WINDIR}/Logs/CBS", "{WINDIR}/Logs/DISM", "{WINDIR}/Logs/WindowsUpdate", "{WINDIR}/Panther"], 168),
    c("Caché de sombreadores", "Se regenera al abrir juegos y programas 3D", true, false, &["{LOCALAPPDATA}/D3DSCache", "{LOCALAPPDATA}/NVIDIA/DXCache", "{LOCALAPPDATA}/NVIDIA/GLCache", "{LOCALAPPDATA}/AMD/DxCache"], 0),
    c("Caché de aplicaciones", "Discord, Slack, Teams, Spotify, Zoom y VS Code", true, false, &[
        "{APPDATA}/discord/Cache", "{APPDATA}/discord/Code Cache", "{APPDATA}/Slack/Cache", "{APPDATA}/Slack/Code Cache", "{APPDATA}/Microsoft/Teams/Cache",
        "{LOCALAPPDATA}/Spotify/Data", "{APPDATA}/Zoom/logs", "{APPDATA}/Code/Cache", "{APPDATA}/Code/CachedData", "{LOCALAPPDATA}/Microsoft/Windows/INetCache"], 0),
    c("Caché de desarrollo", "npm, pip, NuGet y Yarn. Se volverá a descargar al compilar", false, false, &[
        "{LOCALAPPDATA}/npm-cache/_cacache", "{LOCALAPPDATA}/pip/cache", "{LOCALAPPDATA}/NuGet/v3-cache", "{LOCALAPPDATA}/Yarn/Cache"], 0),
];

fn expand(p: &str) -> Vec<PathBuf> {
    let end = p.find('}').unwrap();
    let base = match &p[1..end] {
        "WINDIR" => Some(sys::windir()),
        v => sys::env_dir(v),
    };
    let Some(base) = base else { return vec![] };
    let mut cur = vec![base];
    for part in p[end + 2..].split('/') {
        cur = cur
            .into_iter()
            .flat_map(|d| {
                if part == "*" {
                    std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>()
                } else {
                    vec![d.join(part)]
                }
            })
            .collect();
    }
    cur.retain(|p| p.is_dir() && !is_link(p));
    cur
}
/// Detecta enlaces simbólicos y uniones (junctions)
pub fn is_link(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    std::fs::symlink_metadata(p).map(|m| m.file_attributes() & 0x400 != 0).unwrap_or(true)
}
/// Igual que `is_link`, con los atributos que ya trajo el listado (sin volver al disco)
pub fn entry_is_link(e: &walkdir::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    e.metadata().map(|m| m.file_attributes() & 0x400 != 0).unwrap_or(true)
}
fn old(m: &std::fs::Metadata, hours: u64) -> bool {
    if hours == 0 {
        return true;
    }
    let lim = SystemTime::now() - Duration::from_secs(hours * 3600);
    m.modified().map(|t| t < lim).unwrap_or(false) && m.created().map(|t| t < lim).unwrap_or(true)
}
fn walk(d: &Path) -> impl Iterator<Item = walkdir::DirEntry> {
    walkdir::WalkDir::new(d).follow_links(false).contents_first(true).min_depth(1).into_iter().filter_entry(|e| e.depth() == 0 || !entry_is_link(e)).flatten()
}

fn recycle_size() -> u64 {
    use windows_sys::Win32::UI::Shell::*;
    unsafe {
        let mut i: SHQUERYRBINFO = std::mem::zeroed();
        i.cbSize = std::mem::size_of::<SHQUERYRBINFO>() as u32;
        if SHQueryRecycleBinW(std::ptr::null(), &mut i) == 0 { i.i64Size.max(0) as u64 } else { 0 }
    }
}
pub fn measure(c: &Cat) -> u64 {
    match &c.kind {
        K::Recycle => recycle_size(),
        K::Dirs(ds, h) => ds
            .iter()
            .flat_map(|d| expand(d))
            .flat_map(|d| walk(&d))
            .filter(|e| e.file_type().is_file())
            .filter_map(|e| e.metadata().ok())
            .filter(|m| old(m, *h))
            .map(|m| m.len())
            .sum(),
    }
}
/// Borra lo permitido y devuelve (bytes liberados, archivos en uso omitidos)
fn clean_dir(d: &Path, h: u64, stop: &AtomicBool) -> (u64, u32) {
    let (mut freed, mut skip) = (0, 0);
    for e in walk(d) {
        if stop.load(Relaxed) {
            break;
        }
        if e.file_type().is_dir() {
            let _ = std::fs::remove_dir(e.path()); // solo si quedó vacía
        } else if let Ok(m) = e.metadata() {
            if old(&m, h) {
                match std::fs::remove_file(e.path()) {
                    Ok(_) => freed += m.len(),
                    Err(_) => skip += 1,
                }
            }
        }
    }
    (freed, skip)
}
pub fn clean(sel: &[usize], j: &Job) -> Result<(), String> {
    let mut total = 0;
    for (n, i) in sel.iter().enumerate() {
        if j.cancelled() {
            break;
        }
        let c = &CATS[*i];
        let (mut f, mut s) = (0, 0);
        match &c.kind {
            K::Recycle => {
                f = recycle_size();
                if f > 0 {
                    let r = unsafe { windows_sys::Win32::UI::Shell::SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), 7) };
                    if r != 0 {
                        f = 0;
                        j.log(Kind::Error, "La papelera no se pudo vaciar.");
                    }
                }
            }
            K::Dirs(ds, h) => {
                for d in ds.iter().flat_map(|d| expand(d)) {
                    let r = clean_dir(&d, *h, &j.cancel);
                    f += r.0;
                    s += r.1;
                }
            }
        }
        total += f;
        let extra = if s > 0 { format!(" ({s} en uso, omitidos)") } else { String::new() };
        j.log(Kind::Out, format!("{}: {}{extra}", c.name, sys::human(f)));
        j.set_progress((n + 1) as f32 / sel.len() as f32);
    }
    j.log(Kind::Good, format!("Espacio liberado: {}", sys::human(total)));
    Ok(())
}

#[derive(Default)]
pub struct Analysis {
    pub sizes: Mutex<Vec<Option<u64>>>,
    pub running: AtomicBool,
}
impl Analysis {
    pub fn start(self: &Arc<Self>) {
        if self.running.swap(true, Relaxed) {
            return;
        }
        *self.sizes.lock().unwrap() = vec![None; CATS.len()];
        let me = self.clone();
        std::thread::spawn(move || {
            for (i, c) in CATS.iter().enumerate() {
                let v = measure(c);
                me.sizes.lock().unwrap()[i] = Some(v);
            }
            me.running.store(false, Relaxed);
        });
    }
    pub fn total(&self) -> u64 {
        self.sizes.lock().unwrap().iter().flatten().sum()
    }
}

/// Busca los archivos más grandes del perfil del usuario o de un disco.
#[derive(Default)]
pub struct Big {
    pub files: Mutex<Vec<(u64, PathBuf)>>,
    pub running: AtomicBool,
    pub seen: AtomicU64,
}
impl Big {
    pub fn start(self: &Arc<Self>, root: PathBuf) {
        if self.running.swap(true, Relaxed) {
            return;
        }
        self.files.lock().unwrap().clear();
        self.seen.store(0, Relaxed);
        let me = self.clone();
        std::thread::spawn(move || {
            let mut v: Vec<(u64, PathBuf)> = vec![];
            for e in walk(&root) {
                if !me.running.load(Relaxed) {
                    break;
                }
                if !e.file_type().is_file() {
                    continue;
                }
                me.seen.fetch_add(1, Relaxed);
                let Ok(m) = e.metadata() else { continue };
                if m.len() > 50 << 20 {
                    v.push((m.len(), e.into_path()));
                    if v.len() > 400 {
                        v.sort_by(|a, b| b.0.cmp(&a.0));
                        v.truncate(200);
                    }
                }
            }
            v.sort_by(|a, b| b.0.cmp(&a.0));
            v.truncate(200);
            *me.files.lock().unwrap() = v;
            me.running.store(false, Relaxed);
        });
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn borra_solo_lo_antiguo_y_no_sigue_enlaces() {
        let base = std::env::temp_dir().join(format!("colibri_t_{}", std::process::id()));
        let (junk, keep) = (base.join("basura"), base.join("documentos"));
        std::fs::create_dir_all(junk.join("sub")).unwrap();
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::write(keep.join("tesis.docx"), "x").unwrap();
        std::fs::write(junk.join("sub/a.tmp"), vec![0; 1000]).unwrap();
        std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(junk.join("enlace")).arg(&keep).output().unwrap();
        assert!(junk.join("enlace").exists());
        let stop = AtomicBool::new(false);
        assert_eq!(clean_dir(&junk, 24, &stop), (0, 0)); // recién creado: se conserva
        assert!(junk.join("sub/a.tmp").exists());
        assert_eq!(clean_dir(&junk, 0, &stop).0, 1000);
        assert!(!junk.join("sub").exists());
        assert!(keep.join("tesis.docx").exists());
        let _ = std::fs::remove_dir(junk.join("enlace"));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
