//! Punto de conexión de Enterprise.
//!
//! El código público no incluye esas funciones: solo define qué puede aportar la versión oficial.
//! Quien las implemente debe comprobar la licencia con `App::need_enterprise` antes de actuar.
use crate::catalog::Task;
use crate::engine::Step;
use crate::office::{Lic, Status};
use crate::ui::App;
use eframe::egui::{Context, Ui};
use std::sync::OnceLock;

pub const DOWNLOADS: &str = "https://github.com/chemo94/colibr-_mantenimientopc/releases";

pub trait Enterprise: Sync {
    /// Herramientas que se suman al Modo técnico
    fn tasks(&self) -> &'static [Task];
    /// Pasos que aplican el bloqueo de Windows Update
    fn block_updates(&self) -> Vec<Step>;
    fn import_signatures(&self, app: &mut App, ctx: &Context);
    fn console(&self, app: &mut App, ui: &mut Ui);
    /// Descargar e instalar Office
    fn office_install(&self, app: &mut App, ui: &mut Ui, st: &Status);
    /// Acciones de una licencia de la lista
    fn office_key(&self, app: &mut App, ui: &mut Ui, l: &Lic);
    /// Claves nuevas y activación
    fn office_keys(&self, app: &mut App, ui: &mut Ui, st: &Status);
    fn office_repair(&self, app: &mut App, ui: &mut Ui, st: &Status);
}
static EXT: OnceLock<&'static dyn Enterprise> = OnceLock::new();

/// Se llama una vez, antes de `start`
pub fn register(e: &'static dyn Enterprise) {
    let _ = EXT.set(e);
}
pub fn get() -> Option<&'static dyn Enterprise> {
    EXT.get().copied()
}
pub fn tasks() -> &'static [Task] {
    get().map_or(&[], |e| e.tasks())
}
