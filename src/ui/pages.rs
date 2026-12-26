//! Contenido de cada pantalla.
use super::draw::*;
use super::theme::*;
use super::{field, After, App, View};
use crate::catalog::{self, Risk};
use crate::engine::{Job, Kind, Step};
use crate::{apps, av, cleaner, monitor, reg, sys, tweaks, wu};
use eframe::egui::{self, emath::TSTransform, pos2, vec2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, Ui, UiBuilder, Vec2};
use egui_phosphor::fill as ph;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::Ordering::Relaxed;

const GAP: f32 = 12.0;
/// Cuadrícula de tarjetas del mismo tamaño; solo dibuja las visibles.
fn grid(ui: &mut Ui, since: f64, n: usize, min_w: f32, h: f32, mut f: impl FnMut(&mut Ui, usize)) {
    let w = ui.available_width();
    let cols = (((w + GAP) / (min_w + GAP)).floor() as usize).max(1);
    let cw = (w - GAP * (cols - 1) as f32) / cols as f32;
    ui.spacing_mut().item_spacing.y = GAP;
    for row in 0..n.div_ceil(cols) {
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        if !ui.is_rect_visible(rect) {
            continue;
        }
        for c in 0..cols {
            let i = row * cols + c;
            if i >= n {
                break;
            }
            let r = Rect::from_min_size(rect.min + vec2(c as f32 * (cw + GAP), 0.0), vec2(cw, h));
            let mut ch = ui.new_child(UiBuilder::new().max_rect(r).id_salt(("g", i)));
            let k = appear(&mut ch, since, i + 1);
            ch.set_opacity(k);
            ch.with_visual_transform(TSTransform::from_translation(vec2(0.0, (1.0 - k) * 22.0)), |ui| f(ui, i));
        }
    }
}
fn tile(ui: &mut Ui, label: &str) -> (Rect, egui::Response, f32) {
    let rect = ui.max_rect();
    let r = hand(ui.interact(rect, ui.id().with("tile"), Sense::click()));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let h = hover(ui, &r);
    ui.painter().rect_filled(rect, 16.0, mix(card(), green(), h * 0.09));
    if r.has_focus() {
        ui.painter().rect_stroke(rect, 16.0, Stroke::new(2.0, pollen()), egui::StrokeKind::Inside);
    }
    (rect, r, h)
}
pub fn chips(ui: &mut Ui, sel: &mut usize, items: &[&str]) -> bool {
    let mut ch = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (i, t) in items.iter().enumerate() {
            let g = ui.painter().layout_no_wrap(t.to_string(), bold(13.5), ink());
            let (rect, r) = ui.allocate_exact_size(g.size() + vec2(28.0, 16.0), Sense::click());
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, *sel == i, *t));
            let on = ui.ctx().animate_bool_with_time(r.id.with("s"), *sel == i, 0.18);
            let h = hover(ui, &r);
            ui.painter().rect_filled(rect, rect.height() / 2.0, mix(mix(soft(), green(), h * 0.15), green(), on));
            ui.painter().galley_with_override_text_color(rect.min + vec2(14.0, 8.0), g, mix(ink(), on_green(), on));
            if hand(r).clicked() && *sel != i {
                *sel = i;
                ch = true;
            }
        }
    });
    ch
}
pub fn row_line(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    f(&mut c);
    ui.painter().hline(rect.x_range(), rect.bottom() + 5.0, Stroke::new(1.0, a(line(), 0.8)));
}
/// Texto principal y secundario que deja `right` px libres para controles
pub fn two(ui: &mut Ui, t: &str, d: &str, right: f32) {
    let w = (ui.available_width() - right).max(60.0);
    ui.allocate_ui_with_layout(vec2(w, 40.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(w);
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.add(egui::Label::new(egui::RichText::new(t).font(bold(14.5)).color(ink())).truncate());
        ui.add(egui::Label::new(egui::RichText::new(d).font(body(12.8)).color(dim())).truncate()).on_hover_text(d);
    });
}

impl App {
    pub fn page(&mut self, ui: &mut Ui) {
        let since = self.since;
        let k = appear(ui, since, 0);
        egui::ScrollArea::vertical().id_salt((self.view as u8, self.tab)).auto_shrink(false).show(ui, |ui| {
            let m = ((ui.available_width() - 1120.0) / 2.0).max(26.0);
            egui::Frame::new().inner_margin(egui::Margin { left: m.min(120.0) as i8, right: m.min(120.0) as i8, top: 24, bottom: 30 }).show(ui, |ui| {
                ui.set_opacity(k);
                ui.with_visual_transform(TSTransform::from_translation(vec2(0.0, (1.0 - k) * 18.0)), |ui| match self.view {
                    View::Home => self.home(ui),
                    View::Pc => self.pc(ui),
                    View::Clean => self.clean(ui),
                    View::Speed => self.speed(ui),
                    View::Virus => self.virus(ui),
                    View::Fix => self.fix(ui),
                    View::Programs => self.progs(ui),
                    View::Update => self.update_view(ui),
                    View::Tech => self.tech(ui),
                    View::License => self.license(ui),
                });
            });
        });
    }
    pub(super) fn head(&mut self, ui: &mut Ui, t: &str, s: &str) {
        ui.spacing_mut().item_spacing.y = 4.0;
        text(ui, t, bold(28.0), ink());
        text(ui, s, body(15.0), dim());
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 10.0;
    }

    /// Franja que avisa en Community de que una pantalla requiere Enterprise
    fn pro_note(&mut self, ui: &mut Ui, s: &str) {
        if self.has_enterprise() {
            return;
        }
        card_(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(ph::CROWN).font(icon(24.0)).color(amber()));
                two(ui, s, &format!("US$ {} al mes o US$ {} al año", crate::edition::MONTHLY, crate::edition::YEARLY), 150.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, "", "Ver planes", Btn::Main).clicked() {
                        self.go_license(self.clock);
                    }
                });
            });
        });
    }

    // ───────── Inicio
    fn home(&mut self, ui: &mut Ui) {
        let s = self.mon.snap.lock().unwrap().clone();
        let junk = (!self.junk.running.load(Relaxed)).then(|| self.junk.total());
        let (score, why) = monitor::health(&s, junk, self.pending_threats());
        let ready = s.ready;
        let boost = self.boost.clone();
        let scanning = self.scan.running.load(Relaxed);
        let working = boost.is_some();
        let now = ui.input(|i| i.time) as f32;
        let t = if calm() { 0.0 } else { now };

        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 360.0), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 24.0, nav());
        // Follaje en movimiento
        for i in 0..7 {
            let f = i as f32;
            let c = pos2(r.left() + r.width() * (0.42 + 0.10 * f), r.bottom() + 24.0);
            let an = -PI / 2.0 + (f - 3.0) * 0.17 + (t * 0.45 + f * 1.3).sin() * 0.05;
            let d = Vec2::angled(an);
            let len = 170.0 + 60.0 * ((f * 2.7).sin() + 1.0);
            let v: Vec<_> = (0..=14)
                .map(|j| {
                    let q = j as f32 / 14.0;
                    (c + d * len * q + d.rot90() * (q * q * 26.0 * (f - 3.0) / 3.0), 30.0 * (q * PI).sin().max(0.0).powf(0.8), a(Color32::from_rgb(24, 92, 72), 0.55))
                })
                .collect();
            ribbon(&p, &v);
        }
        // Flor de la salud: diez pétalos, uno por cada 10 puntos
        let val = ui.ctx().animate_value_with_time("score".into(), if ready { score as f32 } else { 0.0 }, 1.4);
        let small = r.width() < 760.0;
        let fr = if small { 74.0 } else { 98.0 };
        let c = pos2(r.right() - fr - 58.0, r.center().y + 8.0);
        let spin = if working { t * 0.9 } else { (t * 0.5).sin() * 0.05 };
        for i in 0..10 {
            let on = (val / 10.0 - i as f32).clamp(0.0, 1.0);
            let on = if ready { on } else { 0.25 + 0.25 * (t * 3.0 - i as f32 * 0.6).sin() };
            let an = -PI / 2.0 + TAU * (i as f32 + 0.5) / 10.0 + spin;
            let d = Vec2::angled(an);
            let len = fr * (0.80 + 0.20 * spring(on)) + (t * 1.7 + i as f32).sin() * 1.5;
            let hot = mix(Color32::from_rgb(222, 38, 102), Color32::from_rgb(255, 120, 150), (i % 2) as f32);
            let v: Vec<_> = (0..=14)
                .map(|j| {
                    let q = j as f32 / 14.0;
                    (c + d * (fr * 0.36 + (len - fr * 0.36) * q), fr * 0.245 * (q * PI * 0.88 + 0.32).sin().max(0.0), mix(Color32::from_rgb(33, 76, 64), mix(hot, Color32::from_rgb(255, 180, 175), q * 0.35), on))
                })
                .collect();
            ribbon(&p, &v);
        }
        p.circle_filled(c, fr * 0.40, Color32::from_rgb(246, 186, 62));
        p.text(c, Align2::CENTER_CENTER, if ready { format!("{val:.0}") } else { "…".into() }, bold(fr * 0.40), Color32::from_rgb(40, 28, 4));
        // El colibrí se acerca a la flor; al trabajar vuela a su alrededor
        if !small || working {
            let hov = vec2((t * 1.1).sin() * 7.0, (t * 1.9).sin() * 6.0);
            let bc = c + vec2(-fr * 0.42 - 118.0, 58.0) + hov;
            bird(&p, bc, 1.12, t * if working { 30.0 } else { 17.0 }, (t * 1.1).cos() * 0.04);
        }

        // Texto
        let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(32.0, 30.0), pos2((c.x - fr - if small { 20.0 } else { 175.0 }).max(r.left() + 300.0), r.bottom() - 24.0))));
        let u = &mut u;
        let white = Color32::from_rgb(240, 248, 243);
        let (h1, h2) = if let Some(b) = &boost {
            let l = b.lines.lock().unwrap().last().map(|l| l.1.clone()).unwrap_or_default();
            if scanning { ("Buscando virus…".to_string(), format!("{} archivos revisados", self.scan.files.load(Relaxed))) } else { ("Poniendo tu PC a punto…".into(), l.chars().take(90).collect()) }
        } else if !ready {
            ("Revisando tu PC…".into(), "Mido el disco, la memoria y los programas de inicio.".into())
        } else {
            let h = match score {
                90.. => "Tu PC vuela",
                75..=89 => "Tu PC está bien",
                55..=74 => "A tu PC le vendría bien un cuidado",
                _ => "Tu PC necesita atención",
            };
            (h.to_string(), why.first().map(|w| format!("{}.", w.0)).unwrap_or("Todo en orden. No hay nada urgente que hacer.".into()))
        };
        // Edición, siempre a la vista
        let ent = self.lic.enterprise();
        let (ic, name, fg, bg) = if ent {
            (ph::CROWN, "Enterprise Edition", Color32::from_rgb(38, 26, 2), Color32::from_rgb(246, 186, 62))
        } else {
            (ph::PLANT, "Community Edition", Color32::from_rgb(6, 32, 26), Color32::from_rgb(98, 217, 162))
        };
        u.horizontal(|ui| {
            let g = ui.painter().layout_no_wrap(name.into(), bold(16.0), fg);
            let (b, resp) = ui.allocate_exact_size(vec2(g.size().x + 54.0, 34.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
            ui.painter().rect_filled(b.expand(hover(ui, &resp)), 17.0, bg);
            ui.painter().text(b.left_center() + vec2(21.0, 0.0), Align2::CENTER_CENTER, ic, icon(19.0), fg);
            ui.painter().galley(pos2(b.left() + 36.0, b.center().y - g.size().y / 2.0), g, fg);
            if hand(resp).on_hover_text("Ver tu edición y los planes").clicked() {
                self.go_license(now as f64);
            }
        });
        u.add_space(4.0);
        text(u, h1, bold(if small { 26.0 } else { 33.0 }), white);
        text(u, h2, body(15.5), Color32::from_rgb(170, 205, 190));
        u.add_space(12.0);
        if working {
            u.set_max_width(300.0);
            bar(u, boost.as_ref().map(|b| if scanning { -1.0 } else { b.progress() }).unwrap_or(-1.0), 8.0, Color32::from_rgb(246, 186, 62));
            u.add_space(6.0);
            if button(u, ph::STOP, "Detener", Btn::Soft).clicked() {
                self.scan.stop.store(true, Relaxed);
                if let Some(b) = &boost {
                    b.cancel.store(true, Relaxed);
                }
            }
        } else {
            let g = u.painter().layout_no_wrap("Dar mantenimiento".into(), bold(18.0), white);
            let (b, resp) = u.allocate_exact_size(g.size() + vec2(84.0, 32.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Dar mantenimiento"));
            let h = hover(u, &resp);
            let pulse = (t * 0.55).fract();
            u.painter().rect_stroke(b.expand(pulse * 9.0), 20.0 + pulse * 9.0, Stroke::new(2.0, a(Color32::from_rgb(246, 186, 62), (1.0 - pulse) * 0.6)), egui::StrokeKind::Outside);
            u.painter().rect_filled(b.expand(h * 2.0), 20.0, Color32::from_rgb(246, 186, 62));
            let dk = Color32::from_rgb(38, 26, 2);
            u.painter().text(b.left_center() + vec2(32.0, 0.0), Align2::CENTER_CENTER, ph::SPARKLE, icon(22.0), dk);
            u.painter().galley_with_override_text_color(b.min + vec2(54.0, 15.0), g, dk);
            if hand(resp).clicked() {
                self.start_boost();
            }
            u.add_space(4.0);
            text(u, "Limpia temporales, optimiza el disco, libera memoria y busca virus. No toca tus documentos ni la papelera.", body(13.0), Color32::from_rgb(150, 188, 172));
        }

        ui.add_space(4.0);
        // Medidores en vivo
        let w = ui.available_width();
        let cols = if w > 820.0 { 2 } else { 1 };
        let cw = (w - GAP * (cols - 1) as f32) / cols as f32;
        let panels = |ui: &mut Ui, me: &mut App, n: usize| {
            ui.set_width(cw);
            card_h(ui, 214.0, |ui| if n == 0 { me.live(ui, &s) } else { me.advice(ui, &why, ready) });
        };
        if cols == 2 {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for n in 0..2 {
                    ui.vertical(|ui| panels(ui, self, n));
                }
            });
        } else {
            for n in 0..2 {
                panels(ui, self, n);
            }
        }
        ui.add_space(2.0);
        text(ui, format!("{}  ·  {}  ·  Encendida hace {}", s.os, s.cpu_name, dur(s.uptime)), body(12.5), dim());
    }
    fn live(&mut self, ui: &mut Ui, s: &monitor::Snap) {
        text(ui, "Ahora mismo", bold(16.0), ink());
        let mem = s.mem_used as f32 / s.mem_total.max(1) as f32;
        let d = s.disks.iter().find(|d| d.name.eq_ignore_ascii_case("C:")).cloned().unwrap_or_default();
        let dk = 1.0 - d.free as f32 / d.total.max(1) as f32;
        let col = |v: f32| if v > 0.88 { magenta() } else if v > 0.72 { pollen() } else { green() };
        ui.horizontal(|ui| {
            let sz = ((ui.available_width() - 24.0) / 3.0).min(112.0);
            ui.spacing_mut().item_spacing.x = ((ui.available_width() - sz * 3.0) / 2.0).clamp(8.0, 40.0);
            gauge(ui, sz, s.cpu / 100.0, "Procesador", &format!("{:.0} %", s.cpu), col(s.cpu / 100.0));
            gauge(ui, sz, mem, "Memoria", &format!("{:.0} %", mem * 100.0), col(mem));
            gauge(ui, sz, dk, "Disco C:", &format!("{:.0} %", dk * 100.0), col(dk));
        });
        text(ui, format!("Red: {}/s bajada, {}/s subida  ·  {} libres en C:", sys::human(s.down), sys::human(s.up), sys::human(d.free)), body(13.0), dim());
    }
    fn advice(&mut self, ui: &mut Ui, why: &[(String, u32)], ready: bool) {
        text(ui, "Qué puedes mejorar", bold(16.0), ink());
        if !ready {
            text(ui, "Calculando…", body(14.0), dim());
            return;
        }
        if why.is_empty() {
            text(ui, "Nada pendiente. Vuelve en un par de semanas.", body(14.5), dim());
        }
        let now = ui.input(|i| i.time);
        for (w, _) in why.iter().take(3) {
            let (lab, v, tab) = if w.contains("arrancan") {
                ("Elegir", View::Speed, 1)
            } else if w.contains("amenazas") || w.contains("Defender") {
                ("Revisar", View::Virus, 0)
            } else if w.contains("Memoria") {
                ("Ver qué la usa", View::Tech, 1)
            } else if w.contains("reiniciar") {
                ("", View::Home, 0)
            } else if w.contains("innecesarios") {
                ("Limpiar", View::Clean, 0)
            } else {
                ("Liberar", View::Clean, 1)
            };
            ui.horizontal(|ui| {
                ui.set_height(40.0);
                let bw = if lab.is_empty() { 0.0 } else { 140.0 };
                ui.allocate_ui_with_layout(vec2(ui.available_width() - bw, 40.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(egui::Label::new(egui::RichText::new(w).font(body(14.5)).color(ink())).truncate());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !lab.is_empty() && button(ui, "", lab, Btn::Soft).clicked() {
                        self.go(v, now);
                        self.tab = tab;
                    }
                });
            });
        }
    }
    fn start_boost(&mut self) {
        let sel: Vec<usize> = cleaner::CATS.iter().enumerate().filter(|(_, c)| c.default && (self.admin || !c.admin)).map(|c| c.0).collect();
        let mut st: Vec<Step> = vec![];
        if self.admin {
            // Si la restauración está desactivada se avisa, pero la limpieza continúa: no toca configuración.
            st.push(Step::Native(Box::new(|j: &Job| {
                if let Err(e) = catalog::restore_point(j) {
                    j.log(Kind::Out, e);
                }
                Ok(())
            })));
        }
        st.push(Step::Native(Box::new(move |j: &Job| {
            j.log(Kind::Out, "Limpiando archivos temporales…");
            cleaner::clean(&sel, j)
        })));
        st.push(Step::Cmd("ipconfig /flushdns".into()));
        if self.admin {
            st.push(Step::Native(Box::new(|j: &Job| {
                j.log(Kind::Out, "Optimizando el disco del sistema…");
                Ok(())
            })));
            st.push(Step::Ps("$l=$env:SystemDrive.Substring(0,1);$t=(Get-Partition -DriveLetter $l | Get-Disk | Get-PhysicalDisk -EA 0).MediaType;if($t -contains 'SSD'){Optimize-Volume -DriveLetter $l -ReTrim -EA Stop;'SSD optimizado.'}else{'Disco duro detectado: usa «Optimizar disco» en Modo técnico cuando no necesites la PC.'}".into()));
        }
        st.push(Step::Native(Box::new(catalog::free_ram)));
        let j = self.submit("Mantenimiento completo", false, st, After::Scan);
        self.boost = Some(j);
    }

    // ───────── Mi PC
    fn pc(&mut self, ui: &mut Ui) {
        self.head(ui, "Mi PC", "Qué tiene tu equipo, qué admite y qué conviene mejorar.");
        let Some(h) = self.hw.get() else {
            bar(ui, -1.0, 6.0, green());
            text(ui, "Leyendo la placa, la memoria y los discos…", body(14.5), dim());
            return;
        };
        ui.horizontal_wrapped(|ui| {
            if button(ui, ph::COPY, "Copiar ficha", Btn::Main).clicked() {
                ui.ctx().copy_text(h.sheet());
                self.toast(ui.ctx(), true, "Ficha copiada. Pégala en un mensaje a tu técnico o tienda.");
            }
            if button(ui, ph::DOWNLOAD_SIMPLE, "Guardar", Btn::Soft).clicked() {
                if let Some(p) = rfd::FileDialog::new().set_file_name("ficha_equipo.txt").add_filter("Texto", &["txt"]).save_file() {
                    // Con BOM para que cualquier editor muestre bien los acentos
                    let r = std::fs::write(p, format!("\u{feff}{}", h.sheet()));
                    self.toast(ui.ctx(), r.is_ok(), r.err().map(|e| e.to_string()).unwrap_or("Ficha guardada".into()));
                }
            }
            if !h.b.board.is_empty() && button(ui, ph::MAGNIFYING_GLASS, "Buscar mi placa en la web", Btn::Soft).on_hover_text("Abre el navegador con el modelo de tu placa para ver la lista oficial de procesadores y memorias").clicked() {
                let q: String = format!("{} {} CPU support list memory QVL", h.b.board_maker, h.b.board).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
                if let Err(e) = crate::engine::open(&format!("https://www.google.com/search?q={q}")) {
                    self.toast(ui.ctx(), false, e);
                }
            }
        });
        ui.add_space(4.0);

        text(ui, "Qué conviene mejorar", bold(17.0), ink());
        card_(ui, |ui| {
            for t in &h.tips {
                ui.horizontal_top(|ui| {
                    let (ic, c) = match t.level {
                        0 => (ph::WARNING, magenta()),
                        1 => (ph::SPARKLE, amber()),
                        _ => (ph::INFO, green()),
                    };
                    ui.label(egui::RichText::new(ic).font(icon(21.0)).color(c));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        text(ui, &t.title, bold(15.0), ink());
                        text(ui, &t.why, body(13.5), dim());
                    });
                });
            }
        });

        // Memoria: un módulo dibujado por cada ranura
        let (b, tot) = (&h.b, h.ram());
        text(ui, format!("Memoria: {} en {} de {} ranuras", crate::hw::gbs(tot), b.slots.len() - h.free(), b.slots.len()), bold(17.0), ink());
        let since = self.since;
        if !b.slots.is_empty() {
            let w = ui.available_width();
            let cols = if w > 760.0 { b.slots.len().clamp(1, 4) } else { 2 };
            let mw = ((w - GAP * (cols - 1) as f32) / cols as f32 - 1.0).min(420.0);
            grid(ui, since, b.slots.len(), mw, 138.0, |ui, i| {
                let s = &b.slots[i];
                let r = ui.max_rect();
                let p = ui.painter().clone();
                let on = s.size > 0;
                if on {
                    p.rect_filled(r, 14.0, card());
                } else {
                    p.rect_stroke(r.shrink(1.0), 14.0, Stroke::new(1.5, a(dim(), 0.55)), egui::StrokeKind::Inside);
                }
                // Chips y contactos
                let m = Rect::from_min_size(r.min + vec2(14.0, 14.0), vec2(r.width() - 28.0, 32.0));
                p.rect_filled(m, 4.0, if on { Color32::from_rgb(12, 110, 82) } else { soft() });
                for k in 0..8 {
                    let x = m.left() + 7.0 + (m.width() - 14.0) * (k as f32 + 0.5) / 8.0;
                    p.rect_filled(Rect::from_center_size(pos2(x, m.center().y - 3.0), vec2((m.width() / 8.0 - 6.0).max(4.0), 15.0)), 2.0, if on { nav() } else { a(dim(), 0.18) });
                }
                if on {
                    p.rect_filled(Rect::from_min_size(m.left_bottom() - vec2(0.0, 4.0), vec2(m.width(), 4.0)), 1.0, pollen());
                }
                let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(14.0, 53.0), r.max - vec2(12.0, 6.0))));
                u.spacing_mut().item_spacing.y = 1.0;
                let ln = |ui: &mut Ui, t: String, f, c| {
                    ui.add(egui::Label::new(egui::RichText::new(&t).font(f).color(c)).truncate()).on_hover_text(t);
                };
                if on {
                    ln(&mut u, format!("{} {}", crate::hw::gbs(s.size), s.kind), bold(17.0), ink());
                    ln(&mut u, format!("Va a {} MHz, admite {}", s.now_mhz, s.max_mhz), body(13.0), ink());
                    ln(&mut u, format!("{} {}", s.maker, s.part), body(12.5), dim());
                } else {
                    ln(&mut u, "Libre".into(), bold(17.0), green());
                    ln(&mut u, "Puedes agregar un módulo".into(), body(13.0), dim());
                }
                ln(&mut u, s.name.clone(), body(12.5), dim());
            });
        }
        let yes = |x: bool| if x { "Sí" } else { "No" }.to_string();
        let mut mem = vec![("Máximo según la placa", if b.max_ram > 0 { crate::hw::gbs(b.max_ram) } else { "No publicado".into() }, false)];
        if b.max_ram > 0 && !b.slots.is_empty() {
            mem.push(("Por ranura", format!("Hasta {}", crate::hw::gbs(b.max_ram / b.slots.len() as u64)), false));
        }
        if let Some((k, m)) = h.cpu_ram {
            mem.push(("Velocidad que admite tu procesador", format!("{k}-{m} MHz"), true));
        }
        if let Some(p) = h.plat {
            mem.push(("Velocidad de la plataforma", p.ram.into(), true));
        }
        facts(ui, &mem);

        text(ui, "Procesador y placa", bold(17.0), ink());
        let mut v = vec![
            ("Procesador", b.cpu.clone(), false),
            ("Núcleos e hilos", format!("{} núcleos, {} hilos · {:.1} GHz base · {} MB de caché L3", b.cores, b.threads, h.mhz as f32 / 1000.0, h.l3 / 1024), false),
            ("Zócalo", if b.sockets > 1 { format!("{} ({} zócalos)", h.socket, b.sockets) } else { h.socket.clone() }, h.plat.is_some()),
        ];
        if let Some(p) = h.plat {
            v.push(("Procesadores que admite", p.cpus.into(), true));
            v.push(("El más potente", p.top.into(), true));
            if !p.note.is_empty() {
                v.push(("Ten en cuenta", p.note.into(), true));
            }
        } else {
            v.push(("¿Se puede cambiar?", if h.soldered() { "No, en portátiles suele ir soldado" } else { "Consulta la web del fabricante de la placa" }.into(), true));
        }
        v.push(("Placa", format!("{} {}", b.board_maker, b.board), false));
        if let Some(c) = h.chipset {
            v.push(("Chipset", c.into(), false));
        }
        v.push(("BIOS", b.bios.clone(), false));
        v.push(("Arranque", format!("{} · Arranque seguro: {} · TPM: {}", if h.uefi { "UEFI" } else { "BIOS heredado" }, h.secure.map(yes).unwrap_or("no disponible".into()), h.tpm.clone().unwrap_or("no detectado".into())), false));
        facts(ui, &v);

        text(ui, "Discos y gráficos", bold(17.0), ink());
        let mut v: Vec<(&str, String, bool)> = vec![];
        for d in &h.drives {
            let k = match (d.media.as_str(), d.bus.as_str()) {
                (_, "NVMe") => "SSD NVMe",
                ("SSD", _) => "SSD SATA",
                ("HDD", _) => "Disco mecánico",
                (_, "USB") => "Unidad USB",
                _ => "Disco",
            };
            let mut s = format!("{k} · {} · {}", sys::human(d.size), if d.health == "Healthy" { "Sano" } else { "Revisar" });
            if let Some(w) = d.wear {
                s += &format!(" · {w:.0} % de desgaste");
            }
            if let Some(x) = d.hours {
                s += &format!(" · {x} horas de uso");
            }
            if d.system {
                s += " · Windows está aquí";
            }
            v.push((&d.name, s, false));
        }
        for g in &h.gpus {
            v.push((&g.name, format!("Gráficos · {} de memoria · controlador {}", crate::hw::gbs(g.vram), g.driver), false));
        }
        facts(ui, &v);

        if !b.ports.is_empty() {
            text(ui, "Ranuras de expansión", bold(17.0), ink());
            if h.ports_doubtful() {
                text(ui, "Tu placa informa el mismo estado en todas, así que no es fiable. Confírmalo abriendo el equipo.", body(13.5), amber());
            }
            let v: Vec<_> = b.ports.iter().map(|p| (p.name.as_str(), format!("{} · {}", p.kind, match p.used { _ if h.ports_doubtful() => "Estado no fiable", Some(true) => "Ocupada", Some(false) => "Libre", _ => "Estado desconocido" }), false)).collect();
            facts(ui, &v);
        }
        text(ui, "«Referencia» indica datos generales de la plataforma, no leídos de tu equipo. Antes de comprar, confírmalos en la web del fabricante de la placa.", body(13.0), dim());
        if self.tab == 9 {
            ui.scroll_to_cursor(Some(Align::Max));
        }
    }

    // ───────── Limpiar
    fn clean(&mut self, ui: &mut Ui) {
        self.head(ui, "Limpiar", "Recupera espacio borrando lo que Windows y tus programas ya no necesitan.");
        let mut t = self.tab;
        if chips(ui, &mut t, &["Archivos innecesarios", "Archivos gigantes"]) {
            self.tab = t;
        }
        ui.add_space(6.0);
        if self.tab == 1 {
            return self.big_files(ui);
        }
        let sizes = self.junk.sizes.lock().unwrap().clone();
        let run = self.junk.running.load(Relaxed);
        let ok = |i: usize, me: &App| me.sel[i] && (me.admin || !cleaner::CATS[i].admin);
        let total: u64 = (0..sizes.len()).filter(|i| ok(*i, self)).filter_map(|i| sizes[i]).sum();
        card_(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let v = ui.ctx().animate_value_with_time("junk".into(), total as f32, 0.7);
                    text(ui, sys::human(v as u64), bold(38.0), green());
                    text(ui, if run { "Midiendo…" } else { "se pueden liberar con tu selección" }, body(14.0), dim());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pick: Vec<usize> = (0..cleaner::CATS.len()).filter(|i| ok(*i, self)).collect();
                    if button_en(ui, ph::BROOM, "Limpiar ahora", Btn::Main, !run && !pick.is_empty() && self.eng.pending() == 0).clicked() {
                        let bin = pick.iter().any(|i| matches!(cleaner::CATS[*i].kind, cleaner::K::Recycle));
                        let go = move |me: &mut App| {
                            me.submit("Limpieza", false, vec![Step::Native(Box::new(move |j: &Job| cleaner::clean(&pick, j)))], After::Clean);
                        };
                        if bin {
                            self.confirm("¿Vaciar también la papelera?", "Los archivos de la papelera se borrarán para siempre.", "Limpiar y vaciar", true, Box::new(go));
                        } else {
                            go(self);
                        }
                    }
                    if button_en(ui, ph::ARROW_CLOCKWISE, "Medir de nuevo", Btn::Soft, !run).clicked() {
                        self.junk.start();
                    }
                });
            });
        });
        let since = self.since;
        let mx = sizes.iter().flatten().max().copied().unwrap_or(1).max(1);
        grid(ui, since, cleaner::CATS.len(), 330.0, 98.0, |ui, i| {
            let c = &cleaner::CATS[i];
            let lock = c.admin && !self.admin;
            let on = self.sel[i] && !lock;
            let (r, resp, _) = tile(ui, c.name);
            if resp.clicked() {
                if lock {
                    self.need_admin();
                } else {
                    self.sel[i] ^= true;
                }
            }
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(r.min + vec2(14.0, 15.0), vec2(28.0, 28.0))));
            if lock {
                u.painter().text(r.min + vec2(27.0, 28.0), Align2::CENTER_CENTER, ph::LOCK_KEY, icon(19.0), dim());
            } else if check(&mut u, resp.id.with("c"), on, c.name) {
                self.sel[i] ^= true;
            }
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(52.0, 13.0), r.max - vec2(14.0, 10.0))));
            u.spacing_mut().item_spacing.y = 2.0;
            u.horizontal(|ui| {
                let sz = sizes.get(i).copied().flatten().map(sys::human).unwrap_or("…".into());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(egui::RichText::new(sz).font(bold(14.5)).color(if on { green() } else { dim() }));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(egui::RichText::new(c.name).font(bold(14.5)).color(ink())).truncate()));
                });
            });
            text(&mut u, c.desc, body(12.8), dim());
            let f = (sizes.get(i).copied().flatten().unwrap_or(0) as f32 / mx as f32).sqrt();
            let f = ui.ctx().animate_value_with_time(resp.id.with("f"), f, 0.8);
            let br = Rect::from_min_size(pos2(r.left() + 16.0, r.bottom() - 8.0), vec2((r.width() - 32.0) * f, 3.0));
            ui.painter().rect_filled(br, 1.5, if on { green() } else { line() });
        });
    }
    fn big_files(&mut self, ui: &mut Ui) {
        let run = self.big.running.load(Relaxed);
        ui.horizontal(|ui| {
            if run {
                if button(ui, ph::STOP, "Detener", Btn::Soft).clicked() {
                    self.big.running.store(false, Relaxed);
                }
                text(ui, format!("{} archivos revisados", self.big.seen.load(Relaxed)), body(14.0), dim());
            } else {
                if button(ui, ph::USER, "Buscar en mi carpeta", Btn::Main).clicked() {
                    if let Some(p) = sys::env_dir("USERPROFILE") {
                        self.big.start(p);
                    }
                }
                let ds: Vec<String> = self.mon.snap.lock().unwrap().disks.iter().map(|d| d.name.clone()).collect();
                for d in ds {
                    if button(ui, ph::HARD_DRIVE, &d, Btn::Soft).clicked() {
                        self.big.start(format!("{d}\\").into());
                    }
                }
            }
        });
        if run {
            bar(ui, -1.0, 6.0, green());
        }
        let l = self.big.files.lock().unwrap().clone();
        if l.is_empty() {
            text(ui, if run { "Buscando archivos de más de 50 MB…" } else { "Encuentra archivos de más de 50 MB. Colibrí no los borra: te lleva a su carpeta para que tú decidas." }, body(14.5), dim());
            return;
        }
        let mx = l[0].0 as f32;
        card_(ui, |ui| {
            for (s, p) in l.iter().take(100) {
                row_line(ui, |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(90.0, 30.0), Sense::hover());
                    ui.painter().rect_filled(Rect::from_min_size(r.left_bottom() - vec2(0.0, 4.0), vec2(90.0 * *s as f32 / mx, 4.0)), 2.0, pollen());
                    ui.painter().text(r.left_center() - vec2(0.0, 3.0), Align2::LEFT_CENTER, sys::human(*s), bold(14.0), ink());
                    two(ui, &p.file_name().unwrap_or_default().to_string_lossy(), &p.parent().map(|x| x.display().to_string()).unwrap_or_default(), 60.0);
                    if icon_button(ui, ph::FOLDER_OPEN, "Abrir carpeta", green()).clicked() {
                        reveal(p);
                    }
                });
            }
        });
    }

    // ───────── Acelerar
    fn speed(&mut self, ui: &mut Ui) {
        self.head(ui, "Acelerar", "Quita lo que frena a Windows. Cada interruptor se puede deshacer.");
        let mut t = self.tab;
        if chips(ui, &mut t, &["Ajustes", "Programas de inicio"]) {
            self.tab = t;
        }
        ui.add_space(6.0);
        if self.tab == 0 {
            for g in tweaks::GROUPS {
                text(ui, *g, bold(17.0), ink());
                self.tweak_grid(ui, g);
                ui.add_space(8.0);
            }
            return;
        }
        let on = self.startup.iter().filter(|s| s.on).count();
        text(ui, format!("{on} de {} programas se abren al encender la PC. Apagarlos no los desinstala.", self.startup.len()), body(14.5), dim());
        let list = self.startup.clone();
        card_(ui, |ui| {
            if list.is_empty() {
                text(ui, "Ningún programa arranca con Windows.", body(14.5), dim());
            }
            for (i, s) in list.iter().enumerate() {
                row_line(ui, |ui| {
                    two(ui, &s.name, &s.cmd, 120.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle(ui, egui::Id::new(("st", i)), s.on, &s.name) {
                            if s.lm && !self.admin {
                                self.need_admin();
                            } else {
                                match apps::set_startup(s, !s.on) {
                                    Ok(_) => self.refresh_startup(),
                                    Err(e) => self.toast(ui.ctx(), false, e),
                                }
                            }
                        }
                        if s.exe.is_none() {
                            ui.label(egui::RichText::new(ph::WARNING).font(icon(18.0)).color(amber())).on_hover_text("El programa ya no existe o no se pudo ubicar");
                        }
                    });
                });
            }
        });
    }
    fn tweak_grid(&mut self, ui: &mut Ui, g: &str) {
        let ids: Vec<usize> = (0..tweaks::TWEAKS.len()).filter(|i| tweaks::TWEAKS[*i].group == g).collect();
        let since = self.since;
        grid(ui, since, ids.len(), 330.0, 92.0, |ui, n| {
            let i = ids[n];
            let tw = &tweaks::TWEAKS[i];
            let on = self.tweaks.get(i).copied().unwrap_or(false);
            let r = ui.max_rect();
            ui.painter().rect_filled(r, 16.0, card());
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(16.0, 13.0), r.max - vec2(78.0, 8.0))));
            u.spacing_mut().item_spacing.y = 2.0;
            text(&mut u, tw.name, bold(14.5), ink());
            text(&mut u, tw.desc, body(12.8), dim());
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(r.right_center() - vec2(41.0, 0.0), vec2(50.0, 28.0))));
            if toggle(&mut u, egui::Id::new(("tw", i)), on, tw.name) {
                let adm = tw.regs.iter().any(|r| r.lm || r.path.contains("Policies"));
                if adm && !self.need_admin() {
                    return;
                }
                let res = if on { reg::revert(tw.regs) } else { reg::apply(tw.regs) };
                let ok = res.is_ok();
                self.tweaks[i] = reg::applied(tw.regs);
                let msg = match res {
                    Err(e) => e,
                    _ if tw.restart => format!("{}. Se notará al reiniciar.", if on { "Ajuste deshecho" } else { "Ajuste aplicado" }),
                    _ => (if on { "Ajuste deshecho" } else { "Ajuste aplicado" }).into(),
                };
                self.toast(ui.ctx(), ok, msg);
            }
        });
    }

    // ───────── Antivirus
    fn virus(&mut self, ui: &mut Ui) {
        self.head(ui, "Antivirus", "Busca programas dañinos y los aísla sin borrarlos, por si necesitas recuperarlos.");
        let run = self.scan.running.load(Relaxed);
        let files = self.scan.files.load(Relaxed);
        let found = self.scan.found.lock().unwrap().clone();
        let pend = self.pending_threats();
        let now = ui.input(|i| i.time) as f32;
        egui::Frame::new().fill(nav()).corner_radius(22).inner_margin(24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(210.0, 210.0), Sense::hover());
                let act = ui.ctx().animate_bool_with_time("rad".into(), run, 0.5);
                let col = if pend > 0 { Color32::from_rgb(255, 107, 151) } else { Color32::from_rgb(98, 214, 160) };
                radar(ui.painter(), r.center(), 98.0, if calm() { 0.4 } else { now }, act, col, pend);
                if !run {
                    ui.painter().circle_filled(r.center(), 36.0, nav());
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, if pend > 0 { ph::SHIELD_WARNING } else { ph::SHIELD_CHECK }, icon(52.0), col);
                }
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    let w = Color32::from_rgb(240, 248, 243);
                    let d = Color32::from_rgb(170, 205, 190);
                    ui.add_space(12.0);
                    let last = *self.scan.last.lock().unwrap();
                    let (h, s) = if run {
                        let c = self.scan.current.lock().unwrap().clone();
                        let n: String = c.chars().rev().take(70).collect::<String>().chars().rev().collect();
                        let secs = self.scan.started.lock().unwrap().map(|x| x.elapsed().as_secs()).unwrap_or(0);
                        (format!("{files} archivos revisados"), format!("{secs} s · {n}"))
                    } else if pend > 0 {
                        (format!("{pend} archivos por revisar"), "Decide abajo qué hacer con cada uno.".into())
                    } else if let Some((t, n, full)) = last {
                        (if full { "Sin amenazas" } else { "Análisis detenido" }.to_string(), format!("{n} archivos en {t:.0} segundos"))
                    } else {
                        ("Listo para analizar".into(), "El análisis rápido revisa procesos, inicio, descargas, escritorio y temporales.".into())
                    };
                    text(ui, h, bold(27.0), w);
                    ui.scope(|ui| {
                        ui.set_height(42.0);
                        text(ui, s, body(14.0), d);
                    });
                    ui.add_space(4.0);
                    if run {
                        if button(ui, ph::STOP, "Detener", Btn::Soft).clicked() {
                            self.scan.stop.store(true, Relaxed);
                        }
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            if button(ui, ph::LIGHTNING, "Análisis rápido", Btn::Main).clicked() {
                                self.scan.start(av::Scope::Quick);
                            }
                            if button(ui, ph::HARD_DRIVE, "Todo el equipo", Btn::Soft).clicked() {
                                self.scan.start(av::Scope::Full);
                            }
                            if button(ui, ph::FOLDER_OPEN, "Elegir carpeta", Btn::Soft).clicked() {
                                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                    self.scan.start(av::Scope::Folder(p));
                                }
                            }
                            let usb: Vec<String> = self.mon.snap.lock().unwrap().disks.iter().filter(|d| d.removable).map(|d| d.name.clone()).collect();
                            for u in usb {
                                if button(ui, ph::USB, &format!("USB {u}"), Btn::Soft).clicked() {
                                    self.scan.start(av::Scope::Folder(format!("{u}\\").into()));
                                }
                            }
                        });
                    }
                });
            });
        });

        if !found.is_empty() {
            text(ui, "Resultados", bold(17.0), ink());
            card_(ui, |ui| {
                if pend > 1 && button(ui, ph::LOCK_KEY, "Aislar todo el malware confirmado", Btn::Danger).clicked() {
                    for (i, f) in found.iter().enumerate() {
                        if f.level == av::Level::Malware && f.fate == av::Fate::Pending {
                            self.isolate(ui.ctx(), i);
                        }
                    }
                }
                for (i, f) in found.iter().enumerate() {
                    row_line(ui, |ui| {
                        let (ic, c) = if f.level == av::Level::Malware { (ph::BUG, magenta()) } else { (ph::WARNING, amber()) };
                        ui.label(egui::RichText::new(ic).font(icon(22.0)).color(c));
                        let k = if f.level == av::Level::Malware { "Malware" } else { "Sospechoso" };
                        let why = match &f.fate {
                            av::Fate::Failed(e) => e.clone(),
                            _ => format!("{k}: {}  ·  {}", f.reasons.join(". "), f.path.display()),
                        };
                        two(ui, &f.path.file_name().unwrap_or_default().to_string_lossy(), &why, 250.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| match f.fate {
                            av::Fate::Quarantined => {
                                ui.label(egui::RichText::new("Aislado").font(bold(14.0)).color(green()));
                            }
                            av::Fate::Ignored => {
                                ui.label(egui::RichText::new("Ignorado").font(body(14.0)).color(dim()));
                            }
                            _ => {
                                if button(ui, "", "Aislar", Btn::Danger).clicked() {
                                    self.isolate(ui.ctx(), i);
                                }
                                if button(ui, "", "Ignorar", Btn::Soft).clicked() {
                                    self.scan.found.lock().unwrap()[i].fate = av::Fate::Ignored;
                                    av::drop_alert(&f.path);
                                }
                                if icon_button(ui, ph::FOLDER_OPEN, "Abrir carpeta", dim()).clicked() {
                                    reveal(&f.path);
                                }
                            }
                        });
                    });
                }
            });
        }

        card_(ui, |ui| {
            row_line(ui, |ui| {
                two(ui, "Escudo en tiempo real", "Revisa lo que llega a Descargas, Escritorio, Temporales e Inicio, aunque cierres la ventana", 70.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let on = self.set.shield && self.set.tray;
                    if toggle(ui, egui::Id::new("shield"), on, "Escudo en tiempo real") {
                        self.set.shield = !on;
                        self.set.tray |= !on;
                        self.save(ui.ctx());
                        if !on {
                            crate::agent::ensure();
                        }
                    }
                });
            });
            row_line(ui, |ui| {
                two(ui, "Residente junto al reloj", "Colibrí sigue activo al cerrar la ventana y avisa si detecta algo o conectas un USB", 70.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle(ui, egui::Id::new("tray"), self.set.tray, "Residente junto al reloj") {
                        self.set.tray ^= true;
                        self.save(ui.ctx());
                        if self.set.tray { crate::agent::ensure() } else { crate::agent::quit() }
                    }
                });
            });
            row_line(ui, |ui| {
                let d = if self.installed { "Se activa al encender la PC, sin pedir permisos cada vez" } else { "Disponible al instalar Colibrí con su instalador" };
                two(ui, "Iniciar con Windows", d, 70.0);
                if self.installed {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle(ui, egui::Id::new("boot"), self.boot, "Iniciar con Windows") && self.need_admin() {
                            let r = crate::install::set_autostart(!self.boot);
                            self.boot = crate::install::autostart();
                            if let Err(e) = r {
                                self.toast(ui.ctx(), false, e);
                            }
                        }
                    });
                }
            });
            row_line(ui, |ui| {
                let am = self.scan.amsi_ok.load(Relaxed);
                two(ui, if am { "Motor de Windows conectado" } else { "Motor de Windows no disponible" }, "Cada archivo dudoso se consulta con el antivirus instalado (Defender u otro) además de la heurística propia", 170.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, "", "Actualizar firmas", Btn::Soft).clicked() {
                        self.run_task(catalog::by_name("Actualizar firmas de Defender"));
                    }
                });
            });
            row_line(ui, |ui| {
                let n = self.scan.sigs.read().unwrap().len();
                two(ui, &format!("Firmas propias: {n}"), "Importa listas de huellas SHA-256 en .txt o .csv, por ejemplo las de MalwareBazaar", 170.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, "", "Importar lista", Btn::Soft).clicked() && self.need_enterprise("Importar firmas") {
                        if let Some(x) = crate::ext::get() {
                            x.import_signatures(self, ui.ctx());
                        }
                    }
                });
            });
        });
        if !self.held.is_empty() {
            text(ui, "Cuarentena", bold(17.0), ink());
            let l = self.held.clone();
            card_(ui, |ui| {
                for h in l {
                    row_line(ui, |ui| {
                        two(ui, &h.path.file_name().unwrap_or_default().to_string_lossy(), &format!("{} · {} · {} · {}", h.date, sys::human(h.size), h.reason, h.path.display()), 240.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (h1, h2) = (h.clone(), h.clone());
                            if button(ui, "", "Eliminar", Btn::Danger).clicked() {
                                self.confirm("¿Eliminar para siempre?", "El archivo aislado no se podrá recuperar.", "Eliminar", true, Box::new(move |me| {
                                    av::purge(&h1);
                                    me.held = av::held();
                                }));
                            }
                            if button(ui, "", "Restaurar", Btn::Soft).clicked() {
                                let c = ui.ctx().clone();
                                self.confirm("¿Restaurar este archivo?", "Hazlo solo si estás seguro de que no es dañino.", "Restaurar", true, Box::new(move |me| {
                                    match av::restore(&h2) {
                                        Ok(p) => me.toast(&c, true, format!("Restaurado en {}", p.display())),
                                        Err(e) => me.toast(&c, false, e),
                                    }
                                    me.held = av::held();
                                }));
                            }
                        });
                    });
                }
            });
        }
        text(ui, "Colibrí complementa a tu antivirus, no lo reemplaza. Mantén Microsoft Defender activo.", body(13.0), dim());
    }
    fn isolate(&mut self, ctx: &egui::Context, i: usize) {
        let f = self.scan.found.lock().unwrap()[i].clone();
        let r = av::quarantine(&f.path, &f.reasons.join(". "));
        let ok = r.is_ok();
        self.scan.found.lock().unwrap()[i].fate = match &r {
            Ok(_) => {
                av::drop_alert(&f.path);
                av::Fate::Quarantined
            }
            Err(e) => av::Fate::Failed(e.clone()),
        };
        self.toast(ctx, ok, r.err().unwrap_or("Archivo aislado".into()));
        self.held = av::held();
    }

    // ───────── Reparar
    fn fix(&mut self, ui: &mut Ui) {
        self.head(ui, "Reparar", "¿Qué problema tienes? Elige el que más se parezca.");
        const IC: &[&str] = &[
            ph::WIFI_HIGH, ph::SPEAKER_HIGH, ph::PRINTER, ph::WINDOWS_LOGO, ph::IMAGE, ph::APP_WINDOW, ph::LIST, ph::BLUETOOTH, ph::CLOCK, ph::MAGNIFYING_GLASS, ph::STOREFRONT, ph::PACKAGE, ph::USB, ph::HARD_DRIVE, ph::TEXT_AA,
            ph::ARROW_COUNTER_CLOCKWISE,
        ];
        let since = self.since;
        grid(ui, since, catalog::EASY.len(), 330.0, 100.0, |ui, i| {
            let (say, name) = catalog::EASY[i];
            let t = catalog::by_name(name);
            let (r, resp, h) = tile(ui, say);
            let c = r.left_center() + vec2(42.0, 0.0);
            ui.painter().circle_filled(c, 25.0 + 2.0 * h, mix(soft(), green(), h));
            ui.painter().text(c, Align2::CENTER_CENTER, IC[i], icon(25.0), mix(green(), on_green(), h));
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(82.0, 17.0), r.max - vec2(14.0, 8.0))));
            u.spacing_mut().item_spacing.y = 2.0;
            text(&mut u, say, bold(15.5), ink());
            text(&mut u, t.desc, body(12.8), dim());
            if resp.clicked() {
                self.run_task(t);
            }
        });
        ui.add_space(8.0);
        card_(ui, |ui| {
            ui.horizontal(|ui| {
                two(ui, "Antes de un cambio grande", "Crea un punto de restauración para poder volver a este momento", 260.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, ph::CLOCK_COUNTER_CLOCKWISE, "Crear punto ahora", Btn::Main).clicked() {
                        self.run_task(catalog::by_name("Crear punto de restauración"));
                    }
                });
            });
        });
    }

    // ───────── Programas
    fn progs(&mut self, ui: &mut Ui) {
        self.head(ui, "Programas y Office", "Desinstala lo que no usas e instala Office desde Microsoft.");
        ui.horizontal(|ui| {
            let mut t = self.tab;
            if chips(ui, &mut t, &["Instalados", "Apps de fábrica", "Office"]) {
                self.tab = t;
            }
        });
        if self.tab == 2 {
            return self.office_view(ui);
        }
        ui.horizontal(|ui| {
            if self.tab == 0 {
                field(ui, &mut self.q, "Buscar programa", 300.0);
                if button(ui, ph::DOWNLOAD_SIMPLE, "Buscar versiones nuevas", Btn::Soft).clicked() {
                    self.run_task(catalog::by_name("Buscar programas desactualizados"));
                }
                if button(ui, ph::ARROW_CLOCKWISE, "Actualizar todos", Btn::Soft).clicked() {
                    let n = "Actualizar todos los programas";
                    match catalog::all().find(|t| t.name == n) {
                        Some(t) => self.run_task(t),
                        _ => {
                            self.need_enterprise(&format!("«{n}»"));
                        }
                    }
                }
            } else {
                text(ui, "Vienen con Windows y se pueden quitar sin riesgo. Vuelven a instalarse desde la Tienda.", body(14.5), dim());
            }
        });
        if self.tab == 1 {
            let Some(l) = self.bloat.get() else {
                bar(ui, -1.0, 6.0, green());
                return;
            };
            if l.is_empty() {
                text(ui, "No queda ninguna app de fábrica prescindible.", body(15.0), ink());
            }
            let since = self.since;
            let busy = self.bloat.busy() || self.eng.pending() > 0;
            grid(ui, since, l.len(), 260.0, 70.0, |ui, i| {
                let (id, n) = l[i];
                let r = ui.max_rect();
                ui.painter().rect_filled(r, 16.0, card());
                ui.painter().text(r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, n, bold(14.5), ink());
                let mut u = ui.new_child(UiBuilder::new().max_rect(r.shrink(14.0)).layout(Layout::right_to_left(Align::Center)));
                if button_en(&mut u, "", "Quitar", Btn::Soft, !busy).clicked() {
                    self.confirm(&format!("¿Quitar {n}?"), "Se desinstala de tu cuenta. Puedes recuperarla desde Microsoft Store.", "Quitar", false, Box::new(move |me| {
                        me.submit(&format!("Quitar {n}"), false, vec![Step::Ps(format!("Get-AppxPackage -Name '{id}' | Remove-AppxPackage -EA Stop;'App quitada.'"))], After::Programs);
                    }));
                }
            });
            return;
        }
        let Some(l) = self.programs.get() else {
            bar(ui, -1.0, 6.0, green());
            return;
        };
        let q = self.q.to_lowercase();
        let l: Vec<_> = l.into_iter().filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.publisher.to_lowercase().contains(&q)).collect();
        text(ui, format!("{} programas", l.len()), body(13.5), dim());
        card_(ui, |ui| {
            if l.is_empty() {
                text(ui, "Ningún programa coincide con la búsqueda.", body(14.5), dim());
            }
            for p in &l {
                row_line(ui, |ui| {
                    let sz = if p.size > 0 { format!(" · {}", sys::human(p.size)) } else { String::new() };
                    two(ui, &p.name, &format!("{} · {}{sz}", if p.publisher.is_empty() { "Editor desconocido" } else { &p.publisher }, p.version), 140.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "", "Desinstalar", Btn::Soft).clicked() {
                            let p = p.clone();
                            self.confirm(&format!("¿Desinstalar {}?", p.name), "Se abrirá el desinstalador del propio programa.", "Desinstalar", true, Box::new(move |me| {
                                me.submit(&format!("Desinstalar {}", p.name), false, vec![Step::Cmd(p.uninstall.clone())], After::Programs);
                            }));
                        }
                    });
                });
            }
        });
    }

    // ───────── Office
    fn office_view(&mut self, ui: &mut Ui) {
        use crate::office as of;
        let busy = self.eng.pending() > 0;
        let Some(st) = self.office.get() else {
            bar(ui, -1.0, 6.0, green());
            return;
        };
        let has = !st.products.is_empty();
        self.pro_note(ui, "Instalar, activar y reparar Office es de Enterprise");
        let pro = crate::ext::get();
        if let Some(x) = pro {
            x.office_install(self, ui, &st);
        }

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Licencias de esta PC").font(bold(17.0)).color(ink()));
            if icon_button(ui, ph::ARROW_CLOCKWISE, "Volver a comprobar", ink()).clicked() {
                self.office.load(of::status);
            }
        });
        card_(ui, |ui| {
            if st.lics.is_empty() {
                text(ui, "Windows no informó ninguna licencia.", body(14.5), dim());
            }
            for l in &st.lics {
                row_line(ui, |ui| {
                    let (ic, c) = if l.status == 1 { (ph::CHECK_CIRCLE, green()) } else { (ph::WARNING, amber()) };
                    ui.label(egui::RichText::new(ic).font(icon(21.0)).color(c));
                    two(ui, &l.title(), &l.state(), 130.0);
                    if let Some(x) = pro.filter(|_| l.office) {
                        x.office_key(self, ui, l);
                    }
                });
            }
            ui.add_space(6.0);
            text(ui, "Suscripciones y Office Hogar se activan al iniciar sesión en Word o Excel, no aquí.", body(13.5), dim());
            if let Some(x) = pro {
                x.office_keys(self, ui, &st);
            }
        });

        text(ui, "Reparar o quitar", bold(17.0), ink());
        card_(ui, |ui| {
            if has {
                text(ui, format!("Instalado: {}", st.products), bold(14.5), ink());
                text(ui, format!("Versión {} · {} · {}", st.version, st.platform, st.culture), body(13.0), dim());
                ui.horizontal_wrapped(|ui| {
                    if let Some(x) = pro {
                        x.office_repair(self, ui, &st);
                    }
                    if button_en(ui, "", "Desinstalar Office", Btn::Danger, !busy).clicked() && self.need_admin() {
                        self.confirm("¿Desinstalar Office por completo?", &format!("Se quitará todo: {}. Tus documentos no se borran. Ten a mano tu clave o tu cuenta para volver a instalarlo.", st.products), "Desinstalar", true, Box::new(|me| {
                            me.submit("Desinstalar Office", false, of::uninstall(), After::Office);
                            me.open_drawer();
                        }));
                    }
                });
            } else {
                text(ui, "No hay un Office moderno instalado en esta PC.", body(14.5), dim());
            }
        });

        text(ui, "¿No tienes licencia?", bold(17.0), ink());
        card_(ui, |ui| {
            text(ui, "LibreOffice es gratis, también para empresas, y abre y guarda archivos de Word, Excel y PowerPoint.", body(14.5), ink());
            if button_en(ui, ph::DOWNLOAD_SIMPLE, "Instalar LibreOffice", Btn::Main, !busy).clicked() {
                self.confirm("¿Instalar LibreOffice?", "Se descarga con winget desde The Document Foundation. Al continuar aceptas su licencia libre.", "Instalar", false, Box::new(|me| {
                    me.submit("Instalar LibreOffice", false, of::libre(), After::Programs);
                    me.open_drawer();
                }));
            }
        });
        #[cfg(feature = "capturas")]
        if dark() {
            ui.scroll_to_cursor(Some(Align::Max));
        }
    }

    // ───────── Windows Update
    fn update_view(&mut self, ui: &mut Ui) {
        self.head(ui, "Windows Update", "Bloqueo real en cinco capas. Se mantiene aunque Windows intente reactivarse.");
        let st = self.wu.get().unwrap_or_default();
        let on = st.blocked();
        let busy = self.wu.busy() || self.eng.pending() > 0;
        self.pro_note(ui, "El bloqueo es una función de Enterprise");
        let now = ui.input(|i| i.time) as f32;
        egui::Frame::new().fill(card()).corner_radius(22).inner_margin(24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(250.0, 250.0), Sense::hover());
                let k = ui.ctx().animate_bool_with_time("wul".into(), on, 0.7);
                ui.painter().circle_filled(r.center(), 118.0, nav());
                shield(&ui.painter_at(r), r.center(), 70.0, k, if calm() { 0.0 } else { now });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    let (h, d) = if on {
                        ("Bloqueado", "Windows no buscará, descargará ni instalará actualizaciones.")
                    } else if st.partial() {
                        ("Bloqueo incompleto", "Algunas capas están activas y otras no. Vuelve a aplicarlo o quítalo.")
                    } else {
                        ("Sin bloqueo", "Windows se actualiza y puede reiniciarse por su cuenta.")
                    };
                    text(ui, h, bold(27.0), if on { green() } else { ink() });
                    text(ui, d, body(14.5), dim());
                    ui.add_space(4.0);
                    for l in &st.layers {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let (ic, c) = if l.on { (ph::CHECK_CIRCLE, green()) } else { (ph::CIRCLE, line()) };
                            ui.label(egui::RichText::new(ic).font(icon(19.0)).color(c));
                            ui.label(egui::RichText::new(l.name).font(bold(14.0)).color(ink()));
                            ui.add(egui::Label::new(egui::RichText::new(&l.detail).font(body(12.8)).color(dim())).truncate()).on_hover_text(&l.detail);
                        });
                    }
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if !on && button_en(ui, ph::LOCK_KEY, "Bloquear actualizaciones", Btn::Main, !busy).clicked() && self.need_enterprise("El bloqueo de Windows Update") && self.need_admin() {
                            self.confirm(
                                "¿Bloquear Windows Update?",
                                "Tu PC dejará de recibir parches de seguridad hasta que lo desbloquees. Mientras tanto, la Microsoft Store y la reparación con DISM pueden fallar.\n\nDefender se puede seguir actualizando desde Antivirus. Conviene desbloquear una vez al mes para instalar los parches.",
                                "Bloquear",
                                false,
                                Box::new(|me| {
                                    if let Some(x) = crate::ext::get() {
                                        me.submit("Bloqueo de Windows Update", false, x.block_updates(), After::Wu);
                                        me.open_drawer();
                                    }
                                }),
                            );
                        }
                        if (on || st.partial()) && button_en(ui, ph::LOCK_KEY_OPEN, "Desbloquear", if on { Btn::Main } else { Btn::Soft }, !busy).clicked() && self.need_admin() {
                            self.submit("Restaurar Windows Update", false, wu::unblock_steps(), After::Wu);
                            self.open_drawer();
                        }
                        if button_en(ui, ph::ARROW_CLOCKWISE, "Comprobar", Btn::Soft, !busy).clicked() {
                            self.wu.load(wu::status);
                        }
                    });
                });
            });
        });
        text(ui, "¿Prefieres controlarlas sin bloquear?", bold(17.0), ink());
        self.tweak_grid(ui, tweaks::UP);
    }

    // ───────── Modo técnico
    fn tech(&mut self, ui: &mut Ui) {
        let (n, free) = (catalog::all().count(), catalog::TASKS.len());
        let s = if n == free || self.lic.enterprise() { format!("{n} herramientas. Pasa el cursor sobre una para ver el comando exacto.") } else { format!("{free} herramientas incluidas en Community y {} más con Enterprise.", n - free) };
        self.head(ui, "Modo técnico", &s);
        let mut t = self.tab;
        if chips(ui, &mut t, &["Herramientas", "Procesos", "Consola", "Historial"]) {
            self.tab = t;
            if t == 3 {
                let h = std::fs::read_to_string(crate::engine::history_path()).unwrap_or_default();
                let i = h.char_indices().rev().nth(40_000).map(|c| c.0).unwrap_or(0);
                self.history = h[i..].to_string();
            }
        }
        ui.add_space(4.0);
        match self.tab {
            1 => self.procs(ui),
            2 => self.console(ui),
            3 => self.hist(ui),
            _ => self.tools(ui),
        }
    }
    fn tools(&mut self, ui: &mut Ui) {
        field(ui, &mut self.q, "Buscar por nombre o comando: sfc, dns, puerto…", 420.0);
        let q = self.q.to_lowercase();
        if q.is_empty() {
            let mut c = self.cat;
            if chips(ui, &mut c, catalog::CATS) {
                self.cat = c;
                self.since = ui.input(|i| i.time);
            }
        }
        let l: Vec<_> = catalog::all()
            .filter(|t| if q.is_empty() { t.cat == catalog::CATS[self.cat] } else { t.name.to_lowercase().contains(&q) || t.desc.to_lowercase().contains(&q) || t.source().to_lowercase().contains(&q) })
            .collect();
        ui.add_space(4.0);
        if l.is_empty() {
            text(ui, "Nada coincide. Puedes escribir el comando en la pestaña Consola.", body(14.5), dim());
        }
        let since = self.since;
        grid(ui, since, l.len(), 300.0, 106.0, |ui, i| {
            let t = l[i];
            let (r, resp, h) = tile(ui, t.name);
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(16.0, 12.0), r.max - vec2(44.0, 30.0))));
            u.spacing_mut().item_spacing.y = 2.0;
            u.set_clip_rect(r.shrink2(vec2(0.0, 26.0)).union(Rect::from_min_size(r.min, vec2(r.width(), 40.0))).intersect(ui.clip_rect()));
            text(&mut u, t.name, bold(14.5), ink());
            text(&mut u, t.desc, body(12.6), dim());
            let (tag, c) = match t.risk {
                Risk::Read => ("Solo consulta", dim()),
                Risk::Safe => ("Segura", green()),
                Risk::Care => ("Pide confirmación", amber()),
                Risk::High => ("Riesgo alto", magenta()),
            };
            let lock = !t.free() && !self.lic.enterprise();
            let (tag, c) = if lock { ("Enterprise", amber()) } else { (tag, c) };
            let extra = format!("{tag}{}{}", if t.admin && !self.admin { "  ·  Administrador" } else { "" }, if t.reboot { "  ·  Reinicio" } else { "" });
            ui.painter().text(r.left_bottom() + vec2(16.0, -11.0), Align2::LEFT_BOTTOM, extra, bold(12.0), c);
            ui.painter().text(r.right_center() - vec2(24.0 - 4.0 * h, 0.0), Align2::CENTER_CENTER, if lock { ph::CROWN } else { ph::PLAY }, icon(17.0 + 3.0 * h), if lock { amber() } else { mix(line(), green(), 0.35 + h) });
            let clicked = resp.clicked();
            resp.on_hover_ui(|ui| {
                ui.set_max_width(520.0);
                let s: String = t.source().chars().take(700).collect();
                text(ui, s, mono(12.0), ink());
            });
            if clicked {
                self.run_task(t);
            }
        });
    }
    fn procs(&mut self, ui: &mut Ui) {
        let mut l = self.mon.snap.lock().unwrap().procs.clone();
        let mut s = self.sort_mem as usize;
        if chips(ui, &mut s, &["Más procesador", "Más memoria"]) {
            self.sort_mem = s == 1;
        }
        field(ui, &mut self.q, "Filtrar procesos", 420.0);
        let q = self.q.to_lowercase();
        l.retain(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.path.to_lowercase().contains(&q));
        if self.sort_mem {
            l.sort_by(|a, b| b.mem.cmp(&a.mem));
        } else {
            l.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem.cmp(&a.mem)));
        }
        if l.is_empty() {
            text(ui, "Leyendo procesos…", body(14.5), dim());
            return;
        }
        card_(ui, |ui| {
            for p in l.iter().take(60) {
                row_line(ui, |ui| {
                    two(ui, &format!("{}  ({})", p.name, p.pid), if p.path.is_empty() { "Ruta no disponible sin permisos" } else { &p.path }, 330.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, ph::X, "Finalizar proceso", magenta()).clicked() {
                            let (pid, n) = (p.pid, p.name.clone());
                            self.confirm(&format!("¿Finalizar {n}?"), "Se perderá lo que no hayas guardado en ese programa. Cerrar un proceso de Windows puede reiniciar el equipo.", "Finalizar", true, Box::new(move |me| {
                                me.submit(&format!("Finalizar {n}"), false, vec![Step::Cmd(format!("taskkill /F /PID {pid}"))], After::Nothing);
                            }));
                        }
                        if !p.path.is_empty() && icon_button(ui, ph::FOLDER_OPEN, "Abrir carpeta", dim()).clicked() {
                            reveal(std::path::Path::new(&p.path));
                        }
                        let v = [(sys::human(p.mem), 90.0), (format!("{:.1} %", p.cpu), 70.0)];
                        for (t, w) in v {
                            let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
                            ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, t, bold(14.0), ink());
                        }
                    });
                });
            }
        });
    }
    fn console(&mut self, ui: &mut Ui) {
        self.pro_note(ui, "La consola es una función de Enterprise");
        if let Some(x) = crate::ext::get() {
            x.console(self, ui);
        }
    }
    fn hist(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if button(ui, ph::COPY, "Copiar", Btn::Soft).clicked() {
                ui.ctx().copy_text(self.history.clone());
            }
            if button(ui, ph::FOLDER_OPEN, "Abrir carpeta", Btn::Soft).clicked() {
                reveal(&crate::engine::history_path());
            }
        });
        egui::Frame::new().fill(term()).corner_radius(16).inner_margin(16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let light = Color32::from_rgb(220, 236, 227);
            let l: Vec<&str> = self.history.lines().collect();
            if l.is_empty() {
                text(ui, "Aún no has ejecutado nada.", mono(13.0), light);
            }
            egui::ScrollArea::both().max_height(420.0).auto_shrink(false).stick_to_bottom(true).show_rows(ui, 17.0, l.len(), |ui, r| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for s in &l[r] {
                    ui.add(egui::Label::new(egui::RichText::new(*s).font(mono(12.5)).color(if s.starts_with("===") { Color32::from_rgb(246, 186, 62) } else { light })).extend().selectable(true));
                }
            });
        });
    }
}

/// Tabla de dato y valor; el tercer campo marca lo que es referencia y no lectura
fn facts(ui: &mut Ui, v: &[(&str, String, bool)]) {
    card_(ui, |ui| {
        let kw = (ui.available_width() * 0.34).min(300.0);
        for (i, (k, t, rf)) in v.iter().enumerate() {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(kw, 20.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(kw);
                    text(ui, *k, body(14.0), dim());
                });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    text(ui, t, bold(14.0), ink());
                    if *rf {
                        text(ui, "Referencia", body(12.0), amber());
                    }
                });
            });
            if i + 1 < v.len() {
                let r = ui.min_rect();
                ui.painter().hline(r.x_range(), r.bottom() + 5.0, Stroke::new(1.0, a(line(), 0.7)));
            }
        }
    });
}
pub fn card_(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    panel(ui, |ui| {
        ui.set_width(ui.available_width());
        f(ui)
    });
}
fn card_h(ui: &mut Ui, h: f32, f: impl FnOnce(&mut Ui)) {
    card_(ui, |ui| {
        ui.set_height(h - 36.0);
        f(ui)
    });
}
fn reveal(p: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new(sys::windir().join("explorer.exe")).raw_arg(format!("/select,\"{}\"", p.display())).spawn();
}
fn dur(s: u64) -> String {
    let (d, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    if d > 0 { format!("{d} d {h} h") } else if h > 0 { format!("{h} h {m} min") } else { format!("{m} min") }
}
