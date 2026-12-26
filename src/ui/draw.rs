//! Dibujo vectorial y controles animados.
use super::theme::*;
use eframe::egui::{self, epaint::Mesh, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use std::f32::consts::{PI, TAU};

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}
/// Rebote suave al final, para celebraciones
pub fn spring(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let u = t - 1.0;
    1.0 + 2.2 * u * u * u + 1.2 * u * u
}
pub fn rot(v: Vec2, an: f32) -> Vec2 {
    let (s, c) = an.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}
/// Cinta de ancho y color variables a lo largo de una curva
pub fn ribbon(p: &Painter, pts: &[(Pos2, f32, Color32)]) {
    let mut m = Mesh::default();
    for i in 0..pts.len() {
        let (a, b) = (pts[i.saturating_sub(1)].0, pts[(i + 1).min(pts.len() - 1)].0);
        let n = (b - a).normalized().rot90() * pts[i].1;
        m.colored_vertex(pts[i].0 + n, pts[i].2);
        m.colored_vertex(pts[i].0 - n, pts[i].2);
        if i > 0 {
            let k = i as u32 * 2;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k + 1, k);
        }
    }
    p.add(Shape::mesh(m));
}
pub fn arc(p: &Painter, c: Pos2, r: f32, from: f32, sweep: f32, st: Stroke) {
    if sweep.abs() < 0.003 {
        return;
    }
    let n = ((sweep.abs() * r / 4.0) as usize).clamp(6, 160);
    let v: Vec<Pos2> = (0..=n).map(|i| c + r * Vec2::angled(from + sweep * i as f32 / n as f32)).collect();
    let (s, e) = (v[0], v[n]);
    p.add(Shape::line(v, st));
    p.circle_filled(s, st.width / 2.0, st.color);
    p.circle_filled(e, st.width / 2.0, st.color);
}
fn feather(p: &Painter, o: Pos2, an: f32, len: f32, w: f32, c0: Color32, c1: Color32) {
    let d = Vec2::angled(an);
    let n = 9;
    let v: Vec<_> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let bend = d.rot90() * (t * t * len * 0.10);
            (o + d * len * t + bend, w * (t * PI * 0.94 + 0.12).sin().max(0.0).powf(0.7), mix(c0, c1, t))
        })
        .collect();
    ribbon(p, &v);
}
/// El colibrí. `s` escala, `flap` fase del aleteo, `tilt` inclinación.
pub fn bird(p: &Painter, c: Pos2, s: f32, flap: f32, tilt: f32) {
    let g = |x: f32, y: f32| c + rot(vec2(x, y) * s, tilt);
    let (deep, emer, light, mag, pol) = (
        Color32::from_rgb(6, 74, 58),
        Color32::from_rgb(12, 150, 108),
        Color32::from_rgb(98, 214, 160),
        Color32::from_rgb(222, 38, 102),
        Color32::from_rgb(246, 186, 62),
    );
    let wing = flap.sin();
    // Ala lejana
    for i in 0..6 {
        let k = i as f32 / 5.0;
        feather(p, g(-3.0, -7.0), tilt - PI * 0.46 + 0.25 - wing * 0.55 - k * 0.75, s * (66.0 - 26.0 * k), s * 6.5, a(deep, 0.9), a(emer, 0.55));
    }
    // Cola
    for i in 0..4 {
        let k = i as f32 / 3.0;
        feather(p, g(-24.0, 20.0), tilt + PI * 0.70 + k * 0.30 + wing * 0.03, s * (44.0 - 7.0 * (k - 0.5).abs()), s * 5.0, deep, if i % 2 == 0 { mag } else { emer });
    }
    // Cuerpo: del extremo de la cola a la cabeza
    let body: Vec<_> = (0..=22)
        .map(|i| {
            let t = i as f32 / 22.0;
            let q = |a: f32, b: f32, c: f32| a * (1.0 - t) * (1.0 - t) + 2.0 * b * t * (1.0 - t) + c * t * t;
            let w = 16.5 * (t * 2.75 + 0.12).sin().max(0.0).powf(0.75) * (1.0 - 0.20 * t) + 1.0;
            (g(q(-30.0, -4.0, 25.0), q(27.0, 6.0, -23.0)), w * s, mix(deep, emer, t * 1.5))
        })
        .collect();
    ribbon(p, &body);
    // Vientre claro
    let belly: Vec<_> = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            (g(-13.0 + 28.0 * t, 20.0 - 23.0 * t - 5.0 * (t * PI).sin() + 4.0), s * 5.5 * (t * PI).sin(), a(light, 0.75))
        })
        .collect();
    ribbon(p, &belly);
    // Pico
    ribbon(p, &[(g(33.0, -30.0), 3.0 * s, pol), (g(48.0, -36.0), 1.8 * s, pol), (g(72.0, -43.0), 0.7 * s, pol)]);
    // Cabeza, garganta y ojo
    p.circle_filled(g(26.0, -27.0), 12.5 * s, emer);
    let th: Vec<_> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            (g(33.0 - 13.0 * t, -23.0 + 15.0 * t), s * 6.6 * (t * PI * 0.85 + 0.35).sin().max(0.0), mix(mag, pol, t * 0.45))
        })
        .collect();
    ribbon(p, &th);
    p.circle_filled(g(29.5, -30.0), 3.3 * s, Color32::from_rgb(8, 26, 22));
    p.circle_filled(g(30.6, -31.2), 1.1 * s, Color32::WHITE);
    // Ala cercana
    for i in 0..8 {
        let k = i as f32 / 7.0;
        feather(p, g(4.0, -7.0), tilt - PI * 0.66 - wing * 0.75 - k * 0.95, s * (78.0 - 36.0 * k), s * 7.5, mix(emer, deep, k * 0.6), a(mix(light, pol, k * 0.4), 0.80));
    }
}

/// Aparición escalonada: desplaza y da opacidad según el tiempo de la pantalla.
pub fn appear(ui: &mut Ui, since: f64, order: usize) -> f32 {
    if calm() {
        return 1.0;
    }
    let t = (ui.input(|i| i.time) - since) as f32 - order.min(14) as f32 * 0.035;
    if t < 0.45 {
        ui.ctx().request_repaint();
    }
    ease_out(t / 0.45)
}
pub fn hover(ui: &Ui, r: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(r.id.with("h"), r.hovered() || r.has_focus(), 0.16)
}
fn focus_ring(ui: &Ui, r: &Response, rect: Rect, rad: f32) {
    if r.has_focus() {
        ui.painter().rect_stroke(rect.expand(3.0), rad + 3.0, Stroke::new(2.0, pollen()), StrokeKind::Inside);
    }
}
pub fn hand(r: Response) -> Response {
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    Main,
    Soft,
    Danger,
}
pub fn button(ui: &mut Ui, ic: &str, text: &str, kind: Btn) -> Response {
    button_en(ui, ic, text, kind, true)
}
pub fn button_en(ui: &mut Ui, ic: &str, text: &str, kind: Btn, en: bool) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), bold(14.5), ink());
    let iw = if ic.is_empty() { 0.0 } else { 24.0 };
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + iw + 34.0, 40.0), if en { Sense::click() } else { Sense::hover() });
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, en, text));
    let h = if en { hover(ui, &r) } else { 0.0 };
    let (bg_, fg) = match kind {
        Btn::Main => (mix(green(), ink(), h * 0.18), on_green()),
        Btn::Soft => (mix(soft(), green(), h * 0.16), ink()),
        Btn::Danger => (mix(magenta(), ink(), h * 0.18), if dark() { nav() } else { Color32::WHITE }),
    };
    let k = if en { 1.0 } else { 0.45 };
    let rr = if r.is_pointer_button_down_on() { rect.shrink(1.5) } else { rect };
    ui.painter().rect_filled(rr, 13.0, a(bg_, k));
    if !ic.is_empty() {
        ui.painter().text(rr.left_center() + vec2(25.0, 0.0), Align2::CENTER_CENTER, ic, icon(17.0), a(fg, k));
    }
    ui.painter().galley_with_override_text_color(pos2(rr.left() + 17.0 + iw, rr.center().y - g.size().y / 2.0), g, a(fg, k));
    focus_ring(ui, &r, rect, 13.0);
    hand(r)
}
pub fn icon_button(ui: &mut Ui, ic: &str, tip: &str, col: Color32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    let h = hover(ui, &r);
    ui.painter().circle_filled(rect.center(), 17.0, a(col, 0.05 + 0.15 * h));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, icon(17.0 + h * 1.5), col);
    focus_ring(ui, &r, rect, 17.0);
    hand(r).on_hover_text(tip)
}
/// Interruptor. Devuelve true si se pulsó.
pub fn toggle(ui: &mut Ui, id: egui::Id, on: bool, label: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(50.0, 28.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label));
    let t = ui.ctx().animate_bool_with_time(id, on, 0.22);
    let e = spring(t);
    ui.painter().rect_filled(rect, 14.0, mix(mix(soft(), dim(), 0.35), green(), t));
    let x = rect.left() + 14.0 + 22.0 * e;
    let st = (t * PI).sin() * 5.0;
    ui.painter().rect_filled(Rect::from_center_size(pos2(x, rect.center().y), vec2(20.0 + st, 20.0)), 10.0, Color32::WHITE);
    focus_ring(ui, &r, rect, 14.0);
    hand(r).clicked()
}
pub fn check(ui: &mut Ui, id: egui::Id, on: bool, label: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label));
    let t = ui.ctx().animate_bool_with_time(id, on, 0.18);
    let rr = rect.shrink(2.0);
    ui.painter().rect_filled(rr, 7.0, mix(soft(), green(), t));
    ui.painter().rect_stroke(rr, 7.0, Stroke::new(1.5, mix(dim(), green(), t)), StrokeKind::Inside);
    if t > 0.02 {
        let c = rr.center();
        let (p1, p2, p3) = (c + vec2(-5.0, 0.0), c + vec2(-1.5, 4.0), c + vec2(5.5, -4.0));
        let st = Stroke::new(2.4, on_green());
        ui.painter().line_segment([p1, p1 + (p2 - p1) * (t * 2.0).min(1.0)], st);
        if t > 0.5 {
            ui.painter().line_segment([p2, p2 + (p3 - p2) * (t * 2.0 - 1.0)], st);
        }
    }
    focus_ring(ui, &r, rect, 8.0);
    hand(r).clicked()
}
pub fn text(ui: &mut Ui, s: impl Into<String>, f: egui::FontId, c: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(s).font(f).color(c)).wrap())
}
pub fn panel<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    egui::Frame::new().fill(card_()).corner_radius(18).inner_margin(18).show(ui, f)
}
fn card_() -> Color32 {
    super::theme::card()
}
/// Barra de progreso; valor negativo = indeterminada
pub fn bar(ui: &mut Ui, v: f32, h: f32, col: Color32) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, h / 2.0, soft());
    if v < 0.0 {
        let t = ui.input(|i| i.time) as f32;
        let w = rect.width() * 0.28;
        let x = rect.left() - w + (rect.width() + w) * (t * 0.65).fract();
        p.rect_filled(Rect::from_min_size(pos2(x, rect.top()), vec2(w, h)), h / 2.0, col);
        ui.ctx().request_repaint();
    } else {
        let v = ui.ctx().animate_value_with_time(r.id.with("v"), v.clamp(0.0, 1.0), 0.5);
        if v > 0.0 {
            p.rect_filled(Rect::from_min_size(rect.min, vec2((rect.width() * v).max(h), h)), h / 2.0, col);
        }
    }
}
/// Medidor circular con cifra
pub fn gauge(ui: &mut Ui, size: f32, v: f32, label: &str, val: &str, col: Color32) {
    let (rect, r) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let v = ui.ctx().animate_value_with_time(r.id.with("g"), v.clamp(0.0, 1.0), 0.8);
    let (c, rad) = (rect.center(), size / 2.0 - 7.0);
    arc(ui.painter(), c, rad, PI * 0.75, PI * 1.5, Stroke::new(8.0, soft()));
    arc(ui.painter(), c, rad, PI * 0.75, PI * 1.5 * v, Stroke::new(8.0, col));
    ui.painter().text(c + vec2(0.0, -3.0), Align2::CENTER_CENTER, val, bold(size * 0.17), ink());
    ui.painter().text(c + vec2(0.0, size * 0.36), Align2::CENTER_CENTER, label, body(12.5), dim());
}
/// Radar del antivirus
pub fn radar(p: &Painter, c: Pos2, r: f32, t: f32, active: f32, col: Color32, blips: usize) {
    for i in 1..=3 {
        p.circle_stroke(c, r * i as f32 / 3.0, Stroke::new(1.5, a(col, 0.30)));
    }
    for k in 0..4 {
        let d = Vec2::angled(k as f32 * TAU / 4.0);
        p.line_segment([c + d * r * 0.33, c + d * r], Stroke::new(1.0, a(col, 0.18)));
    }
    if active > 0.01 {
        let an = t * 2.4;
        let n = 34;
        let mut m = Mesh::default();
        m.colored_vertex(c, a(col, 0.45 * active));
        for i in 0..=n {
            let k = i as f32 / n as f32;
            m.colored_vertex(c + r * Vec2::angled(an - k * 1.5), a(col, 0.55 * (1.0 - k) * active));
            if i > 0 {
                m.add_triangle(0, i, i + 1);
            }
        }
        p.add(Shape::mesh(m));
        p.line_segment([c, c + r * Vec2::angled(an)], Stroke::new(2.0, a(col, active)));
    }
    for i in 0..blips.min(12) {
        let an = i as f32 * 2.399 + 0.7;
        let q = c + Vec2::angled(an) * r * (0.35 + 0.55 * ((i * 37 % 100) as f32 / 100.0));
        let b = 0.5 + 0.5 * (t * 4.0 + i as f32).sin();
        p.circle_filled(q, 5.0, magenta());
        p.circle_stroke(q, 6.0 + 8.0 * b, Stroke::new(1.5, a(magenta(), 1.0 - b)));
    }
}
/// Escudo para la pantalla de Windows Update: `k` 0 abierto, 1 bloqueado
pub fn shield(p: &Painter, c: Pos2, s: f32, k: f32, t: f32) {
    let col = mix(pollen(), green(), k);
    for i in 0..3 {
        let f = (t * 0.35 + i as f32 / 3.0).fract();
        p.circle_stroke(c, s * (0.85 + 0.75 * f), Stroke::new(2.0, a(col, (1.0 - f) * 0.35 * k)));
    }
    let half = |x: f32| {
        let pts = [(0.0, -1.0), (0.42, -0.80), (0.86, -0.72), (0.84, 0.05), (0.55, 0.62), (0.0, 1.0)];
        let gap = (1.0 - spring(k)) * 0.16 * x;
        pts.iter().map(|q| c + vec2(q.0 * x + gap, q.1) * s).collect::<Vec<_>>()
    };
    p.add(Shape::convex_polygon(half(1.0), col, Stroke::NONE));
    p.add(Shape::convex_polygon(half(-1.0), mix(col, Color32::BLACK, 0.16), Stroke::NONE));
    let w = Color32::WHITE;
    let bw = s * 0.62;
    let up = (1.0 - spring(k)) * s * 0.16;
    let sh = c + vec2(0.0, -s * 0.10 - up);
    arc(p, sh, s * 0.20, PI, PI, Stroke::new(s * 0.09, w));
    for q in [-1.0, 1.0] {
        let e = if q > 0.0 { up } else { 0.0 };
        p.line_segment([sh + vec2(q * s * 0.20, 0.0), sh + vec2(q * s * 0.20, s * 0.14 + up - e)], Stroke::new(s * 0.09, w));
    }
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, s * 0.22), vec2(bw, s * 0.46)), s * 0.09, w);
    p.circle_filled(c + vec2(0.0, s * 0.19), s * 0.065, col);
    p.line_segment([c + vec2(0.0, s * 0.19), c + vec2(0.0, s * 0.32)], Stroke::new(s * 0.055, col));
}

#[derive(Clone)]
pub struct Bit {
    p: Pos2,
    v: Vec2,
    born: f64,
    c: Color32,
    s: f32,
}
/// Lluvia de pétalos al completar algo
pub fn burst(bits: &mut Vec<Bit>, at: Pos2, now: f64) {
    if calm() {
        return;
    }
    let cs = [green(), magenta(), pollen()];
    for i in 0..46 {
        let r = |k: usize| ((i * k * 7919 + 13) % 1000) as f32 / 1000.0;
        bits.push(Bit { p: at, v: Vec2::angled(r(3) * TAU) * (120.0 + 330.0 * r(5)) - vec2(0.0, 130.0), born: now, c: cs[i % 3], s: 3.0 + 5.0 * r(7) });
    }
}
pub fn bits(p: &Painter, v: &mut Vec<Bit>, now: f64) {
    v.retain(|b| now - b.born < 1.5);
    for b in v.iter() {
        let t = (now - b.born) as f32;
        let q = b.p + b.v * t * (1.0 - 0.28 * t) + vec2(0.0, 240.0 * t * t);
        let d = Vec2::angled(t * 6.0 + b.s) * b.s;
        let n = d.rot90() * 0.5;
        p.add(Shape::convex_polygon(vec![q - d, q + n, q + d, q - n], a(b.c, 1.5 - t), Stroke::NONE));
    }
}
