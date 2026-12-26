//! Paleta inspirada en el colibrí: papel claro, verde plumaje, magenta de garganta y polen.
use eframe::egui::{self, Color32, FontFamily, FontId};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static DARK: AtomicBool = AtomicBool::new(false);
static CALM: AtomicBool = AtomicBool::new(false);
pub fn dark() -> bool {
    DARK.load(Relaxed)
}
/// Movimiento reducido
pub fn calm() -> bool {
    CALM.load(Relaxed)
}
pub fn set_calm(v: bool) {
    CALM.store(v, Relaxed)
}
macro_rules! col {
    ($($n:ident $l:expr, $d:expr;)*) => { $(pub fn $n() -> Color32 { let c: u32 = if dark() { $d } else { $l }; Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8) })* };
}
col! {
    bg 0xF1F5F0, 0x0E1B18;
    card 0xFFFFFF, 0x162723;
    soft 0xE3ECE4, 0x203530;
    ink 0x10261F, 0xEAF4EE;
    dim 0x55695F, 0x9DB5AA;
    line 0xD5E1D8, 0x29423B;
    green 0x0A7F5E, 0x35C796;
    magenta 0xC9225A, 0xFF6B97;
    pollen 0xF2B233, 0xF5BF50;
    amber 0x9A5B00, 0xF5BF50;
    nav 0x0F2F27, 0x0A1412;
    nav_ink 0xDCEBE3, 0xDCEBE3;
    on_green 0xFFFFFF, 0x06201A;
    term 0x0F211C, 0x091310;
}
pub fn a(c: Color32, k: f32) -> Color32 {
    c.gamma_multiply(k.clamp(0.0, 1.0))
}
pub fn mix(x: Color32, y: Color32, t: f32) -> Color32 {
    x.lerp_to_gamma(y, t.clamp(0.0, 1.0))
}
pub fn body(s: f32) -> FontId {
    FontId::new(s, FontFamily::Proportional)
}
pub fn bold(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("fuerte".into()))
}
pub fn mono(s: f32) -> FontId {
    FontId::new(s, FontFamily::Monospace)
}
pub fn icon(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("iconos".into()))
}

pub fn fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions};
    let mut f = FontDefinitions::default();
    let dir = crate::sys::windir().join("Fonts");
    let mut load = |id: &str, file: &str| match std::fs::read(dir.join(file)) {
        Ok(b) => {
            f.font_data.insert(id.into(), FontData::from_owned(b).into());
            true
        }
        _ => false,
    };
    let (r, b, m) = (load("segoe", "segoeui.ttf"), load("segoeb", "seguisb.ttf"), load("consola", "consola.ttf"));
    f.font_data.insert("ph".into(), egui_phosphor::Variant::Fill.font_data().into());
    let base = f.families[&FontFamily::Proportional].clone();
    if r {
        f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "segoe".into());
    }
    if m {
        f.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "consola".into());
    }
    let mut fu = base.clone();
    if b {
        fu.insert(0, "segoeb".into());
    }
    f.families.insert(FontFamily::Name("fuerte".into()), fu);
    let mut ic = vec!["ph".to_string()];
    ic.extend(base);
    f.families.insert(FontFamily::Name("iconos".into()), ic);
    ctx.set_fonts(f);
}

pub fn apply(ctx: &egui::Context, dk: bool) {
    DARK.store(dk, Relaxed);
    ctx.set_theme(if dk { egui::Theme::Dark } else { egui::Theme::Light });
    let mut v = if dk { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = bg();
    v.window_fill = card();
    v.window_corner_radius = 20.into();
    v.window_stroke = egui::Stroke::NONE;
    v.extreme_bg_color = soft();
    v.override_text_color = Some(ink());
    v.selection.bg_fill = a(green(), 0.35);
    v.selection.stroke = egui::Stroke::new(1.5, green());
    v.text_cursor.stroke.color = green();
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = 10.into();
        w.bg_stroke = egui::Stroke::NONE;
    }
    v.widgets.inactive.bg_fill = soft();
    v.widgets.inactive.weak_bg_fill = soft();
    v.widgets.hovered.weak_bg_fill = mix(soft(), green(), 0.18);
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = egui::vec2(10.0, 10.0);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.interaction.selectable_labels = false;
        s.text_styles.insert(egui::TextStyle::Body, body(14.5));
        s.text_styles.insert(egui::TextStyle::Button, body(14.5));
        s.text_styles.insert(egui::TextStyle::Monospace, mono(13.0));
    });
}
