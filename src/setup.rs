//! Ventana del instalador. Solo se compila con la característica `instalador`.
use crate::install::{self, Place};
use crate::sys;
use crate::ui::{brand, draw::*, jsoft_logo, theme::*};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, UiBuilder};
use egui_phosphor::fill as ph;
use std::sync::{Arc, Mutex, OnceLock};

static PAYLOAD: OnceLock<&[u8]> = OnceLock::new();

#[derive(Clone, PartialEq)]
enum Phase {
    Ask,
    Work(f32, String),
    Done(Option<String>),
    Fail(String),
}
fn work(desktop: bool, boot: bool, mut step: impl FnMut(f32, &str)) -> Result<Option<String>, String> {
    let exe = miniz_oxide::inflate::decompress_to_vec_zlib(PAYLOAD.get().copied().unwrap_or_default()).map_err(|_| "El instalador está dañado. Descárgalo otra vez.".to_string())?;
    install::install(&Place::real(), &exe, desktop, &mut step)?;
    step(0.88, if boot { "Activando la protección al inicio" } else { "Terminando" });
    let r = install::set_autostart(boot);
    if boot && r.is_ok() {
        // Mediante la tarea, para que corra con la cuenta de quien usa la PC
        let _ = crate::engine::ps_output("Start-ScheduledTask ColibriInicio");
    }
    step(1.0, "Listo");
    Ok(r.err())
}

/// `payload` es Colibri.exe comprimido con zlib
pub fn main(payload: &'static [u8]) {
    let _ = PAYLOAD.set(payload);
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a.eq_ignore_ascii_case("/S") || a == "--silencio") {
        std::process::exit(if matches!(work(false, true, |_, _| {}), Ok(None)) { 0 } else { 1 });
    }
    let make = |r| {
        let o = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title(format!("Instalar {} (Beta)", sys::NAME))
                .with_inner_size([760.0, 480.0])
                .with_resizable(false)
                .with_maximize_button(false)
                .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/colibri.png")).unwrap_or_default()),
            renderer: r,
            multisampling: 4,
            centered: true,
            ..Default::default()
        };
        eframe::run_native("ColibriInstalador", o, Box::new(|cc| {
            fonts(&cc.egui_ctx);
            apply(&cc.egui_ctx, false);
            Ok(Box::new(Setup { ph: Arc::new(Mutex::new(Phase::Ask)), desktop: true, boot: true, old: install::installed_version(&Place::real()), logo: jsoft_logo(&cc.egui_ctx), bits: vec![], party: false }))
        }))
    };
    if std::env::args().any(|a| a == "--wgpu") {
        let _ = make(eframe::Renderer::Wgpu);
    } else if !matches!(std::panic::catch_unwind(|| make(eframe::Renderer::Glow)), Ok(Ok(()))) {
        if let Ok(e) = std::env::current_exe() {
            let _ = std::process::Command::new(e).arg("--wgpu").spawn();
        }
    }
}

struct Setup {
    ph: Arc<Mutex<Phase>>,
    desktop: bool,
    boot: bool,
    old: Option<String>,
    logo: egui::TextureHandle,
    bits: Vec<Bit>,
    party: bool,
}
impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        let t = now as f32;
        let phase = self.ph.lock().unwrap().clone();
        #[cfg(feature = "capturas")]
        let phase = {
            let n = (now / 3.0) as usize;
            let img = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
            if let Some(im) = img {
                let f = std::fs::File::create(format!("capturas/inst_{n}.png")).unwrap();
                let mut e = png::Encoder::new(f, im.size[0] as u32, im.size[1] as u32);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(&im.pixels.iter().flat_map(|p| p.to_array()).collect::<Vec<u8>>()).unwrap();
            }
            if now % 3.0 > 2.0 && now % 3.0 < 2.03 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            match n {
                0 => phase,
                1 => Phase::Work(0.55, "Creando accesos directos".into()),
                2 => Phase::Done(None),
                _ => std::process::exit(0),
            }
        };
        let working = matches!(phase, Phase::Work(..));
        // No se puede cerrar a mitad de la copia
        if working && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(bg())).show(ctx, |ui| {
            let r = ui.max_rect();
            let side = Rect::from_min_size(r.min, vec2(290.0, r.height()));
            let p = ui.painter_at(side);
            p.rect_filled(side, 0.0, nav());
            for i in 0..5 {
                let f = i as f32;
                let d = egui::Vec2::angled(-1.57 + (f - 2.0) * 0.22 + (t * 0.5 + f).sin() * 0.05);
                let c = pos2(side.left() + 40.0 + f * 52.0, side.bottom() + 20.0);
                let v: Vec<_> = (0..=14)
                    .map(|j| {
                        let q = j as f32 / 14.0;
                        (c + d * (190.0 + 40.0 * (f * 2.0).sin()) * q, 26.0 * (q * 3.14).sin().max(0.0).powf(0.8), a(Color32::from_rgb(24, 92, 72), 0.6))
                    })
                    .collect();
                ribbon(&p, &v);
            }
            let c = pos2(side.center().x - 14.0, 180.0) + vec2((t * 1.1).sin() * 8.0, (t * 1.9).sin() * 7.0);
            bird(&p, c, 1.35, t * if working { 30.0 } else { 17.0 }, (t * 1.1).cos() * 0.04);
            let white = Color32::WHITE;
            p.text(pos2(side.center().x, 284.0), Align2::CENTER_CENTER, "Colibrí", bold(34.0), white);
            p.text(pos2(side.center().x, 313.0), Align2::CENTER_CENTER, "Mantenimiento PC", bold(19.0), Color32::from_rgb(98, 217, 162));
            let b = Rect::from_center_size(pos2(side.center().x, 344.0), vec2(52.0, 22.0));
            p.rect_filled(b, 11.0, pollen());
            p.text(b.center(), Align2::CENTER_CENTER, "BETA", bold(12.5), Color32::from_rgb(38, 26, 2));
            p.text(pos2(side.center().x, 390.0), Align2::CENTER_CENTER, "powered by", body(13.0), a(white, 0.8));
            let l = Rect::from_center_size(pos2(side.center().x, 430.0), vec2(176.0, 56.0));
            brand(&p, &self.logo, l, true);

            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(side.right() + 38.0, 42.0), r.max - vec2(38.0, 30.0))));
            let u = &mut u;
            match phase {
                Phase::Ask => {
                    let up = self.old.is_some();
                    text(u, if up { "Actualizar Colibrí" } else { "Instalar Colibrí" }, bold(28.0), ink());
                    let d = match &self.old {
                        Some(v) => format!("Tienes la versión {v}. Se reemplazará por la {} y conservarás tus ajustes.", env!("CARGO_PKG_VERSION")),
                        _ => "Limpia, acelera, repara y protege tu PC desde un solo lugar.".into(),
                    };
                    text(u, d, body(15.0), dim());
                    u.add_space(16.0);
                    for (v, id, n, d) in [
                        (&mut self.boot, "b", "Proteger desde que enciende la PC", "Queda junto al reloj con el escudo activo"),
                        (&mut self.desktop, "d", "Acceso directo en el escritorio", "También aparecerá en el menú Inicio"),
                    ] {
                        u.horizontal(|ui| {
                            if check(ui, egui::Id::new(id), *v, n) {
                                *v ^= true;
                            }
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                text(ui, n, bold(15.0), ink());
                                text(ui, d, body(13.0), dim());
                            });
                        });
                        u.add_space(4.0);
                    }
                    u.add_space(8.0);
                    text(u, "Es una versión de prueba. Úsala junto a Microsoft Defender y guarda copia de tus archivos importantes.", body(13.0), dim());
                    text(u, crate::legal::SHORT, body(13.0), dim());
                    text(u, format!("Se instalará en {}", Place::real().dir.display()), body(12.5), dim());
                    u.add_space(12.0);
                    let go = u.horizontal(|ui| {
                        let go = button(ui, ph::DOWNLOAD_SIMPLE, if up { "Actualizar" } else { "Instalar" }, Btn::Main).clicked();
                        if button(ui, "", "Leer licencia", Btn::Soft).clicked() {
                            let _ = crate::legal::show();
                        }
                        go
                    });
                    if go.inner {
                        let (s, dk, bt, c) = (self.ph.clone(), self.desktop, self.boot, ctx.clone());
                        *s.lock().unwrap() = Phase::Work(0.03, "Preparando".into());
                        std::thread::spawn(move || {
                            let r = work(dk, bt, |f, m| {
                                *s.lock().unwrap() = Phase::Work(f, m.into());
                                c.request_repaint();
                            });
                            *s.lock().unwrap() = match r {
                                Ok(w) => Phase::Done(w),
                                Err(e) => Phase::Fail(e),
                            };
                            c.request_repaint();
                        });
                    }
                }
                Phase::Work(f, m) => {
                    u.add_space(110.0);
                    text(u, "Instalando…", bold(28.0), ink());
                    text(u, m, body(15.0), dim());
                    u.add_space(12.0);
                    bar(u, f, 10.0, green());
                }
                Phase::Done(warn) => {
                    if !self.party {
                        self.party = true;
                        burst(&mut self.bits, r.center() + vec2(140.0, 0.0), now);
                    }
                    u.add_space(70.0);
                    text(u, "Colibrí está listo", bold(28.0), ink());
                    let m = match &warn {
                        Some(e) => format!("Se instaló, pero no se pudo configurar el inicio con Windows: {e}"),
                        _ if self.boot => "Ya te protege. Búscalo junto al reloj, abajo a la derecha. Si no lo ves, pulsa la flecha ^ y arrástralo a la barra.".into(),
                        _ => "Ábrelo cuando quieras desde el menú Inicio.".into(),
                    };
                    text(u, m, body(15.0), dim());
                    u.add_space(16.0);
                    u.horizontal(|ui| {
                        if button(ui, ph::PLAY, "Abrir Colibrí", Btn::Main).clicked() {
                            let _ = std::process::Command::new(Place::real().exe()).current_dir(sys::system32()).spawn();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if button(ui, "", "Cerrar", Btn::Soft).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                }
                Phase::Fail(e) => {
                    u.add_space(70.0);
                    text(u, "No se pudo instalar", bold(28.0), magenta());
                    text(u, e, body(15.0), ink());
                    u.add_space(14.0);
                    if button(u, ph::ARROW_CLOCKWISE, "Reintentar", Btn::Main).clicked() {
                        *self.ph.lock().unwrap() = Phase::Ask;
                    }
                }
            }
        });
        bits(&ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "fx".into())), &mut self.bits, now);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}
