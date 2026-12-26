//! Cambios de registro reversibles: guarda el valor original antes de tocarlo.
use std::collections::BTreeMap;
use winreg::enums::*;
use winreg::{RegKey, RegValue};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum V {
    D(u32),
    S(&'static str),
    /// El valor no existe
    None,
}
/// hklm, ruta, nombre, valor aplicado, valor de fábrica
#[derive(Clone, Copy)]
pub struct R {
    pub lm: bool,
    pub path: &'static str,
    pub name: &'static str,
    pub on: V,
    pub off: V,
}
pub const fn lm(path: &'static str, name: &'static str, on: V, off: V) -> R {
    R { lm: true, path, name, on, off }
}
pub const fn cu(path: &'static str, name: &'static str, on: V, off: V) -> R {
    R { lm: false, path, name, on, off }
}

pub fn root(lm: bool) -> RegKey {
    RegKey::predef(if lm { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER })
}
const STORE: &str = r"SOFTWARE\Colibri";
type Backup = BTreeMap<String, Option<(u32, Vec<u8>)>>;

fn load(lm: bool) -> Backup {
    root(lm)
        .open_subkey(STORE)
        .and_then(|k| k.get_value::<String, _>("Respaldo"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
fn save(lm: bool, b: &Backup) -> Result<(), String> {
    let (k, _) = root(lm).create_subkey(STORE).map_err(err)?;
    k.set_value("Respaldo", &serde_json::to_string(b).unwrap()).map_err(err)
}
fn err(e: std::io::Error) -> String {
    if e.raw_os_error() == Some(5) { "Acceso denegado: abre Colibrí como administrador.".into() } else { e.to_string() }
}
fn vt(n: u32) -> RegType {
    match n {
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        4 => REG_DWORD,
        7 => REG_MULTI_SZ,
        11 => REG_QWORD,
        _ => REG_BINARY,
    }
}
fn raw(r: &R) -> Option<RegValue> {
    root(r.lm).open_subkey(r.path).ok()?.get_raw_value(r.name).ok()
}
impl R {
    pub fn current(&self) -> Option<String> {
        let k = root(self.lm).open_subkey(self.path).ok()?;
        k.get_value::<u32, _>(self.name).map(|v| v.to_string()).or_else(|_| k.get_value::<String, _>(self.name)).ok()
    }
    fn is(&self, v: V) -> bool {
        match (v, self.current()) {
            (V::D(d), Some(c)) => c == d.to_string(),
            (V::S(s), Some(c)) => c == s,
            (V::None, None) => true,
            _ => false,
        }
    }
    fn put(&self, v: V) -> Result<(), String> {
        if v == V::None {
            return match root(self.lm).open_subkey_with_flags(self.path, KEY_SET_VALUE) {
                Err(e) if e.raw_os_error() == Some(2) => Ok(()),
                Err(e) => Err(err(e)),
                Ok(k) => match k.delete_value(self.name) {
                    Err(e) if e.raw_os_error() != Some(2) => Err(err(e)),
                    _ => Ok(()),
                },
            };
        }
        let (k, _) = root(self.lm).create_subkey_with_flags(self.path, KEY_SET_VALUE).map_err(err)?;
        match v {
            V::D(d) => k.set_value(self.name, &d),
            V::S(s) => k.set_value(self.name, &s),
            V::None => Ok(()),
        }
        .map_err(err)
    }
    fn key(&self) -> String {
        format!("{}\\{}", self.path, self.name).to_lowercase()
    }
}

pub fn applied(rs: &[R]) -> bool {
    rs.iter().all(|r| r.is(r.on))
}
/// Guarda los originales sin modificar nada más.
pub fn remember(rs: &[R]) -> Result<(), String> {
    for lm in [true, false] {
        let mut b = load(lm);
        let n = b.len();
        for r in rs.iter().filter(|r| r.lm == lm && !r.is(r.on)) {
            b.entry(r.key()).or_insert_with(|| raw(r).map(|v| (v.vtype.clone() as u32, v.bytes.to_vec())));
        }
        if b.len() != n {
            save(lm, &b)?;
        }
    }
    Ok(())
}
pub fn apply(rs: &[R]) -> Result<(), String> {
    remember(rs)?;
    let e: Vec<String> = rs.iter().filter_map(|r| r.put(r.on).err().map(|e| format!("{}: {e}", r.name))).collect();
    if e.is_empty() { Ok(()) } else { Err(e.join("\n")) }
}
/// Devuelve cada valor a lo que había antes (o al valor de fábrica si no hay respaldo).
pub fn revert(rs: &[R]) -> Result<(), String> {
    let mut errs = vec![];
    for lm in [true, false] {
        let mut b = load(lm);
        let mut dirty = false;
        for r in rs.iter().filter(|r| r.lm == lm) {
            let res = match b.get(&r.key()) {
                Some(Some((t, bytes))) => root(lm)
                    .create_subkey_with_flags(r.path, KEY_SET_VALUE)
                    .and_then(|(k, _)| k.set_raw_value(r.name, &RegValue { bytes: bytes.clone().into(), vtype: vt(*t) }))
                    .map_err(err),
                Some(None) => r.put(V::None),
                None => r.put(r.off),
            };
            match res {
                Ok(()) => dirty |= b.remove(&r.key()).is_some(),
                Err(e) => errs.push(format!("{}: {e}", r.name)),
            }
        }
        if dirty {
            save(lm, &b)?;
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs.join("\n")) }
}

/// Valor DWORD que había antes del cambio, si se guardó.
pub fn original_dword(r: &R) -> Option<u32> {
    match load(r.lm).get(&r.key()) {
        Some(Some((4, b))) if b.len() == 4 => Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        _ => None,
    }
}
pub fn forget(rs: &[R]) -> Result<(), String> {
    for lm in [true, false] {
        let mut b = load(lm);
        let n = b.len();
        rs.iter().filter(|r| r.lm == lm).for_each(|r| {
            b.remove(&r.key());
        });
        if b.len() != n {
            save(lm, &b)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod t {
    use super::*;
    const P: &str = r"Software\ColibriPrueba";
    #[test]
    fn aplica_y_restaura_el_valor_original() {
        let rs = [cu(P, "a", V::D(1), V::D(9)), cu(P, "b", V::S("x"), V::None)];
        let (k, _) = root(false).create_subkey(P).unwrap();
        k.set_value("a", &7u32).unwrap();
        let _ = k.delete_value("b");
        apply(&rs).unwrap();
        assert!(applied(&rs));
        apply(&rs).unwrap(); // repetir no pisa el respaldo
        revert(&rs).unwrap();
        assert_eq!(k.get_value::<u32, _>("a").unwrap(), 7);
        assert!(k.get_value::<String, _>("b").is_err());
        root(false).delete_subkey_all(P).unwrap();
    }
}
