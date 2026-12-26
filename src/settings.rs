//! Preferencias compartidas por la ventana y el residente.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub calm: bool,
    pub shield: bool,
    /// Mantener el residente junto al reloj
    pub tray: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { dark: false, calm: false, shield: true, tray: true }
    }
}
impl Settings {
    fn path() -> std::path::PathBuf {
        crate::sys::data_dir().join("ajustes.json")
    }
    pub fn load() -> Settings {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| Self::parse(&s)).unwrap_or_default()
    }
    fn parse(s: &str) -> Option<Settings> {
        let mut v: Settings = serde_json::from_str(s).ok()?;
        // La versión 1.0.0 guardaba el escudo apagado de fábrica y no conocía el residente
        if !s.contains("\"tray\"") {
            v.shield = true;
        }
        Some(v)
    }
    pub fn save(&self) {
        let _ = std::fs::write(Self::path(), serde_json::to_string(self).unwrap());
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn migra_ajustes_antiguos() {
        let v = Settings::parse(r#"{"dark":true,"calm":false,"shield":false}"#).unwrap();
        assert!(v.dark && v.shield && v.tray);
        assert!(!Settings::parse(r#"{"shield":false,"tray":true}"#).unwrap().shield);
    }
}
