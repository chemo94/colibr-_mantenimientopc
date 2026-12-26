//! Pantalla «Licencia»: edición, cuenta, solicitud de Enterprise y activación.
use super::draw::*;
use super::theme::*;
use super::{field, App, View};
use crate::edition::{self as ed, Account, Fail, Form, License, Order, Standing};
use eframe::egui::{self, vec2, Align, Color32, Layout, Ui};
use egui_phosphor::fill as ph;
use std::sync::{Arc, Mutex};

enum Done {
    Code,
    Entered(Account),
    Account(Account),
    Requested(Account),
    Left,
    Activated,
    Checked,
    /// Comprobación automática: sin aviso si falla la red
    Quiet(Result<(), Fail>),
    Released,
    Failed(Fail),
}
pub struct State {
    pub now: Option<License>,
    me: Option<Account>,
    signed: bool,
    mail: String,
    code: String,
    code_sent: bool,
    key: String,
    form: Form,
    asking: bool,
    busy: bool,
    note: Option<(bool, String)>,
    inbox: Arc<Mutex<Vec<Done>>>,
    checked: f64,
}
impl Default for State {
    fn default() -> Self {
        State { now: ed::current(), me: None, signed: ed::session().is_some(), mail: String::new(), code: String::new(), code_sent: false, key: String::new(), form: Form { equipos: "1".into(), meses: 1, ..Default::default() }, asking: false, busy: false, note: None, inbox: Default::default(), checked: -9e9 }
    }
}
impl State {
    pub fn standing(&self) -> Option<Standing> {
        self.now.as_ref().map(|l| l.standing(ed::today()))
    }
    pub fn enterprise(&self) -> bool {
        self.standing().is_some_and(Standing::enterprise)
    }
    /// Texto corto para el menú lateral
    pub fn label(&self) -> String {
        match self.standing() {
            Some(Standing::Active(_)) => "Enterprise".into(),
            Some(Standing::Soon(d)) => format!("Enterprise · {}", days(d)),
            Some(Standing::Grace(_)) => "Enterprise vencida. Renovar".into(),
            Some(Standing::Offline) => "Verificar Enterprise".into(),
            Some(_) => "Renovar Enterprise".into(),
            None => "Community · Pasar a Enterprise".into(),
        }
    }
    fn send(&self, f: impl FnOnce() -> Done + Send + 'static) {
        let inbox = self.inbox.clone();
        std::thread::spawn(move || {
            let d = f();
            inbox.lock().unwrap().push(d);
        });
    }
    fn run(&mut self, f: impl FnOnce() -> Result<Done, Fail> + Send + 'static) {
        if !std::mem::replace(&mut self.busy, true) {
            self.note = None;
            self.send(move || f().unwrap_or_else(Done::Failed));
        }
    }
}
fn days(d: i64) -> String {
    match d {
        0 => "vence hoy".into(),
        1 => "queda 1 día".into(),
        d => format!("quedan {d} días"),
    }
}
fn money(o: &Order) -> String {
    format!("{} {:.2}", if o.moneda == "USD" { "US$" } else { "S/" }, o.monto)
}
fn plural(n: u32) -> String {
    match n {
        0 => "equipos sin límite".into(),
        1 => "1 equipo".into(),
        n => format!("{n} equipos"),
    }
}

impl App {
    pub(super) fn poll_license(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        // Una comprobación al día. El residente también la hace y se lee su resultado.
        if now - self.lic.checked > 3600.0 {
            self.lic.checked = now;
            self.lic.now = ed::current();
            if self.admin && ed::stale() {
                self.lic.send(|| Done::Quiet(ed::refresh()));
            }
        }
        let done = std::mem::take(&mut *self.lic.inbox.lock().unwrap());
        for d in done {
            let l = &mut self.lic;
            if let Done::Quiet(r) = d {
                l.now = ed::current();
                if let Err(e) = r {
                    if e.code == "equipo" {
                        self.toast(ctx, false, e.text);
                    }
                }
                continue;
            }
            l.busy = false;
            match d {
                Done::Quiet(_) => {}
                Done::Code => {
                    l.code_sent = true;
                    l.note = Some((true, format!("Enviamos un código de 6 dígitos a {}. Sirve durante 10 minutos.", l.mail.trim())));
                }
                Done::Entered(a) | Done::Account(a) => {
                    l.signed = true;
                    l.code_sent = false;
                    l.code.clear();
                    if let (true, Some(o)) = (l.form.empresa.is_empty(), a.licencias.first()) {
                        l.form.empresa = o.empresa.clone();
                        l.form.documento = o.documento.clone();
                        l.form.contacto = o.contacto.clone();
                        l.form.telefono = o.telefono.clone();
                    }
                    l.me = Some(a);
                }
                Done::Requested(a) => {
                    l.me = Some(a);
                    l.asking = false;
                    l.note = Some((true, "Recibimos tu solicitud. JSoft te escribirá con el importe y la forma de pago.".into()));
                }
                Done::Left => {
                    l.me = None;
                    l.signed = false;
                    l.asking = false;
                }
                Done::Activated => {
                    l.key.clear();
                    l.now = ed::current();
                    self.toast(ctx, true, "Enterprise está activa en esta PC");
                    let r = ctx.screen_rect();
                    burst(&mut self.bits, r.center() + vec2(100.0, 0.0), now);
                    self.load_account();
                }
                Done::Checked => {
                    l.now = ed::current();
                    self.toast(ctx, true, "Licencia comprobada");
                }
                Done::Released => {
                    l.now = None;
                    self.toast(ctx, true, "Esta PC volvió a Community");
                    self.load_account();
                }
                Done::Failed(e) => {
                    match e.code.as_str() {
                        "sesion" => (l.signed, l.me) = (false, None),
                        "equipo" => l.now = ed::current(),
                        _ => {}
                    }
                    l.note = Some((false, e.text));
                }
            }
        }
    }
    pub(super) fn load_account(&mut self) {
        if self.lic.signed {
            self.lic.run(|| ed::account().map(Done::Account));
        }
    }

    pub(super) fn license(&mut self, ui: &mut Ui) {
        self.head(ui, "Licencia", "Tu edición de Colibrí, tu cuenta y el estado de tu pago.");
        self.status_card(ui);
        if let Some((ok, s)) = self.lic.note.clone() {
            panel(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (ic, c) = if ok { (ph::CHECK_CIRCLE, green()) } else { (ph::WARNING_CIRCLE, magenta()) };
                    ui.label(egui::RichText::new(ic).font(icon(20.0)).color(c));
                    text(ui, s, body(14.5), ink());
                });
            });
        }
        if self.lic.busy {
            bar(ui, -1.0, 5.0, green());
        } else {
            ui.add_space(5.0);
        }
        if !self.lic.enterprise() {
            plans(ui);
        }
        if self.lic.signed {
            self.account_card(ui);
        } else {
            self.enter_card(ui);
        }
    }

    fn status_card(&mut self, ui: &mut Ui) {
        let st = self.lic.standing();
        let ent = self.lic.enterprise();
        let l = self.lic.now.clone();
        let light = Color32::from_rgb(220, 236, 227);
        egui::Frame::new().fill(nav()).corner_radius(22).inner_margin(22).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(if ent { ph::CROWN } else { ph::PLANT }).font(icon(44.0)).color(if ent { pollen() } else { Color32::from_rgb(98, 217, 162) }));
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    text(ui, if ent { "Enterprise Edition" } else { "Community Edition" }, bold(24.0), Color32::WHITE);
                    let s = match (&l, st) {
                        (Some(l), Some(Standing::Active(_))) => format!("{} · vigente hasta el {}", l.empresa, ed::show_day(&l.vence)),
                        (Some(l), Some(Standing::Soon(d))) => format!("{} · vence el {} ({})", l.empresa, ed::show_day(&l.vence), days(d)),
                        (Some(l), Some(Standing::Grace(d))) => format!("Venció el {}. Renueva pronto: Enterprise se apaga en {}.", ed::show_day(&l.vence), if d == 1 { "1 día".into() } else { format!("{d} días") }),
                        (Some(l), Some(Standing::Expired)) => format!("La licencia de {} venció el {}.", l.empresa, ed::show_day(&l.vence)),
                        (Some(_), Some(Standing::Offline)) => "Hace más de 30 días que no se comprueba tu licencia. Conéctate a internet y verifícala.".into(),
                        (Some(l), _) => format!("La licencia de {} está suspendida. Escribe a JSoft.", l.empresa),
                        _ => "Gratis, con las funciones esenciales, para uso personal y sin fines comerciales.".into(),
                    };
                    text(ui, s, body(14.5), light);
                    if let Some(l) = l.as_ref().filter(|_| ent) {
                        text(ui, format!("RUC o documento {} · {} · comprobada el {}", l.documento, plural(l.equipos), ed::show_day(&l.fecha)), body(13.0), a(light, 0.75));
                    }
                });
            });
            if l.is_some() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if button_en(ui, ph::ARROWS_CLOCKWISE, "Verificar ahora", Btn::Main, !self.lic.busy).clicked() && self.need_admin() {
                        self.lic.run(|| ed::refresh().map(|_| Done::Checked));
                    }
                    if button_en(ui, ph::PLUGS, "Quitar de esta PC", Btn::Soft, !self.lic.busy).clicked() && self.need_admin() {
                        self.confirm("¿Quitar Enterprise de esta PC?", "Volverá a Community y su lugar quedará libre para otro equipo. Tu licencia no cambia y puedes activarla aquí otra vez.", "Quitar", false, Box::new(|me| me.lic.run(|| ed::release().map(|_| Done::Released))));
                    }
                });
            }
        });
    }

    fn enter_card(&mut self, ui: &mut Ui) {
        panel(ui, |ui| {
            ui.set_width(ui.available_width());
            text(ui, if self.lic.enterprise() { "Tu cuenta" } else { "Pasar a Enterprise" }, bold(17.0), ink());
            text(ui, "Entra con tu correo para solicitar una licencia, ver tu pago o activar esta PC. No necesitas contraseña: te enviamos un código.", body(14.0), dim());
            ui.add_space(4.0);
            let enter = |ui: &Ui, r: &egui::Response| r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let l = &mut self.lic;
            if !l.code_sent {
                text(ui, "Correo", bold(13.5), ink());
                ui.horizontal_wrapped(|ui| {
                    let r = field(ui, &mut l.mail, "nombre@empresa.com", 320.0);
                    let ok = !l.busy && l.mail.trim().len() > 5 && l.mail.contains('@');
                    if button_en(ui, ph::PAPER_PLANE_TILT, "Enviar código", Btn::Main, ok).clicked() || (ok && enter(ui, &r)) {
                        let m = l.mail.clone();
                        l.run(move || ed::ask_code(&m).map(|_| Done::Code));
                    }
                });
                return;
            }
            text(ui, format!("Código enviado a {}", l.mail.trim()), bold(13.5), ink());
            ui.horizontal_wrapped(|ui| {
                let r = field(ui, &mut l.code, "6 dígitos", 160.0);
                let ok = !l.busy && l.code.chars().filter(char::is_ascii_digit).count() == 6;
                if button_en(ui, ph::SIGN_IN, "Entrar", Btn::Main, ok).clicked() || (ok && enter(ui, &r)) {
                    let (m, c) = (l.mail.clone(), l.code.clone());
                    l.run(move || ed::enter(&m, &c).map(Done::Entered));
                }
                if button_en(ui, "", "Usar otro correo o pedir otro código", Btn::Soft, !l.busy).clicked() {
                    l.code_sent = false;
                    l.code.clear();
                    l.note = None;
                }
            });
        });
    }

    fn account_card(&mut self, ui: &mut Ui) {
        let me = self.lic.me.clone();
        panel(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let w = ui.available_width() - 330.0;
                ui.allocate_ui_with_layout(vec2(w.max(120.0), 40.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(me.as_ref().map(|m| m.correo.as_str()).unwrap_or("Tu cuenta")).font(bold(17.0)).color(ink())).truncate());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button_en(ui, ph::SIGN_OUT, "Cerrar sesión", Btn::Soft, !self.lic.busy).clicked() {
                        self.lic.run(|| {
                            ed::leave();
                            Ok(Done::Left)
                        });
                    }
                    if button_en(ui, ph::ARROWS_CLOCKWISE, "Actualizar", Btn::Soft, !self.lic.busy).clicked() {
                        self.load_account();
                    }
                });
            });
            let Some(me) = &me else {
                text(ui, "No se pudo leer tu cuenta. Pulsa «Actualizar» para reintentar.", body(14.0), dim());
                return;
            };
            if me.licencias.is_empty() {
                text(ui, "Aún no tienes licencias. Solicita una y te enviaremos el importe y la forma de pago.", body(14.0), dim());
            }
            for o in &me.licencias {
                self.order(ui, o);
            }
            ui.add_space(4.0);
            if self.lic.asking || me.licencias.is_empty() {
                self.request_form(ui);
            } else if button(ui, ph::PLUS, "Solicitar otra licencia", Btn::Soft).clicked() {
                self.lic.asking = true;
            }
        });
        if self.lic.enterprise() {
            return;
        }
        panel(ui, |ui| {
            ui.set_width(ui.available_width());
            text(ui, "¿Recibiste un código de licencia?", bold(17.0), ink());
            ui.horizontal_wrapped(|ui| {
                field(ui, &mut self.lic.key, "CB-XXXX-XXXX-XXXX-XXXX", 300.0);
                let c = ed::clean_code(&self.lic.key);
                if button_en(ui, ph::KEY, "Activar con código", Btn::Soft, !self.lic.busy && c.is_some()).clicked() {
                    self.ask_activate(0, c.unwrap());
                }
            });
        });
    }

    fn order(&mut self, ui: &mut Ui, o: &Order) {
        let (tag, col, info) = match o.estado.as_str() {
            "ACTIVA" => ("Pagada", green(), format!("Vigente hasta el {}", ed::show_day(&o.vence))),
            "VENCIDA" => ("Vencida", magenta(), format!("Venció el {}. Escribe a JSoft para renovarla.", ed::show_day(&o.vence))),
            "SUSPENDIDA" => ("Suspendida", magenta(), "Escribe a JSoft para resolverlo.".into()),
            "ANULADA" => ("Anulada", dim(), "Esta licencia ya no se puede usar.".into()),
            _ if o.monto > 0.0 => ("Pago pendiente", amber(), format!("Importe: {}. Podrás activarla cuando JSoft confirme el pago.", money(o))),
            _ => ("En revisión", amber(), "JSoft te enviará el importe y la forma de pago.".into()),
        };
        egui::Frame::new().fill(soft()).corner_radius(14).inner_margin(14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&o.empresa).font(bold(15.5)).color(ink()));
                ui.label(egui::RichText::new(tag).font(bold(13.5)).color(col));
            });
            text(ui, info, body(14.0), ink());
            let used = if o.max_equipos > 0 { format!("{} de {} en uso", o.equipos, plural(o.max_equipos)) } else { format!("{} en uso, sin límite", plural(o.equipos.max(1))) };
            text(ui, if o.codigo.is_empty() { used } else { format!("{used} · {}", o.codigo) }, body(13.0), dim());
            if o.estado == "ACTIVA" && !self.lic.enterprise() && button_en(ui, ph::SEAL_CHECK, "Activar en esta PC", Btn::Main, !self.lic.busy).clicked() {
                self.ask_activate(o.id, String::new());
            }
        });
    }

    /// Muestra qué se envía antes de registrar la PC
    fn ask_activate(&mut self, id: u32, code: String) {
        if !self.need_admin() {
            return;
        }
        let p = ed::pc();
        let b = format!("Para registrar este equipo se enviarán a JSoft estos datos:\n\nNombre: {}\nSistema: {}\nProcesador: {}\nMemoria: {}\nPlaca: {}\nVersión: {}\n\nTambién un identificador cifrado de la PC. Una vez al día se enviarán de nuevo para comprobar la licencia. No se envían tus archivos ni lo que haces.", p.nombre, p.windows, p.procesador, p.memoria, p.placa, env!("CARGO_PKG_VERSION"));
        self.confirm("¿Activar Enterprise en esta PC?", &b, "Activar", false, Box::new(move |me| me.lic.run(move || ed::activate(id, &code).map(|_| Done::Activated))));
    }

    fn request_form(&mut self, ui: &mut Ui) {
        let l = &mut self.lic;
        text(ui, "Solicitar Enterprise", bold(16.0), ink());
        let two = ui.available_width() > 620.0;
        let w = if two { (ui.available_width() - 12.0) / 2.0 } else { ui.available_width() };
        let cell = |ui: &mut Ui, t: &str, v: &mut String, hint: &str| {
            ui.allocate_ui_with_layout(vec2(w, 66.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 4.0;
                text(ui, t, bold(13.5), ink());
                field(ui, v, hint, w - 28.0);
            });
        };
        let f = &mut l.form;
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.horizontal_wrapped(|ui| {
            cell(ui, "Empresa o negocio", &mut f.empresa, "Razón social");
            cell(ui, "RUC o documento", &mut f.documento, "Solo letras, números y guiones");
        });
        ui.horizontal_wrapped(|ui| {
            cell(ui, "Tu nombre", &mut f.contacto, "Persona de contacto");
            cell(ui, "Teléfono (opcional)", &mut f.telefono, "WhatsApp o fijo");
        });
        ui.horizontal_wrapped(|ui| {
            cell(ui, "Número de equipos", &mut f.equipos, "De 1 a 500");
            ui.allocate_ui_with_layout(vec2(w, 66.0), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.spacing_mut().interact_size.y = 40.0;
                ui.spacing_mut().button_padding.x = 14.0;
                text(ui, "Forma de pago", bold(13.5), ink());
                egui::ComboBox::from_id_salt("meses").width(180.0).selected_text(egui::RichText::new(ed::TERMS[f.meses].0).font(body(14.5))).show_ui(ui, |ui| {
                    for (i, t) in ed::TERMS.iter().enumerate() {
                        ui.selectable_value(&mut f.meses, i, t.0);
                    }
                });
            });
        });
        let ok = !f.empresa.trim().is_empty() && !f.contacto.trim().is_empty() && f.documento.trim().len() >= 6 && f.equipos.trim().parse::<u32>().is_ok_and(|n| (1..=500).contains(&n));
        ui.horizontal_wrapped(|ui| {
            if button_en(ui, ph::PAPER_PLANE_TILT, "Enviar solicitud", Btn::Main, ok && !l.busy).clicked() {
                let f = l.form.clone();
                l.run(move || ed::request(&f).map(Done::Requested));
            }
            if l.asking && button(ui, "", "Cancelar", Btn::Soft).clicked() {
                l.asking = false;
            }
            text(ui, "Solicitar no genera ningún cobro. Si pides más de un equipo, JSoft te confirma el importe.", body(13.0), dim());
        });
    }

    pub(super) fn go_license(&mut self, now: f64) {
        self.go(View::License, now);
        self.lic.now = ed::current();
        if self.lic.me.is_none() {
            self.load_account();
        }
    }
    #[cfg(feature = "capturas")]
    pub(super) fn demo_license(&mut self, step: usize) {
        let o = |estado: &str, monto: f64| Order { id: 1, codigo: if estado == "ACTIVA" { "CB-ABCD-EFGH-JKLM-NPQR".into() } else { String::new() }, empresa: "Ferretería Ejemplo S.A.C.".into(), documento: "20123456789".into(), estado: estado.into(), monto, moneda: "PEN".into(), vence: "2027-12-26".into(), max_equipos: 5, equipos: 2, ..Default::default() };
        let l = &mut self.lic;
        l.busy = false;
        l.note = None;
        l.signed = step > 0;
        l.me = (step > 0).then(|| Account { correo: "compras@ejemplo.com".into(), licencias: match step { 1 => vec![], _ => vec![o("ACTIVA", 350.0), o("PENDIENTE", 120.0)] } });
        if step == 3 {
            l.now = serde_json::from_value(serde_json::json!({"tipo":"colibri","empresa":"Ferretería Ejemplo S.A.C.","documento":"20123456789","estado":"ACTIVA","vence":"2027-12-26","gracia":7,"aviso":15,"equipos":5,"fecha":ed::today().format("%Y-%m-%d").to_string()})).ok();
        }
    }
}

fn plans(ui: &mut Ui) {
    let w = ui.available_width();
    let two = w > 620.0;
    let cw = if two { (w - 12.0) / 2.0 } else { w };
    let card = |ui: &mut Ui, ic: &str, t: &str, price: &str, per: &str, d: &[&str]| {
        ui.allocate_ui_with_layout(vec2(cw, 0.0), Layout::top_down(Align::Min), |ui| {
            panel(ui, |ui| {
                ui.set_width(cw - 36.0);
                ui.set_min_height(if two { 262.0 } else { 0.0 });
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(ic).font(icon(20.0)).color(green()));
                    text(ui, t, bold(17.0), ink());
                });
                text(ui, price, bold(30.0), ink());
                text(ui, per, body(14.0), dim());
                ui.add_space(4.0);
                for s in d {
                    ui.horizontal_top(|ui| {
                        ui.label(egui::RichText::new(ph::CHECK_CIRCLE).font(icon(17.0)).color(green()));
                        text(ui, *s, body(14.0), ink());
                    });
                }
            });
        });
    };
    let show = |ui: &mut Ui| {
        card(ui, ph::PLANT, "Community", "Gratis", "Para uso personal y sin fines comerciales.", &[
            "Mantenimiento con un botón, limpieza y ajustes",
            "Antivirus, cuarentena y escudo en tiempo real",
            "16 reparaciones de problemas comunes",
            "Ficha de tu PC y desinstalador de programas",
            "Consultas del modo técnico",
        ]);
        card(ui, ph::CROWN, "Enterprise", &format!("US$ {} al mes", ed::MONTHLY), &format!("o US$ {} al año. Licencia para 1 equipo.", ed::YEARLY), &[
            "Todo lo de Community",
            "Bloqueo de Windows Update",
            "Instalar, activar y reparar Office",
            "Todas las herramientas técnicas y la consola",
            "Actualizar todos los programas a la vez",
            "Permite usarlo en empresas y en servicios que cobras",
        ]);
    };
    ui.spacing_mut().item_spacing.x = 12.0;
    if two {
        ui.horizontal_top(show);
    } else {
        ui.vertical(show);
    }
}
