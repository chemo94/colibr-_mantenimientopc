//! Ediciones Community y Enterprise: cuenta, licencia firmada por JSoft y equipo.
//!
//! La licencia vale para la PC, no para el usuario de Windows: se guarda en HKLM.
//! La sesión de la cuenta es personal: se guarda cifrada en el perfil.
use crate::sys;
use chrono::NaiveDate;
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::LocalFree, Networking::WinHttp::*, Security::Cryptography::*};

const API: &str = "https://www.startfact.com.pe/backend/api/colibri/";
/// Clave pública con la que se comprueban las licencias (RSA 3072)
const PUBLIC_KEY: &str = "MIIBojANBgkqhkiG9w0BAQEFAAOCAY8AMIIBigKCAYEAkilhQowGRu2Rahzjm5z/QDX7BCEf1ahgRQFAxuTt3XTsKkl5IvO6JYHgPfec0Y5ED3kkQ76mX9IZJtY7d6oYoYYwNgxBpDYGo5sI6wAxjRVCQwrWnbazHbzXkc/0ugyhiypHA63AAdrl94t/x9FieysxBaoyqoTMEHkliddhvnds7Z5Ldo2DJRv0+o92BE6ZjbNUKwianzKT4tBPWI0rf4sNW0sEkICLjxDpNPXXP1zix+xVsp42HZM+1pUfpo0Co09p4j4MWFF1RvQjVpR8U7lpJ/Xc7oNqrKe2M/omailf6yEdtZMHt6Gt6VVn2xlpsOTiVp+eLqd27h+N5VElJq59CF8kMLL0pyP/oOKmIatLjBChrgn70l2xvc/dhGIII7jJYnqXOPGjNRbzFgUIwOCAyekqWtsUczzvOB9O/8feFEm2VKYpwdjDz6wsk0wiQdKhZLUQbeRrBXTIdlodyFmpSX7zSsf3IVvp+7G0B3LgnebdO6f/epqD71gSiRh9AgMBAAE=";
/// Días que Enterprise sigue activo sin poder consultar al servidor
const OFFLINE: i64 = 30;
const STORE: &str = r"SOFTWARE\Colibri";

#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct License {
    tipo: String,
    pub empresa: String,
    pub documento: String,
    estado: String,
    pub vence: String,
    gracia: i64,
    aviso: i64,
    pub equipos: u32,
    equipo: String,
    /// Día en que el servidor la firmó
    pub fecha: String,
    nonce: String,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Standing {
    /// Días que quedan
    Active(i64),
    Soon(i64),
    /// Venció, pero sigue en los días de gracia que quedan
    Grace(i64),
    Expired,
    Suspended,
    /// Demasiado tiempo sin comprobarla
    Offline,
}
impl Standing {
    pub fn enterprise(self) -> bool {
        matches!(self, Standing::Active(_) | Standing::Soon(_) | Standing::Grace(_))
    }
}
impl License {
    pub fn standing(&self, today: NaiveDate) -> Standing {
        let (Some(end), Some(signed)) = (day(&self.vence), day(&self.fecha)) else { return Standing::Suspended };
        if self.estado != "ACTIVA" {
            return Standing::Suspended;
        }
        if (today - signed).num_days() > OFFLINE {
            return Standing::Offline;
        }
        // Atrasar el reloj no alarga la licencia
        let left = (end - today.max(signed)).num_days();
        match left {
            n if n > self.aviso => Standing::Active(n),
            n if n >= 0 => Standing::Soon(n),
            n if -n <= self.gracia => Standing::Grace(self.gracia + n),
            _ => Standing::Expired,
        }
    }
}
fn day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}
pub fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}
/// 2027-01-31 → 31/01/2027
pub fn show_day(s: &str) -> String {
    day(s).map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_else(|| "sin fecha".into())
}

// ───────── Firma
fn b64(s: &str) -> Option<Vec<u8>> {
    let s: Vec<u8> = s.trim().bytes().collect();
    unsafe {
        let mut n = 0u32;
        if s.is_empty() || CryptStringToBinaryA(s.as_ptr(), s.len() as u32, CRYPT_STRING_BASE64, null_mut(), &mut n, null_mut(), null_mut()) == 0 {
            return None;
        }
        let mut v = vec![0u8; n as usize];
        if CryptStringToBinaryA(s.as_ptr(), s.len() as u32, CRYPT_STRING_BASE64, v.as_mut_ptr(), &mut n, null_mut(), null_mut()) == 0 {
            return None;
        }
        v.truncate(n as usize);
        Some(v)
    }
}
fn signed_by_jsoft(msg: &[u8], sig: &[u8]) -> bool {
    // El DER termina con el módulo (384 bytes) y el exponente 65537 (02 03 01 00 01)
    let Some(der) = b64(PUBLIC_KEY) else { return false };
    let Some(at) = der.len().checked_sub(389) else { return false };
    if der[at + 384..] != [2, 3, 1, 0, 1] {
        return false;
    }
    let mut blob: Vec<u8> = [BCRYPT_RSAPUBLIC_MAGIC, 3072, 3, 384, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
    blob.extend([1, 0, 1]);
    blob.extend(&der[at..at + 384]);
    let hash = Sha256::digest(msg);
    unsafe {
        let (mut alg, mut key) = (null_mut(), null_mut());
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_RSA_ALGORITHM, null(), 0) != 0 {
            return false;
        }
        let mut ok = false;
        if BCryptImportKeyPair(alg, null_mut(), BCRYPT_RSAPUBLIC_BLOB, &mut key, blob.as_ptr(), blob.len() as u32, 0) == 0 {
            let pad = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
            ok = BCryptVerifySignature(key, &pad as *const _ as _, hash.as_ptr(), hash.len() as u32, sig.as_ptr(), sig.len() as u32, BCRYPT_PAD_PKCS1) == 0;
            BCryptDestroyKey(key);
        }
        BCryptCloseAlgorithmProvider(alg, 0);
        ok
    }
}
/// Licencia contenida en `token`, solo si la firmó JSoft y es para este equipo.
fn open(token: &str, device: &str) -> Option<License> {
    let (body, sig) = token.split_once('.')?;
    if !signed_by_jsoft(body.as_bytes(), &b64(sig)?) {
        return None;
    }
    let l: License = serde_json::from_slice(&b64(body)?).ok()?;
    (l.tipo == "colibri" && l.equipo == device).then_some(l)
}

// ───────── Equipo
fn reg_text(path: &str, name: &str) -> String {
    crate::reg::root(true).open_subkey(path).and_then(|k| k.get_value::<String, _>(name)).map(|s| s.trim().to_string()).unwrap_or_default()
}
/// Identificador irreversible: junta el de Windows y el de la placa para distinguir discos clonados.
pub fn device() -> String {
    let id = format!("colibri|{}|{}", reg_text(r"SOFTWARE\Microsoft\Cryptography", "MachineGuid"), crate::hw::uuid());
    hex(&Sha256::digest(id))
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn nonce() -> String {
    let mut b = [0u8; 16];
    unsafe { BCryptGenRandom(null_mut(), b.as_mut_ptr(), 16, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    hex(&b)
}
/// Lo único que se envía de la PC. La pantalla lo muestra antes de activar.
#[derive(Clone, Default)]
pub struct Pc {
    pub nombre: String,
    pub windows: String,
    pub procesador: String,
    pub memoria: String,
    pub placa: String,
}
pub fn pc() -> Pc {
    const HW: &str = r"HARDWARE\DESCRIPTION\System\";
    let mut kb = 0u64;
    unsafe { windows_sys::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory(&mut kb) };
    let bios = format!("{HW}BIOS");
    Pc {
        nombre: std::env::var("COMPUTERNAME").unwrap_or_default(),
        windows: sysinfo::System::long_os_version().unwrap_or_else(|| "Windows".into()),
        procesador: reg_text(&format!(r"{HW}CentralProcessor\0"), "ProcessorNameString"),
        memoria: if kb > 0 { format!("{} GB", (kb + 524_288) / 1_048_576) } else { String::new() },
        placa: format!("{} {}", reg_text(&bios, "BaseBoardManufacturer"), reg_text(&bios, "BaseBoardProduct")).trim().into(),
    }
}

// ───────── Guardado
fn protect(data: &[u8], enc: bool) -> Option<Vec<u8>> {
    let i = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as _ };
    let mut o = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let ok = if enc { CryptProtectData(&i, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o) } else { CryptUnprotectData(&i, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o) };
        if ok == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        LocalFree(o.pbData as _);
        Some(v)
    }
}
fn session_file() -> std::path::PathBuf {
    sys::data_dir().join("sesion.dat")
}
pub fn session() -> Option<String> {
    String::from_utf8(protect(&std::fs::read(session_file()).ok()?, false)?).ok()
}
fn set_session(t: Option<&str>) {
    let _ = match t.and_then(|t| protect(t.as_bytes(), true)) {
        Some(v) => std::fs::write(session_file(), v),
        None => std::fs::remove_file(session_file()),
    };
}
/// Guarda la licencia y, al activar, la clave del equipo. Con None vuelve a Community.
fn store(token: Option<&str>, key: Option<&str>) -> Result<(), String> {
    let (k, _) = crate::reg::root(true).create_subkey(STORE).map_err(|e| format!("No se pudo guardar la licencia: {e}"))?;
    let Some(t) = token else {
        let _ = (k.delete_value("Licencia"), k.delete_value("ClaveEquipo"));
        return Ok(());
    };
    if let Some(c) = key {
        k.set_value("ClaveEquipo", &c).map_err(|e| e.to_string())?;
    }
    k.set_value("Licencia", &t).map_err(|e| e.to_string())
}
pub fn current() -> Option<License> {
    open(&reg_text(STORE, "Licencia"), &device())
}
/// Aún no se comprobó hoy
pub fn stale() -> bool {
    !reg_text(STORE, "ClaveEquipo").is_empty() && current().is_none_or(|l| day(&l.fecha) != Some(today()))
}

// ───────── Servidor
#[derive(Debug)]
pub struct Fail {
    /// "red" si no hubo respuesta útil; si no, el motivo que da el servidor
    pub code: String,
    pub text: String,
}
impl Fail {
    fn new(code: &str, text: &str) -> Fail {
        Fail { code: code.into(), text: text.into() }
    }
}
fn api() -> String {
    // Solo las compilaciones de desarrollo pueden apuntar a otro servidor
    if cfg!(any(test, debug_assertions, feature = "capturas")) {
        if let Ok(u) = std::env::var("COLIBRI_API") {
            return u;
        }
    }
    API.into()
}
fn post(action: &str, body: &Value) -> Result<Value, Fail> {
    let (status, raw) = send(&(api() + action), body.to_string().as_bytes()).ok_or_else(|| Fail::new("red", "No se pudo conectar con JSoft. Revisa tu internet e inténtalo otra vez."))?;
    let v: Value = serde_json::from_slice(&raw).map_err(|_| Fail::new("red", if status == 404 { "El servicio de licencias aún no está disponible." } else { "El servidor respondió algo inesperado. Inténtalo más tarde." }))?;
    if v["ok"] == true {
        Ok(v)
    } else {
        Err(Fail::new(v["error"].as_str().unwrap_or("servidor"), v["mensaje"].as_str().unwrap_or("El servidor rechazó la solicitud.")))
    }
}
struct Net(*mut core::ffi::c_void);
impl Drop for Net {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}
fn send(url: &str, body: &[u8]) -> Option<(u32, Vec<u8>)> {
    let (tls, rest) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, url.strip_prefix("http://127.0.0.1").map(|_| &url[7..])?),
    };
    let (host, path) = rest.split_at(rest.find('/')?);
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (host, if tls { 443 } else { 80 }),
    };
    let w = sys::wide;
    unsafe {
        let s = Net(WinHttpOpen(w(concat!("Colibri/", env!("CARGO_PKG_VERSION"))).as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        if s.0.is_null() {
            return None;
        }
        WinHttpSetTimeouts(s.0, 8000, 8000, 15000, 30000);
        let c = Net(WinHttpConnect(s.0, w(host).as_ptr(), port, 0));
        if c.0.is_null() {
            return None;
        }
        let r = Net(WinHttpOpenRequest(c.0, w("POST").as_ptr(), w(path).as_ptr(), null(), null(), null(), if tls { WINHTTP_FLAG_SECURE } else { 0 }));
        if r.0.is_null() {
            return None;
        }
        let head = w("Content-Type: application/json\r\nAccept: application/json");
        let n = body.len() as u32;
        if WinHttpSendRequest(r.0, head.as_ptr(), u32::MAX, body.as_ptr() as _, n, n, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 {
            return None;
        }
        let (mut status, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut status as *mut _ as _, &mut len, null_mut());
        let (mut out, mut buf) = (vec![], [0u8; 8192]);
        loop {
            let mut got = 0;
            if WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut got) == 0 || out.len() > 1 << 20 {
                return None;
            }
            if got == 0 {
                return Some((status, out));
            }
            out.extend(&buf[..got as usize]);
        }
    }
}

// ───────── Cuenta
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Order {
    pub id: u32,
    pub codigo: String,
    pub empresa: String,
    pub documento: String,
    pub contacto: String,
    pub telefono: String,
    pub estado: String,
    pub pago: String,
    pub monto: f64,
    pub moneda: String,
    pub vence: String,
    pub max_equipos: u32,
    pub equipos: u32,
}
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Account {
    pub correo: String,
    pub licencias: Vec<Order>,
}
#[derive(Clone, Default)]
pub struct Form {
    pub empresa: String,
    pub documento: String,
    pub contacto: String,
    pub telefono: String,
    pub equipos: String,
    pub meses: usize,
}
/// Precio de una licencia para un equipo, en dólares
pub const MONTHLY: u32 = 5;
pub const YEARLY: u32 = 60;
pub const TERMS: &[(&str, u32)] = &[("Mensual · US$ 5", 1), ("Anual · US$ 60", 12)];

fn read<T: DeserializeOwned>(v: Value) -> Result<T, Fail> {
    serde_json::from_value(v).map_err(|_| Fail::new("red", "El servidor respondió algo inesperado. Inténtalo más tarde."))
}
/// Añade la sesión. Si el servidor dice que caducó, la olvida.
fn with_session(action: &str, mut body: Value) -> Result<Value, Fail> {
    body["token"] = session().ok_or_else(|| Fail::new("sesion", "Entra con tu correo para continuar."))?.into();
    post(action, &body).inspect_err(|e| {
        if e.code == "sesion" {
            set_session(None)
        }
    })
}
pub fn ask_code(mail: &str) -> Result<(), Fail> {
    post("codigo", &json!({ "correo": mail.trim() })).map(|_| ())
}
pub fn enter(mail: &str, code: &str) -> Result<Account, Fail> {
    let v = post("entrar", &json!({ "correo": mail.trim(), "codigo": code.trim() }))?;
    set_session(v["token"].as_str());
    read(v)
}
pub fn account() -> Result<Account, Fail> {
    read(with_session("cuenta", json!({}))?)
}
pub fn leave() {
    let _ = with_session("salir", json!({}));
    set_session(None);
}
pub fn request(f: &Form) -> Result<Account, Fail> {
    let b = json!({ "empresa": f.empresa, "documento": f.documento.trim(), "contacto": f.contacto, "telefono": f.telefono, "equipos": f.equipos.trim(), "meses": TERMS[f.meses].1 });
    read(with_session("solicitar", b)?)
}
/// Datos del equipo y el número que la respuesta firmada debe repetir
fn about_pc() -> (Value, String) {
    let (p, n) = (pc(), nonce());
    (json!({ "equipo": device(), "nonce": n, "nombre": p.nombre, "windows": p.windows, "procesador": p.procesador, "memoria": p.memoria, "placa": p.placa, "version": env!("CARGO_PKG_VERSION") }), n)
}
fn fresh(v: &Value, n: &str) -> Result<String, Fail> {
    let t = v["licencia"].as_str().unwrap_or_default();
    match open(t, &device()) {
        Some(l) if l.nonce == n => Ok(t.into()),
        _ => Err(Fail::new("firma", "La licencia recibida no tiene una firma válida de JSoft.")),
    }
}
/// Activa esta PC con una licencia de la cuenta (`id`) o con el código recibido por correo.
fn activate_remote(id: u32, code: &str) -> Result<(String, String), Fail> {
    let (mut b, n) = about_pc();
    if code.is_empty() {
        b["licencia"] = id.into();
    } else {
        b["codigo"] = code.into();
    }
    let v = with_session("activar", b)?;
    Ok((fresh(&v, &n)?, v["clave"].as_str().unwrap_or_default().into()))
}
pub fn activate(id: u32, code: &str) -> Result<(), Fail> {
    let (t, k) = activate_remote(id, code)?;
    store(Some(&t), Some(&k)).map_err(|e| Fail::new("guardar", &e))
}
fn verify_remote(key: &str) -> Result<String, Fail> {
    let (mut b, n) = about_pc();
    b["clave"] = key.into();
    fresh(&post("verificar", &b)?, &n)
}
/// Comprueba la licencia. Si JSoft o el cliente liberaron esta PC, vuelve a Community.
pub fn refresh() -> Result<(), Fail> {
    let r = match verify_remote(&reg_text(STORE, "ClaveEquipo")) {
        Ok(t) => store(Some(&t), None),
        Err(e) if e.code == "equipo" => {
            let _ = store(None, None);
            return Err(Fail::new("equipo", "Esta PC ya no está en la licencia. Volvió a Community."));
        }
        Err(e) => return Err(e),
    };
    r.map_err(|e| Fail::new("guardar", &e))
}
pub fn release() -> Result<(), Fail> {
    post("liberar", &json!({ "equipo": device(), "clave": reg_text(STORE, "ClaveEquipo") }))?;
    store(None, None).map_err(|e| Fail::new("guardar", &e))
}
/// Código tal como llega por correo, aunque se pegue con espacios o minúsculas
pub fn clean_code(s: &str) -> Option<String> {
    let c: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    (c.len() == 18 && c.starts_with("CB")).then(|| format!("CB-{}-{}-{}-{}", &c[2..6], &c[6..10], &c[10..14], &c[14..]))
}

#[cfg(test)]
mod t {
    use super::*;
    /// Firmada por el servidor para un equipo que no existe (64 ceros)
    const SAMPLE: &str = "eyJ0aXBvIjoiY29saWJyaSIsImxpY2VuY2lhIjowLCJlbXByZXNhIjoiUHJ1ZWJhIMORYW5kw7oiLCJkb2N1bWVudG8iOiIwIiwiZXN0YWRvIjoiQUNUSVZBIiwidmVuY2UiOiIyMDI3LTAxLTMxIiwiZ3JhY2lhIjo3LCJhdmlzbyI6MTUsImVxdWlwb3MiOjEsImVxdWlwbyI6IjAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAiLCJmZWNoYSI6IjIwMjctMDEtMDEiLCJub25jZSI6IjAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwIn0=.KCquUu9VcCSss54JjXOP7COnF+igzRm844CxYGaXdKjqMx62aJxhU8p7y7bx4F+3RxuRxh+doS6Q0IB8oRZsRHtEwe7POf745ZTwzQq6ZP/gdiUGEqkZ7MatqFjRJDIF0qjn1+5ni2Q+b/4okcxC7osuYdX6F4ljmAE+9c0Vi5Iwl3SF9CAbBu0GT7C+CE+ai3LLhk89draFhVl+ezJTiCjsAcnNtg7U7tBeF28jh+GgsP0d8G6xhuZAP99sz7kQq8D7vnpbqhnFl/BNwYH+fFg8NhregnGFPNR2uR6ofduYo8a5kc9g2zM10s4L5z17p4s75kHuqeB2peYIEHar+3bI28xFl05mfLFHGBCns/YjnM5Ohq6jR4ixuzeD5TQ3XgXItS289PABuBCEuz1Wv4BCuZs+5VgIIx5OKp8JsgI8blEQwg7dNKbbT4t9OEHMUwJ9fUwYQYmmypuOer47Co8wXmAhBtH3lSh//ISQOQgot/PDo51pkXmFiGRN/Nqx";
    fn dev() -> String {
        "0".repeat(64)
    }
    #[test]
    fn firma() {
        let l = open(SAMPLE, &dev()).unwrap();
        assert_eq!(l.empresa, "Prueba Ñandú");
        assert!(open(SAMPLE, &device()).is_none(), "de otro equipo");
        let (b, s) = SAMPLE.split_once('.').unwrap();
        let mut x = String::from_utf8(b64(b).unwrap()).unwrap().replace("2027-01-31", "2099-01-31").into_bytes();
        assert!(!signed_by_jsoft(&x, &b64(s).unwrap()));
        x.clear();
        for bad in ["", ".", "a.b", b, &format!("{b}."), &format!("B{}.{s}", &b[1..])] {
            assert!(open(bad, &dev()).is_none(), "{bad}");
        }
    }
    #[test]
    fn vigencia() {
        let l = open(SAMPLE, &dev()).unwrap();
        let at = |s: &str| l.standing(day(s).unwrap());
        assert_eq!(at("2027-01-01"), Standing::Active(30));
        assert_eq!(at("2020-01-01"), Standing::Active(30), "reloj atrasado");
        assert_eq!(at("2027-01-20"), Standing::Soon(11));
        assert_eq!(at("2027-01-31"), Standing::Soon(0));
        assert_eq!(at("2027-02-01"), Standing::Offline);
        let l = License { fecha: "2027-01-31".into(), ..l.clone() };
        let at = |s: &str| l.standing(day(s).unwrap());
        assert_eq!(at("2027-02-07"), Standing::Grace(0));
        assert_eq!(at("2027-02-08"), Standing::Expired);
        assert!(!License { estado: "SUSPENDIDA".into(), ..l.clone() }.standing(day("2027-01-31").unwrap()).enterprise());
    }
    #[test]
    fn precios() {
        assert_eq!(TERMS[0], (format!("Mensual · US$ {MONTHLY}").as_str(), 1));
        assert_eq!(TERMS[1], (format!("Anual · US$ {YEARLY}").as_str(), 12));
    }
    #[test]
    fn utilidades() {
        assert_eq!(clean_code(" cb-abcd efgh-2345-6789 ").as_deref(), Some("CB-ABCD-EFGH-2345-6789"));
        assert!(clean_code("SG-ABCD-EFGH-2345-6789").is_none());
        assert_eq!(protect(&protect(b"hola", true).unwrap(), false).unwrap(), b"hola");
        assert_eq!(device(), device());
        assert_eq!(device().len(), 64);
        assert!(!pc().nombre.is_empty() && pc().memoria.ends_with("GB"));
        assert!(send("http://ejemplo.test/x", b"").is_none(), "sin cifrar solo se admite este equipo");
    }
    /// Contra un servidor de pruebas: COLIBRI_API, COLIBRI_CORREO (archivo de correos), COLIBRI_PASO y un LOCALAPPDATA desechable.
    /// Entre el paso 1 y el 2 se registra el pago en el panel.
    #[test]
    #[ignore]
    fn servidor() {
        let mail = "cliente@ejemplo.test";
        if std::env::var("COLIBRI_PASO").unwrap() == "1" {
            ask_code(mail).unwrap();
            let f = std::fs::read_to_string(std::env::var("COLIBRI_CORREO").unwrap()).unwrap();
            let last: Value = serde_json::from_str(f.lines().last().unwrap()).unwrap();
            let h = last["html"].as_str().unwrap();
            let code = &h[h.find("<b>").unwrap() + 3..][..6];
            assert_eq!(enter(mail, "0").unwrap_err().code, "codigo");
            assert!(enter(mail, code).unwrap().licencias.is_empty());
            let a = request(&Form { empresa: "Ferretería Ñandú".into(), documento: "20123456789".into(), contacto: "Ana".into(), telefono: "999".into(), equipos: "1".into(), meses: 1 }).unwrap();
            assert_eq!(a.licencias[0].estado, "PENDIENTE");
            assert_eq!(activate_remote(a.licencias[0].id, "").unwrap_err().code, "estado");
            return;
        }
        let a = account().unwrap();
        let o = &a.licencias[0];
        assert_eq!((o.estado.as_str(), o.pago.as_str()), ("ACTIVA", "PAGADO"));
        let (t, k) = activate_remote(0, &clean_code(&o.codigo).unwrap()).unwrap();
        assert!(open(&t, &device()).unwrap().standing(today()).enterprise());
        assert!(open(&verify_remote(&k).unwrap(), &device()).is_some());
        assert_eq!(account().unwrap().licencias[0].equipos, 1);
        assert_eq!(verify_remote(&"0".repeat(64)).unwrap_err().code, "equipo");
    }
}
