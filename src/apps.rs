//! Programas de inicio, instalados y apps preinstaladas.
use crate::reg::root;
use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegValue;

#[derive(Clone)]
pub struct Startup {
    pub name: String,
    pub cmd: String,
    pub exe: Option<PathBuf>,
    pub on: bool,
    pub lm: bool,
    approved: &'static str,
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APP: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

pub fn exe_of(cmd: &str) -> Option<PathBuf> {
    let mut c = cmd.trim().to_string();
    for v in ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData", "AppData", "windir", "SystemRoot", "ProgramData", "UserProfile"] {
        let tag = format!("%{}%", v.to_lowercase());
        if let (Some(i), Some(p)) = (c.to_lowercase().find(&tag), crate::sys::env_dir(v)) {
            c.replace_range(i..i + tag.len(), &p.to_string_lossy());
        }
    }
    let p = if let Some(r) = c.strip_prefix('"') {
        r.split('"').next()?.to_string()
    } else {
        let i = c.to_ascii_lowercase().find(".exe").map(|i| i + 4)?;
        c[..i].to_string()
    };
    Some(PathBuf::from(p)).filter(|p| p.is_file())
}
fn approved(lm: bool, sub: &str, name: &str) -> bool {
    root(lm)
        .open_subkey(format!("{APP}\\{sub}"))
        .and_then(|k| k.get_raw_value(name))
        .map(|v| v.bytes.first().is_none_or(|b| b % 2 == 0))
        .unwrap_or(true)
}
pub fn startup_entries() -> Vec<Startup> {
    let mut v = vec![];
    for (lm, path, ap) in [(false, RUN, "Run"), (true, RUN, "Run"), (true, RUN32, "Run32")] {
        let Ok(k) = root(lm).open_subkey(path) else { continue };
        for (name, _) in k.enum_values().flatten() {
            let cmd: String = k.get_value(&name).unwrap_or_default();
            if name.is_empty() || cmd.is_empty() {
                continue;
            }
            v.push(Startup { on: approved(lm, ap, &name), exe: exe_of(&cmd), name, cmd, lm, approved: ap });
        }
    }
    for (lm, var) in [(false, "APPDATA"), (true, "PROGRAMDATA")] {
        let Some(d) = crate::sys::env_dir(var) else { continue };
        for e in std::fs::read_dir(d.join(r"Microsoft\Windows\Start Menu\Programs\Startup")).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            v.push(Startup { on: approved(lm, "StartupFolder", &name), cmd: e.path().display().to_string(), exe: Some(e.path()), name, lm, approved: "StartupFolder" });
        }
    }
    v.sort_by_key(|s| s.name.to_lowercase());
    v
}
/// Usa el mismo mecanismo que el Administrador de tareas: no borra la entrada.
pub fn set_startup(s: &Startup, on: bool) -> Result<(), String> {
    let (k, _) = root(s.lm)
        .create_subkey_with_flags(format!("{APP}\\{}", s.approved), KEY_SET_VALUE)
        .map_err(|e| if e.raw_os_error() == Some(5) { "Necesita permisos de administrador.".to_string() } else { e.to_string() })?;
    let mut b = vec![0u8; 12];
    b[0] = if on { 2 } else { 3 };
    if !on {
        let ft = (chrono::Utc::now().timestamp() as u64 + 11_644_473_600) * 10_000_000;
        b[4..].copy_from_slice(&ft.to_le_bytes());
    }
    k.set_raw_value(&s.name, &RegValue { bytes: b.into(), vtype: REG_BINARY }).map_err(|e| e.to_string())
}

/// Pone comillas a rutas con espacios que el instalador guardó sin ellas
fn quoted(cmd: &str) -> String {
    let i = cmd.to_ascii_lowercase().find(".exe").map(|i| i + 4);
    match i {
        Some(i) if !cmd.starts_with('"') && cmd[..i].contains(' ') && exe_of(cmd).is_some() => format!("\"{}\"{}", &cmd[..i], &cmd[i..]),
        _ => cmd.to_string(),
    }
}
#[derive(Clone)]
pub struct Program {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size: u64,
    pub uninstall: String,
}
pub fn programs() -> Vec<Program> {
    let mut v: Vec<Program> = vec![];
    let u = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    let u32_ = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    for (lm, p) in [(true, u), (true, u32_), (false, u)] {
        let Ok(k) = root(lm).open_subkey(p) else { continue };
        for id in k.enum_keys().flatten() {
            let Ok(s) = k.open_subkey(&id) else { continue };
            let g = |n: &str| s.get_value::<String, _>(n).unwrap_or_default();
            let hidden = s.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1 || !g("ParentKeyName").is_empty();
            let (name, un) = (g("DisplayName"), g("UninstallString"));
            if hidden || name.is_empty() || un.is_empty() || un.contains("--desinstalar") {
                continue;
            }
            // msiexec /I abre «modificar»; /X desinstala
            let un = if un.to_lowercase().starts_with("msiexec") { format!("msiexec.exe /X{id}") } else { quoted(&un) };
            v.push(Program { name, publisher: g("Publisher"), version: g("DisplayVersion"), size: s.get_value::<u32, _>("EstimatedSize").unwrap_or(0) as u64 * 1024, uninstall: un });
        }
    }
    v.sort_by_key(|p| p.name.to_lowercase());
    v.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    v
}

/// Apps preinstaladas que se pueden quitar sin afectar a Windows
pub const BLOAT: &[(&str, &str)] = &[
    ("Microsoft.BingNews", "Noticias"), ("Microsoft.BingWeather", "El tiempo"), ("Microsoft.BingSearch", "Búsqueda de Bing"),
    ("Microsoft.GetHelp", "Obtener ayuda"), ("Microsoft.Getstarted", "Consejos"), ("Microsoft.MicrosoftOfficeHub", "Portal de Office"),
    ("Microsoft.MicrosoftSolitaireCollection", "Solitario"), ("Microsoft.MixedReality.Portal", "Realidad mixta"), ("Microsoft.Microsoft3DViewer", "Visor 3D"),
    ("Microsoft.People", "Contactos"), ("Microsoft.SkypeApp", "Skype"), ("Microsoft.WindowsFeedbackHub", "Centro de opiniones"),
    ("Microsoft.WindowsMaps", "Mapas"), ("Microsoft.YourPhone", "Enlace Móvil"), ("Microsoft.ZuneMusic", "Reproductor multimedia"), ("Microsoft.ZuneVideo", "Películas y TV"),
    ("Microsoft.Todos", "Microsoft To Do"), ("Microsoft.PowerAutomateDesktop", "Power Automate"), ("Microsoft.OutlookForWindows", "Outlook nuevo"),
    ("Microsoft.Copilot", "Copilot"), ("Microsoft.Windows.DevHome", "Dev Home"), ("MicrosoftTeams", "Teams personal"), ("MSTeams", "Teams"),
    ("Clipchamp.Clipchamp", "Clipchamp"), ("MicrosoftCorporationII.MicrosoftFamily", "Family Safety"), ("Microsoft.GamingApp", "Xbox"),
    ("Microsoft.XboxGamingOverlay", "Barra de juegos Xbox"), ("Microsoft.549981C3F5F10", "Cortana"), ("Microsoft.LinkedIn", "LinkedIn"), ("7EE7776C.LinkedInforWindows", "LinkedIn"),
    ("king.com.CandyCrushSaga", "Candy Crush"), ("king.com.CandyCrushSodaSaga", "Candy Crush Soda"), ("SpotifyAB.SpotifyMusic", "Spotify (Tienda)"),
    ("Disney.37853FC22B2CE", "Disney+"), ("BytedancePte.Ltd.TikTok", "TikTok"), ("Facebook.Facebook", "Facebook"), ("Facebook.InstagramBeta", "Instagram"),
];
pub fn bloat() -> Vec<(&'static str, &'static str)> {
    let l = crate::engine::ps_output("(Get-AppxPackage).Name").unwrap_or_default();
    let have: std::collections::HashSet<&str> = l.lines().map(str::trim).collect();
    BLOAT.iter().copied().filter(|b| have.contains(b.0)).collect()
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn rutas_de_inicio() {
        assert!(exe_of(r#""C:\Windows\explorer.exe" /x"#).is_some());
        assert!(exe_of(r"%windir%\system32\cmd.exe /c a").is_some());
        assert_eq!(quoted("rundll32.exe x,y z"), "rundll32.exe x,y z");
        assert!(exe_of("nada").is_none());
        println!("{} inicio, {} programas", startup_entries().len(), programs().len());
        assert!(!programs().is_empty());
    }
}
