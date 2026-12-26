//! Ventana principal: navegación, avisos, diálogos y panel de actividad.
pub mod draw;
pub mod license;
mod pages;
pub mod theme;

use crate::settings::Settings;
use crate::{agent, apps, av, catalog, cleaner, engine, monitor, sys, wu};
use catalog::{Risk, Task};
use draw::*;
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, Ui};
use egui_phosphor::fill as ph;
use engine::{Engine, Job, Kind, State, Step};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use theme::*;
pub use pages::{card_, chips, row_line, two};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Home,
    Pc,
    Clean,
    Speed,
    Virus,
    Fix,
    Programs,
    Update,
    Tech,
    /// Se abre desde el pie del menú
    License,
}
const NAV: &[(View, &str, &str)] = &[
    (View::Home, ph::HOUSE, "Inicio"),
    (View::Pc, ph::CPU, "Mi PC"),
    (View::Clean, ph::BROOM, "Limpiar"),
    (View::Speed, ph::LIGHTNING, "Acelerar"),
    (View::Virus, ph::SHIELD_CHECK, "Antivirus"),
    (View::Fix, ph::WRENCH, "Reparar"),
    (View::Programs, ph::PACKAGE, "Programas y Office"),
    (View::Update, ph::LOCK_KEY, "Windows Update"),
    (View::Tech, ph::TERMINAL_WINDOW, "Modo técnico"),
];


/// Dato que se carga en segundo plano
pub struct Slot<T>(Arc<Mutex<(bool, Option<T>)>>);
impl<T: Clone + Send + 'static> Slot<T> {
    fn new() -> Self {
        Slot(Arc::new(Mutex::new((false, None))))
    }
    pub fn load(&self, f: impl FnOnce() -> T + Send + 'static) {
        if std::mem::replace(&mut self.0.lock().unwrap().0, true) {
            return;
        }
        let me = self.0.clone();
        std::thread::spawn(move || {
            let v = f();
            *me.lock().unwrap() = (false, Some(v));
        });
    }
    pub fn get(&self) -> Option<T> {
        self.0.lock().unwrap().1.clone()
    }
    pub fn busy(&self) -> bool {
        self.0.lock().unwrap().0
    }
}

/// Qué refrescar cuando termina un trabajo
#[derive(Clone, Copy, PartialEq)]
pub enum After {
    Nothing,
    Wu,
    Clean,
    Programs,
    Office,
    /// Mantenimiento completo: continúa con el análisis de virus
    Scan,
}
type Action = Box<dyn FnOnce(&mut App)>;
struct Modal {
    title: String,
    body: String,
    code: String,
    yes: String,
    danger: bool,
    input: Option<(&'static str, String)>,
    act: Box<dyn FnOnce(&mut App, String)>,
}

pub struct App {
    pub view: View,
    pub since: f64,
    pub tab: usize,
    pub admin: bool,
    pub set: Settings,
    pub eng: Arc<Engine>,
    pub mon: Arc<monitor::Monitor>,
    pub junk: Arc<cleaner::Analysis>,
    pub sel: Vec<bool>,
    pub big: Arc<cleaner::Big>,
    pub scan: Arc<av::Scanner>,
    scan_was: bool,
    pub held: Vec<av::Held>,
    pub wu: Slot<wu::Status>,
    pub hw: Slot<crate::hw::Info>,
    pub office: Slot<crate::office::Status>,
    pub startup: Vec<apps::Startup>,
    pub programs: Slot<Vec<apps::Program>>,
    pub bloat: Slot<Vec<(&'static str, &'static str)>>,
    pub tweaks: Vec<bool>,
    pub q: String,
    pub cat: usize,
    pub sort_mem: bool,
    pub history: String,
    modal: Option<Modal>,
    drawer: bool,
    toasts: Vec<(f64, bool, String)>,
    pub bits: Vec<Bit>,
    watch: Vec<(Arc<Job>, After)>,
    pub boost: Option<Arc<Job>>,
    last_frame: std::time::Instant,
    last_input: f64,
    clock: f64,
    synced: f64,
    logo: egui::TextureHandle,
    pub lic: license::State,
    pub installed: bool,
    pub boot: bool,
    #[cfg(feature = "capturas")]
    shot: Option<shots::Shots>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> App {
        fonts(&cc.egui_ctx);
        let set = Settings::load();
        apply(&cc.egui_ctx, set.dark);
        set_calm(set.calm);
        let mut app = App {
            view: View::Home,
            since: 0.0,
            tab: 0,
            admin: sys::is_admin(),
            eng: Engine::new(),
            mon: monitor::Monitor::start(),
            junk: Default::default(),
            sel: cleaner::CATS.iter().map(|c| c.default).collect(),
            big: Default::default(),
            scan: av::Scanner::new(),
            scan_was: false,
            held: av::held(),
            wu: Slot::new(),
            hw: Slot::new(),
            office: Slot::new(),
            startup: vec![],
            programs: Slot::new(),
            bloat: Slot::new(),
            tweaks: vec![],
            q: String::new(),
            cat: 0,
            sort_mem: false,
            history: String::new(),
            modal: None,
            drawer: false,
            toasts: vec![],
            bits: vec![],
            watch: vec![],
            boost: None,
            last_frame: std::time::Instant::now(),
            last_input: 0.0,
            clock: 0.0,
            synced: -9.0,
            logo: jsoft_logo(&cc.egui_ctx),
            lic: Default::default(),
            installed: crate::install::is_installed(),
            boot: crate::install::autostart(),
            set,
            #[cfg(feature = "capturas")]
            shot: shots::Shots::from_args(),
        };
        app.junk.start();
        app.wu.load(wu::status);
        let args: Vec<String> = std::env::args().collect();
        if app.set.tray && !args.iter().any(|a| a == "--shot") {
            agent::ensure();
        }
        if args.iter().any(|a| a == "--antivirus") {
            app.view = View::Virus;
        }
        if let Some(i) = args.iter().position(|a| a == "--analizar") {
            app.view = View::Virus;
            // Solo admite una letra de unidad; lo demás es un análisis rápido
            let unit = args.get(i + 1).filter(|d| d.len() == 2 && d.ends_with(':') && d.as_bytes()[0].is_ascii_alphabetic());
            app.scan.start(unit.map(|d| av::Scope::Folder(format!("{d}\\").into())).unwrap_or(av::Scope::Quick));
        }
        app
    }

    pub fn go(&mut self, v: View, now: f64) {
        self.view = v;
        self.since = now;
        self.tab = 0;
        self.q.clear();
        self.load_view();
    }
    pub fn load_view(&mut self) {
        match self.view {
            View::Speed | View::Update => {
                self.tweaks = crate::tweaks::TWEAKS.iter().map(|t| crate::reg::applied(t.regs)).collect();
                self.startup = apps::startup_entries();
                self.wu.load(wu::status);
            }
            View::Programs if self.programs.get().is_none() => {
                self.programs.load(apps::programs);
                self.bloat.load(apps::bloat);
                self.office.load(crate::office::status);
            }
            View::Pc if self.hw.get().is_none() => self.hw.load(crate::hw::read),
            View::Virus => self.held = av::held(),
            _ => {}
        }
    }
    pub fn toast(&mut self, ctx: &egui::Context, ok: bool, s: impl Into<String>) {
        self.toasts.push((ctx.input(|i| i.time), ok, s.into()));
    }
    pub fn submit(&mut self, title: &str, reboot: bool, steps: Vec<Step>, after: After) -> Arc<Job> {
        let j = self.eng.submit(title, reboot, steps);
        self.watch.push((j.clone(), after));
        j
    }
    pub fn confirm(&mut self, title: &str, body: &str, yes: &str, danger: bool, act: Action) {
        self.modal = Some(Modal { title: title.into(), body: body.into(), code: String::new(), yes: yes.into(), danger, input: None, act: Box::new(move |a, _| act(a)) });
    }
    fn about(&mut self, ctx: &egui::Context) {
        let c = ctx.clone();
        self.confirm(sys::NAME, &crate::legal::about(), "Ver licencias", false, Box::new(move |me| {
            if let Err(e) = crate::legal::show() {
                me.toast(&c, false, e);
            }
        }));
    }
    /// Ofrece reabrir con permisos. Devuelve true si ya es administrador.
    pub fn need_admin(&mut self) -> bool {
        if !self.admin {
            self.confirm(
                "Esto necesita permisos de administrador",
                "Colibrí se cerrará y se abrirá de nuevo. Windows te pedirá que lo autorices.",
                "Abrir como administrador",
                false,
                Box::new(|_| {
                    if sys::relaunch_as_admin("--elevado") {
                        std::process::exit(0);
                    }
                }),
            );
        }
        self.admin
    }
    /// Hay una licencia vigente y este programa trae las funciones de Enterprise
    pub fn has_enterprise(&self) -> bool {
        self.lic.enterprise() && crate::ext::get().is_some()
    }
    /// Explica la función y ofrece los planes. Devuelve true si se puede usar.
    pub fn need_enterprise(&mut self, what: &str) -> bool {
        let ok = self.has_enterprise();
        if ok {
        } else if crate::ext::get().is_none() {
            let b = format!("{what} forma parte de Enterprise. Este programa se compiló con el código público, que solo incluye Community.\n\nInstala la versión oficial de Colibrí para usar tu licencia Enterprise.");
            self.confirm("Función de Enterprise", &b, "Ver descargas", false, Box::new(|_| {
                let _ = engine::open(crate::ext::DOWNLOADS);
            }));
        } else {
            let b = format!("{what} forma parte de Enterprise.\n\nCuesta US$ {} al mes o US$ {} al año.", crate::edition::MONTHLY, crate::edition::YEARLY);
            self.confirm("Función de Enterprise", &b, "Ver planes", false, Box::new(|me| me.go_license(me.clock)));
        }
        ok
    }
    pub fn run_task(&mut self, t: &'static Task) {
        if !t.free() && !self.need_enterprise(&format!("«{}»", t.name)) {
            return;
        }
        if t.admin && !self.need_admin() {
            return;
        }
        let ask = matches!(t.risk, Risk::Care | Risk::High);
        if !ask && t.input.is_none() {
            self.start_task(t, "");
            return;
        }
        self.modal = Some(Modal {
            title: t.name.into(),
            body: if t.risk == Risk::High { format!("{}\n\nEsta acción puede ser difícil de deshacer. Crea antes un punto de restauración.", t.desc) } else { t.desc.into() },
            code: t.source(),
            yes: "Ejecutar".into(),
            danger: t.risk == Risk::High,
            input: t.input.map(|(l, d)| (l, d.to_string())),
            act: Box::new(move |a, v| a.start_task(t, &v)),
        });
    }
    fn start_task(&mut self, t: &'static Task, input: &str) {
        let open_only = t.steps.iter().all(|s| matches!(s, catalog::S::O(_)));
        self.submit(t.name, t.reboot, t.build(input), After::Nothing);
        self.drawer |= !open_only;
    }
    pub fn open_drawer(&mut self) {
        self.drawer = true;
    }
    pub fn refresh_startup(&mut self) {
        self.startup = apps::startup_entries();
    }
    pub fn save(&mut self, ctx: &egui::Context) {
        apply(ctx, self.set.dark);
        set_calm(self.set.calm);
        self.set.save();
    }

    /// Fluidez completa al interactuar; 25 cuadros por segundo cuando nadie toca nada.
    fn pace(&mut self, ctx: &egui::Context) {
        let (now, act) = ctx.input(|i| (i.time, i.pointer.is_moving() || i.pointer.any_down() || !i.events.is_empty()));
        self.clock = now;
        if act {
            self.last_input = now;
        }
        if now - self.last_input > 1.2 && now - self.since > 0.8 && self.bits.is_empty() {
            let gap = std::time::Duration::from_millis(40);
            if let Some(w) = gap.checked_sub(self.last_frame.elapsed()) {
                std::thread::sleep(w);
            }
        }
        self.last_frame = std::time::Instant::now();
    }
    fn poll(&mut self, ctx: &egui::Context) {
        self.poll_license(ctx);
        let now = ctx.input(|i| i.time);
        let done: Vec<_> = self.watch.iter().filter(|w| !w.0.active()).cloned().collect();
        self.watch.retain(|w| w.0.active());
        for (j, after) in done {
            match j.state() {
                State::Ok => {
                    self.toast(ctx, true, if j.reboot { format!("{}: listo. Reinicia para completar.", j.title) } else { format!("{}: listo", j.title) });
                    let r = ctx.screen_rect();
                    burst(&mut self.bits, r.center() + vec2(100.0, 0.0), now);
                }
                State::Warn => self.toast(ctx, false, format!("{}: terminó con avisos", j.title)),
                _ => self.toast(ctx, false, format!("{}: cancelado", j.title)),
            }
            match after {
                After::Wu => self.wu.load(wu::status),
                After::Clean => self.junk.start(),
                After::Programs => {
                    self.programs.load(apps::programs);
                    self.bloat.load(apps::bloat);
                }
                After::Office => {
                    self.office.load(crate::office::status);
                    self.programs.load(apps::programs);
                }
                After::Scan => {
                    self.junk.start();
                    if j.state() != State::Cancelled {
                        self.scan.start(av::Scope::Quick);
                    }
                }
                After::Nothing => {}
            }
        }
        let run = self.scan.running.load(Relaxed);
        if self.scan_was && !run {
            let n = self.pending_threats();
            self.boost = None;
            if self.scan.stop.load(Relaxed) {
                self.toast(ctx, false, "Análisis detenido");
            } else if n == 0 {
                self.toast(ctx, true, "Análisis terminado: no se encontraron amenazas");
                let r = ctx.screen_rect();
                burst(&mut self.bits, r.center() + vec2(100.0, 0.0), now);
            } else {
                self.toast(ctx, false, format!("Análisis terminado: {n} archivos por revisar"));
            }
        }
        self.scan_was = run;
        if self.boost.as_ref().is_some_and(|b| b.state() == State::Cancelled) {
            self.boost = None;
        }
        if now - self.synced > 2.0 {
            self.synced = now;
            // El residente es quien vigila: aquí se recogen sus avisos y su estado
            self.set.shield = Settings::load().shield;
            for f in av::load_alerts() {
                let n = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if self.scan.report(f) {
                    self.scan.alerts.lock().unwrap().push(n);
                }
            }
        }
        let alerts = std::mem::take(&mut *self.scan.alerts.lock().unwrap());
        for n in alerts {
            self.toast(ctx, false, format!("Escudo: revisa «{n}» en Antivirus"));
        }
        let usb = std::mem::take(&mut *self.mon.new_usb.lock().unwrap());
        for d in usb {
            self.toast(ctx, true, format!("Unidad {d} conectada. Puedes analizarla en Antivirus."));
        }
        self.mon.want_procs.store(self.view == View::Tech && self.tab == 1, Relaxed);
    }
    pub fn pending_threats(&self) -> usize {
        self.scan.found.lock().unwrap().iter().filter(|f| matches!(f.fate, av::Fate::Pending | av::Fate::Failed(_))).count()
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let narrow = ctx.screen_rect().width() < 1000.0;
        let w = ctx.animate_value_with_time("navw".into(), if narrow { 72.0 } else { 216.0 }, 0.25);
        egui::SidePanel::left("nav").exact_width(w).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(nav())).show(ctx, |ui| {
            let full = ui.max_rect();
            let t = if calm() { 0.0 } else { now as f32 };
            bird(ui.painter(), full.left_top() + vec2(33.0, 45.0), 0.33, t * 14.0, -0.05);
            if w > 170.0 {
                ui.painter().text(full.left_top() + vec2(66.0, 35.0), Align2::LEFT_CENTER, "Colibrí", bold(23.0), Color32::WHITE);
                ui.painter().text(full.left_top() + vec2(66.0, 58.0), Align2::LEFT_CENTER, "Mantenimiento PC", bold(14.0), Color32::from_rgb(98, 217, 162));
                let b = Rect::from_center_size(full.left_top() + vec2(172.0, 37.0), vec2(42.0, 19.0));
                ui.painter().rect_filled(b, 9.5, pollen());
                ui.painter().text(b.center(), Align2::CENTER_CENTER, "BETA", bold(11.0), Color32::from_rgb(38, 26, 2));
            }
            let y0 = full.top() + 92.0;
            let idx = NAV.iter().position(|n| n.0 == self.view);
            let y = ctx.animate_value_with_time("navy".into(), idx.map_or(-9.0, |i| i as f32), if idx.is_some() { 0.22 } else { 0.0 });
            if idx.is_some() {
                let pill = Rect::from_min_size(pos2(full.left() + 10.0, y0 + y * 41.0), vec2(w - 20.0, 37.0));
                ui.painter().rect_filled(pill, 13.0, Color32::from_rgb(98, 214, 160));
            }
            let threats = self.pending_threats();
            for (i, (v, ic, name)) in NAV.iter().enumerate() {
                let r = Rect::from_min_size(pos2(full.left() + 10.0, y0 + i as f32 * 41.0), vec2(w - 20.0, 37.0));
                let resp = hand(ui.interact(r, ui.id().with(i), Sense::click()));
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *name));
                let on = (1.0 - (y - i as f32).abs()).clamp(0.0, 1.0);
                let h = hover(ui, &resp);
                if on < 0.5 {
                    ui.painter().rect_filled(r, 13.0, a(Color32::WHITE, 0.08 * h));
                }
                let c = mix(nav_ink(), Color32::from_rgb(6, 32, 26), on);
                ui.painter().text(r.left_center() + vec2(26.0, 0.0), Align2::CENTER_CENTER, *ic, icon(20.0 + 1.5 * h), c);
                if w > 170.0 {
                    ui.painter().text(r.left_center() + vec2(50.0, -1.0), Align2::LEFT_CENTER, *name, if on > 0.5 { bold(15.0) } else { body(15.0) }, c);
                }
                if *v == View::Virus && threats > 0 {
                    ui.painter().circle_filled(r.right_center() - vec2(18.0, 0.0), 10.0, magenta());
                    ui.painter().text(r.right_center() - vec2(18.0, 0.0), Align2::CENTER_CENTER, threats.min(99), bold(11.5), Color32::WHITE);
                }
                let clicked = resp.clicked();
                if narrow {
                    resp.on_hover_text(*name);
                }
                if clicked {
                    self.go(*v, now);
                }
            }
            let foot = Rect::from_min_max(pos2(full.left() + 12.0, full.bottom() - if w > 170.0 { 172.0 } else { 170.0 }), full.right_bottom() - vec2(12.0, 12.0));
            let mut f = ui.new_child(egui::UiBuilder::new().max_rect(foot));
            let ui = &mut f;
            let open_license = if w > 170.0 {
                let c = if self.lic.enterprise() || self.view == View::License { pollen() } else { Color32::WHITE };
                hand(ui.add(egui::Label::new(egui::RichText::new(self.lic.label()).font(bold(12.5)).color(c)).truncate().sense(Sense::click()))).on_hover_text("Edición, cuenta y licencia").clicked()
            } else {
                false
            };
            if open_license {
                self.go_license(now);
            }
            if w > 170.0 {
                if self.admin {
                    text(ui, "Con permisos de administrador", body(12.5), Color32::from_rgb(98, 214, 160));
                } else if hand(ui.add(egui::Label::new(egui::RichText::new("Modo limitado. Activar todo").font(bold(12.5)).color(pollen())).sense(Sense::click()))).clicked() {
                    self.need_admin();
                }
            }
            let mut to_license = false;
            let mut icons = |ui: &mut Ui| {
                if w <= 170.0 && icon_button(ui, ph::SEAL_CHECK, "Edición y licencia", if self.lic.enterprise() { pollen() } else { nav_ink() }).clicked() {
                    to_license = true;
                }
                let (ic, tip) = if self.set.dark { (ph::SUN, "Usar tema claro") } else { (ph::MOON, "Usar tema oscuro") };
                if icon_button(ui, ic, tip, nav_ink()).clicked() {
                    self.set.dark ^= true;
                    self.save(ctx);
                }
                let (ic, tip) = if self.set.calm { (ph::PLAY, "Activar animaciones") } else { (ph::PAUSE, "Reducir animaciones") };
                if icon_button(ui, ic, tip, nav_ink()).clicked() {
                    self.set.calm ^= true;
                    self.save(ctx);
                }
                // En el menú angosto no cabe: allí se abre desde el logotipo
                if w > 170.0 && icon_button(ui, ph::INFO, "Acerca de y licencia", nav_ink()).clicked() {
                    self.about(ctx);
                }
            };
            if w > 170.0 {
                ui.horizontal(|ui| icons(ui));
            } else {
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.vertical_centered(|ui| icons(ui));
            }
            if to_license {
                self.go_license(now);
            }
            if w > 170.0 {
                text(ui, format!("v{}  ·  powered by", env!("CARGO_PKG_VERSION")), body(12.0), a(nav_ink(), 0.75));
            }
            let full_logo = w > 170.0;
            let (r, re) = ui.allocate_exact_size(if full_logo { vec2(148.0, 44.0) } else { vec2(48.0, 44.0) }, Sense::click());
            if re.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Acerca de y licencia").clicked() {
                self.about(ctx);
            }
            brand(ui.painter(), &self.logo, r, full_logo);
        });
    }

    fn job_bar(&mut self, ctx: &egui::Context) {
        let Some(j) = self.eng.current() else { return };
        let active = j.active();
        let shown = active || self.drawer;
        let k = ease_out(ctx.animate_bool_with_time("jobbar".into(), shown, 0.25));
        if k < 0.01 {
            return;
        }
        let open = ctx.animate_bool_with_time("drawer".into(), self.drawer, 0.25);
        let h = 64.0 + 250.0 * ease_out(open);
        egui::TopBottomPanel::bottom("job").exact_height(h * k).show_separator_line(false).frame(egui::Frame::new().fill(term()).inner_margin(egui::Margin { left: 20, right: 20, top: 12, bottom: 10 })).show(ctx, |ui| {
            let light = Color32::from_rgb(220, 236, 227);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
                let c = r.center();
                match j.state() {
                    State::Running | State::Queued => {
                        let t = ui.input(|i| i.time) as f32;
                        let p = j.progress();
                        ui.painter().circle_stroke(c, 14.0, Stroke::new(4.0, a(light, 0.18)));
                        let g = Color32::from_rgb(98, 214, 160);
                        if p >= 0.0 {
                            arc(ui.painter(), c, 14.0, -1.57, 6.283 * p, Stroke::new(4.0, g));
                        } else {
                            arc(ui.painter(), c, 14.0, t * 4.0, 1.4 + (t * 2.0).sin() * 0.8, Stroke::new(4.0, g));
                        }
                    }
                    State::Ok => {
                        ui.painter().text(c, Align2::CENTER_CENTER, ph::CHECK_CIRCLE, icon(28.0), Color32::from_rgb(98, 214, 160));
                    }
                    _ => {
                        ui.painter().text(c, Align2::CENTER_CENTER, ph::WARNING_CIRCLE, icon(28.0), Color32::from_rgb(246, 186, 62));
                    }
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let n = self.eng.pending();
                    let extra = if n > 1 { format!("  (+{} en espera)", n - 1) } else { String::new() };
                    ui.label(egui::RichText::new(format!("{}{extra}", j.title)).font(bold(14.5)).color(Color32::WHITE));
                    let last = j.lines.lock().unwrap().last().map(|l| l.1.clone()).unwrap_or_else(|| "Preparando…".into());
                    let last: String = last.trim().chars().take(110).collect();
                    let pct = if active && j.progress() >= 0.0 { format!("{:.0} % · ", j.progress() * 100.0) } else { String::new() };
                    ui.set_max_width((ui.available_width() - 190.0).max(100.0));
                    ui.add(egui::Label::new(egui::RichText::new(format!("{pct}{:.0} s · {last}", j.seconds())).font(body(12.5)).color(a(light, 0.75))).truncate());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (ic, tip) = if self.drawer { (ph::CARET_DOWN, "Ocultar detalles") } else { (ph::CARET_UP, "Ver detalles") };
                    if icon_button(ui, ic, tip, light).clicked() {
                        self.drawer ^= true;
                    }
                    if icon_button(ui, ph::COPY, "Copiar resultado", light).clicked() {
                        let t: Vec<String> = j.lines.lock().unwrap().iter().map(|l| l.1.clone()).collect();
                        ui.ctx().copy_text(t.join("\r\n"));
                    }
                    if active && icon_button(ui, ph::STOP, "Cancelar", Color32::from_rgb(255, 130, 160)).clicked() {
                        j.cancel.store(true, Relaxed);
                    }
                });
            });
            if open > 0.3 {
                job_lines(ui, &j, light);
            }
        });
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let scr = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, "fx".into()));
        bits(&p, &mut self.bits, now);
        self.toasts.retain(|t| now - t.0 < 5.0);
        let n = self.toasts.len();
        if n > 3 {
            self.toasts.drain(..n - 3);
        }
        let mut y = scr.top() + 18.0;
        for (t0, ok, s) in &self.toasts {
            let t = (now - t0) as f32;
            let k = ease_out(t / 0.35) * (1.0 - ease_out((t - 4.6) / 0.4));
            let g = p.layout(s.clone(), bold(14.0), Color32::WHITE, 360.0);
            let sz = g.size() + vec2(64.0, 24.0);
            let r = Rect::from_min_size(pos2(scr.right() - (sz.x + 18.0) * k + (1.0 - k) * 10.0, y), sz);
            p.rect_filled(r, 14.0, if *ok { Color32::from_rgb(10, 105, 80) } else { Color32::from_rgb(168, 26, 76) });
            p.text(r.left_center() + vec2(27.0, 0.0), Align2::CENTER_CENTER, if *ok { ph::CHECK_CIRCLE } else { ph::WARNING }, icon(20.0), Color32::WHITE);
            p.galley(r.min + vec2(48.0, 12.0), g, Color32::WHITE);
            y += (sz.y + 8.0) * k;
        }
        if let Some(mut m) = self.modal.take() {
            let mut keep = true;
            let mut go = false;
            let r = egui::Modal::new("dlg".into()).backdrop_color(a(Color32::from_rgb(4, 20, 16), 0.60)).frame(egui::Frame::new().fill(card_col()).corner_radius(22).inner_margin(26)).show(ctx, |ui| {
                ui.set_width(440.0);
                text(ui, &m.title, bold(20.0), ink());
                text(ui, &m.body, body(14.5), dim());
                let mut valid = true;
                if let Some((l, v)) = &mut m.input {
                    ui.add_space(4.0);
                    text(ui, *l, bold(13.5), ink());
                    let e = field(ui, v, "", f32::INFINITY);
                    valid = catalog::valid_input(v);
                    if !valid && !v.is_empty() {
                        text(ui, "Usa solo letras, números, espacios y . : - _ \\ /", body(12.5), magenta());
                    }
                    if e.lost_focus() && valid && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                }
                if !m.code.is_empty() {
                    egui::CollapsingHeader::new("Ver comando").show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| text(ui, &m.code, mono(12.0), dim()));
                    });
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    go |= button_en(ui, "", &m.yes, if m.danger { Btn::Danger } else { Btn::Main }, valid).clicked();
                    if button(ui, "", if m.yes == "Ver licencias" { "Cerrar" } else { "Cancelar" }, Btn::Soft).clicked() {
                        keep = false;
                    }
                });
            });
            if go {
                let v = m.input.map(|i| i.1).unwrap_or_default();
                (m.act)(self, v);
            } else if keep && !r.should_close() {
                self.modal = Some(m);
            }
        }
    }
}
pub fn jsoft_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let i = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/jsoft.png")).unwrap_or_default();
    let img = egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba);
    ctx.load_texture("jsoft", img, egui::TextureOptions::LINEAR)
}
/// Logotipo completo o solo el símbolo, centrado en `r`
pub fn brand(p: &egui::Painter, t: &egui::TextureHandle, r: Rect, full: bool) {
    let u = if full { 1.0 } else { 0.33 };
    let sz = t.size_vec2() * vec2(u, 1.0);
    // La imagen está al doble del tamaño de uso y se alinea a píxeles enteros para verse nítida
    let ppp = p.ctx().pixels_per_point();
    let o = r.center() - sz * 0.25;
    let o = pos2((o.x * ppp).round() / ppp, (o.y * ppp).round() / ppp);
    p.image(t.id(), Rect::from_min_size(o, sz * 0.5), Rect::from_min_max(pos2(0.0, 0.0), pos2(u, 1.0)), Color32::WHITE);
}
fn card_col() -> Color32 {
    theme::card()
}
pub fn field(ui: &mut Ui, v: &mut String, hint: &str, w: f32) -> egui::Response {
    ui.add(egui::TextEdit::singleline(v).hint_text(egui::RichText::new(hint).color(dim())).desired_width(w).margin(egui::Margin::symmetric(14, 10)).font(body(14.5)).background_color(soft()))
}
pub fn job_lines(ui: &mut Ui, j: &Job, light: Color32) {
    let l = j.lines.lock().unwrap();
    egui::ScrollArea::both().id_salt("lines").auto_shrink(false).stick_to_bottom(true).show_rows(ui, 17.0, l.len(), |ui, rows| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (k, s) in &l[rows] {
            let c = match k {
                Kind::Out => light,
                Kind::Command => Color32::from_rgb(150, 190, 175),
                Kind::Error => Color32::from_rgb(255, 150, 172),
                Kind::Good => Color32::from_rgb(98, 214, 160),
            };
            for part in s.split('\n').take(1) {
                ui.add(egui::Label::new(egui::RichText::new(part).font(mono(12.5)).color(c)).extend().selectable(true));
            }
        }
    });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        crate::FIRST_FRAME.store(true, Relaxed);
        self.pace(ctx);
        #[cfg(feature = "capturas")]
        self.shots(ctx);
        self.poll(ctx);
        self.sidebar(ctx);
        self.job_bar(ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(bg())).show(ctx, |ui| self.page(ui));
        self.overlays(ctx);
        // La app de mantenimiento no debe gastar recursos: solo anima cuando se está usando.
        let (focus, min) = ctx.input(|i| (i.viewport().focused.unwrap_or(true), i.viewport().minimized.unwrap_or(false)));
        let busy = self.eng.pending() > 0 || self.scan.running.load(Relaxed) || !self.toasts.is_empty();
        let ms = match () {
            _ if min => 1500,
            _ if !self.bits.is_empty() => 16,
            _ if calm() => if busy { 100 } else { 500 },
            _ if focus => 30,
            _ if busy => 50,
            _ => 1000,
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(ms));
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.scan.stop.store(true, Relaxed);
        for j in self.eng.jobs.lock().unwrap().iter() {
            j.cancel.store(true, Relaxed);
        }
        if self.eng.pending() > 0 {
            std::thread::sleep(std::time::Duration::from_millis(600));
        }
    }
}

#[cfg(feature = "capturas")]
mod shots {
    use super::*;
    pub struct Shots {
        dir: std::path::PathBuf,
        i: usize,
        next: f64,
        asked: bool,
    }
    const LIST: &[(&str, View, usize, bool)] = &[
        ("01_inicio", View::Home, 0, false), ("02_limpiar", View::Clean, 0, false), ("03_grandes", View::Clean, 1, false), ("04_acelerar", View::Speed, 0, false),
        ("05_arranque", View::Speed, 1, false), ("06_antivirus", View::Virus, 0, false), ("07_reparar", View::Fix, 0, false), ("08_programas", View::Programs, 0, false),
        ("09_preinstaladas", View::Programs, 1, false), ("10_update", View::Update, 0, false), ("11_tecnico", View::Tech, 0, false), ("12_procesos", View::Tech, 1, false),
        ("13_consola", View::Tech, 2, false), ("14_inicio_oscuro", View::Home, 0, true), ("15_antivirus_oscuro", View::Virus, 0, true), ("16_update_oscuro", View::Update, 0, true),
        ("17_dialogo", View::Tech, 0, true),
        ("18_angosto", View::Home, 0, false),
        ("19_pc_angosto", View::Pc, 0, false),
        ("20_pc", View::Pc, 0, false),
        ("21_pc_abajo", View::Pc, 9, true),
        ("23_office", View::Programs, 2, false),
        ("24_office_abajo", View::Programs, 2, true),
        ("22_acerca", View::Home, 0, false),
        ("25_licencia", View::License, 0, false),
        ("26_solicitar", View::License, 1, false),
        ("27_cuenta", View::License, 2, true),
        ("28_enterprise", View::License, 3, false),
        ("29_licencia_angosto", View::License, 1, false),
        ("30_inicio_enterprise", View::Home, 0, false),
        ("31_inicio_enterprise_angosto", View::Home, 0, true),
    ];
    impl Shots {
        pub fn from_args() -> Option<Shots> {
            let v: Vec<String> = std::env::args().collect();
            let i = v.iter().position(|x| x == "--shot")?;
            let dir = std::path::PathBuf::from(v.get(i + 1)?);
            std::fs::create_dir_all(&dir).ok()?;
            Some(Shots { dir, i: 0, next: 4.0, asked: false })
        }
    }
    impl App {
        pub fn shots(&mut self, ctx: &egui::Context) {
            let now = ctx.input(|i| i.time);
            ctx.request_repaint();
            let Some(mut s) = self.shot.take() else { return };
            // Las capturas no dependen de la licencia real de esta PC
            if !matches!(LIST[s.i].0, "28_enterprise" | "30_inicio_enterprise" | "31_inicio_enterprise_angosto") {
                self.lic.now = None;
            }
            let img = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
            if let Some(im) = img {
                let f = std::fs::File::create(s.dir.join(format!("{}.png", LIST[s.i].0))).unwrap();
                let mut e = png::Encoder::new(f, im.size[0] as u32, im.size[1] as u32);
                e.set_color(png::ColorType::Rgba);
                let raw: Vec<u8> = im.pixels.iter().flat_map(|p| p.to_array()).collect();
                e.write_header().unwrap().write_image_data(&raw).unwrap();
                s.i += 1;
                // Con COLIBRI_CAPTURAS=11,17 solo se repiten esas pantallas
                if let Ok(only) = std::env::var("COLIBRI_CAPTURAS") {
                    while LIST.get(s.i).is_some_and(|l| !only.split(',').any(|o| l.0.starts_with(o))) {
                        s.i += 1;
                    }
                }
                s.asked = false;
                let Some(l) = LIST.get(s.i) else { std::process::exit(0) };
                apply(ctx, l.3);
                self.go(l.1, now);
                self.tab = l.2;
                if l.0 == "06_antivirus" {
                    self.scan.start(av::Scope::Quick);
                }
                if l.0 == "13_consola" {
                    self.submit("ipconfig", false, vec![Step::Cmd("ipconfig".into())], After::Nothing);
                }
                if l.0 == "17_dialogo" {
                    self.need_enterprise("Esta función");
                }
                if l.0 == "18_angosto" {
                    self.modal = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(840.0, 640.0)));
                }
                if l.1 == View::Programs {
                    self.modal = None;
                }
                if l.1 == View::License {
                    self.modal = None;
                    self.demo_license(l.2);
                    if l.0 == "29_licencia_angosto" {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(840.0, 640.0)));
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(1180.0, 700.0)));
                    }
                }
                if l.0.starts_with("30") || l.0.starts_with("31") {
                    self.demo_license(3);
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(if l.0.starts_with("30") { vec2(1180.0, 700.0) } else { vec2(840.0, 640.0) }));
                }
                if l.0 == "22_acerca" {
                    self.about(ctx);
                }
                if l.0 == "20_pc" {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(1180.0, 1000.0)));
                }
                s.next = now + if l.0 == "23_office" { 14.0 } else if l.1 == View::Pc { 4.0 } else { 0.0 } + if matches!(l.2, 1) || l.0 == "08_programas" || l.0 == "13_consola" { 3.0 } else { 1.4 };
            } else if now > s.next && !s.asked {
                s.asked = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            self.shot = Some(s);
        }
    }
}
