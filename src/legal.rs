//! Licencias y aviso de uso. El contacto se escribe solo en CONTACTO.md.
use crate::sys;

pub const SHORT: &str = "Community es gratis para uso personal y no comercial, con las funciones esenciales. Las empresas y los técnicos que cobran por su servicio necesitan Enterprise, la licencia comercial de JSoft.";

/// Contacto comercial, o None mientras siga pendiente
pub fn contact() -> Option<&'static str> {
    include_str!("../CONTACTO.md").lines().skip(1).map(str::trim).find(|l| !l.is_empty()).filter(|l| *l != "PENDIENTE")
}
pub fn about() -> String {
    let c = contact().map(|c| format!("\n\nLicencias para empresas: {c}")).unwrap_or_default();
    format!("Versión {} · © 2026 JSoft Solutions\n\n{SHORT}\n\nEl código de Community es público: cualquiera puede revisarlo y ayudar a mejorarlo.{c}", env!("CARGO_PKG_VERSION"))
}
fn full() -> String {
    let line = "\n\n".to_string() + &"=".repeat(90) + "\n\n";
    [include_str!("../LICENSE.md"), include_str!("../LICENCIA-COMERCIAL.md"), include_str!("../CONTACTO.md"), include_str!("../TERCEROS.txt")].join(&line)
}
/// Abre todas las licencias en el Bloc de notas
pub fn show() -> Result<(), String> {
    let f = sys::data_dir().join("licencias.txt");
    std::fs::write(&f, format!("\u{feff}{}", full().replace("\r\n", "\n").replace('\n', "\r\n"))).map_err(|e| e.to_string())?;
    crate::engine::open(&format!("notepad.exe|\"{}\"", f.display()))
}

#[cfg(test)]
mod t {
    #[test]
    fn licencias_completas() {
        let f = super::full();
        for x in ["PolyForm-Noncommercial-1.0.0", "Required Notice: Copyright", "eframe 0.31", "Apache License", "Boost Software License", "SIL OPEN FONT LICENSE", "UBUNTU FONT LICENCE"] {
            assert!(f.to_lowercase().contains(&x.to_lowercase()), "{x}");
        }
        assert!(super::contact().is_none_or(|c| c.len() > 5));
    }
}
