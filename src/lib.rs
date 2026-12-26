//! Colibrí Mantenimiento PC: base pública, con todo lo que incluye Community.
//!
//! Las funciones de Enterprise se añaden desde fuera con [`ext::register`].
pub mod agent;
pub mod apps;
pub mod av;
pub mod catalog;
pub mod cleaner;
pub mod edition;
pub mod engine;
pub mod ext;
pub mod hw;
pub mod install;
pub mod legal;
pub mod monitor;
pub mod office;
pub mod reg;
pub mod settings;
#[cfg(feature = "instalador")]
pub mod setup;
pub mod sys;
pub mod tweaks;
pub mod ui;
pub mod wu;

// Quien amplíe Colibrí usa estas mismas versiones
pub use {eframe, egui_phosphor, rfd, sysinfo, walkdir};

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
pub static FIRST_FRAME: AtomicBool = AtomicBool::new(false);
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Abre Colibrí según los argumentos: ventana, residente o desinstalación
pub fn start() {
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--desinstalar") {
        return install::uninstall(has("--silencio"));
    }
    if has("--bandeja") {
        return agent::run();
    }
    if has("--salir") {
        agent::quit();
        return sys::close_gui();
    }
    // Pide permisos al abrir. Si el usuario no acepta, sigue en modo limitado.
    let skip = has("--elevado") || has("--limitado") || has("--shot") || has("--wgpu");
    if !skip && !sys::is_admin() && !sys::taken(sys::GUI_LOCK) {
        let mut a = String::from("--elevado");
        args.iter().skip(1).filter(|x| x.chars().all(|c| c.is_ascii_alphabetic() || "-:".contains(c))).for_each(|x| a += &format!(" {x}"));
        if sys::relaunch_as_admin(&a) {
            return;
        }
    }
    // Una sola ventana. Al reabrir con permisos se espera a que la anterior se cierre.
    let mut lock = sys::single(sys::GUI_LOCK);
    for _ in 0..if has("--elevado") { 30 } else { 0 } {
        if lock.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
        lock = sys::single(sys::GUI_LOCK);
    }
    if lock.is_none() && !(cfg!(feature = "capturas") && has("--shot")) {
        return sys::show_gui();
    }
    let wgpu = has("--wgpu");
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/colibri.png")).unwrap_or_default();
    let opt = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title(sys::TITLE).with_inner_size([1180.0, 700.0]).with_min_inner_size([820.0, 640.0]).with_icon(icon),
        renderer: if wgpu { eframe::Renderer::Wgpu } else { eframe::Renderer::Glow },
        multisampling: 4,
        centered: true,
        ..Default::default()
    };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eframe::run_native("Colibri", opt, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))));
    let bad = !matches!(r, Ok(Ok(())));
    // Equipos sin controlador de video: se reintenta con DirectX por software
    if bad && !FIRST_FRAME.load(Relaxed) && !wgpu {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).args(["--wgpu", "--elevado"]).spawn();
        }
    }
}
