//! Residente junto al reloj: mantiene el escudo activo sin cargar la interfaz.
use crate::settings::Settings;
use crate::sys::{self, wide};
use crate::av;
use std::cell::RefCell;
use std::sync::Arc;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "ColibriAgente";
const LOCK: &str = "Local\\ColibriAgente";
const CB: u32 = WM_APP + 1;
const NIN_BALLOONUSERCLICK: u32 = WM_USER + 5;
const NIN_SELECT: u32 = WM_USER;
const NIN_KEYSELECT: u32 = WM_USER + 1;

struct State {
    scan: Arc<av::Scanner>,
    /// Estado real del escudo: None si aún no se ha intentado
    shield: Option<bool>,
    drives: u32,
    /// Argumentos con los que se abre la ventana al pulsar el último aviso
    click: Vec<String>,
    taskbar_msg: u32,
}
thread_local!(static ST: RefCell<Option<State>> = const { RefCell::new(None) });

fn window() -> HWND {
    unsafe { FindWindowW(wide(CLASS).as_ptr(), std::ptr::null()) }
}
pub fn running() -> bool {
    !window().is_null()
}
/// Arranca el residente si no está activo. Hereda los permisos de quien lo llama.
pub fn ensure() {
    if !running() {
        spawn(&["--bandeja"]);
    }
}
pub fn quit() {
    let w = window();
    if !w.is_null() {
        unsafe { PostMessageW(w, WM_CLOSE, 0, 0) };
    }
}
fn spawn(args: &[&str]) {
    if let Ok(e) = std::env::current_exe() {
        let _ = std::process::Command::new(e).args(args).current_dir(sys::system32()).spawn();
    }
}

pub fn run() {
    let Some(_lock) = sys::single(LOCK) else { return };
    let set = Settings::load();
    let scan = av::Scanner::new();
    let taskbar_msg = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    ST.with(|s| *s.borrow_mut() = Some(State { scan, shield: None, drives: removable(), click: vec![], taskbar_msg }));
    unsafe {
        let h = GetModuleHandleW(std::ptr::null());
        let cls = wide(CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = h;
        wc.lpszClassName = cls.as_ptr();
        RegisterClassW(&wc);
        // Ventana normal pero oculta: las de solo mensajes no reciben TaskbarCreated
        let w = CreateWindowExW(0, cls.as_ptr(), cls.as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), h, std::ptr::null());
        if w.is_null() {
            return;
        }
        // Con permisos elevados hay que admitir los mensajes que envía el Explorador
        for m in [CB, taskbar_msg] {
            ChangeWindowMessageFilterEx(w, m, MSGFLT_ALLOW, std::ptr::null_mut());
        }
        sync(w, &set);
        // Comprueba la licencia Enterprise una vez al día; sin licencia no se conecta
        std::thread::spawn(|| loop {
            if sys::is_admin() && crate::edition::stale() {
                let _ = crate::edition::refresh();
            }
            std::thread::sleep(std::time::Duration::from_secs(3 * 3600));
        });
        add_icon(w);
        SetTimer(w, 1, 2000, None);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

fn removable() -> u32 {
    unsafe {
        let all = GetLogicalDrives();
        (0..26).filter(|i| all >> i & 1 == 1 && GetDriveTypeW(wide(&format!("{}:\\", (b'A' + *i as u8) as char)).as_ptr()) == 2).fold(0, |a, i| a | 1 << i)
    }
}
fn put(dst: &mut [u16], s: &str) {
    let v: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..v.len()].copy_from_slice(&v);
    dst[v.len()] = 0;
}
fn data(w: HWND) -> NOTIFYICONDATAW {
    unsafe {
        let mut d: NOTIFYICONDATAW = std::mem::zeroed();
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = w;
        d.uID = 1;
        d
    }
}
fn tip() -> String {
    ST.with(|s| match s.borrow().as_ref().and_then(|s| s.shield) {
        Some(true) => "Colibrí Mantenimiento PC: escudo activo".into(),
        _ => "Colibrí Mantenimiento PC: escudo apagado".into(),
    })
}
fn add_icon(w: HWND) {
    unsafe {
        let mut d = data(w);
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = CB;
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        d.hIcon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as *const u16, IMAGE_ICON, cx, cy, LR_SHARED) as _;
        put(&mut d.szTip, &tip());
        // Al encender la PC la barra puede tardar en estar lista; TaskbarCreated o el temporizador reintentan
        if Shell_NotifyIconW(NIM_ADD, &d) == 0 {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &d);
    }
}
fn balloon(w: HWND, title: &str, text: &str, warn: bool, click: Vec<String>) {
    let mut d = data(w);
    d.uFlags = NIF_INFO;
    d.dwInfoFlags = if warn { NIIF_WARNING } else { NIIF_INFO };
    put(&mut d.szInfoTitle, title);
    put(&mut d.szInfo, text);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
    ST.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            s.click = click;
        }
    });
}
/// Aplica los ajustes al escudo
fn sync(w: HWND, set: &Settings) {
    let err = ST.with(|s| {
        let mut g = s.borrow_mut();
        let s = g.as_mut()?;
        if s.shield == Some(set.shield) {
            return None;
        }
        let r = s.scan.set_shield(set.shield);
        s.shield = Some(set.shield && r.is_ok());
        Some(r.err())
    });
    if let Some(e) = err {
        let mut d = data(w);
        d.uFlags = NIF_TIP | NIF_SHOWTIP;
        put(&mut d.szTip, &tip());
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
        if let Some(e) = e {
            // Se apaga en los ajustes para no mostrar una protección que no existe
            Settings { shield: false, ..set.clone() }.save();
            balloon(w, "El escudo no pudo activarse", &e, true, vec!["--antivirus".into()]);
        }
    }
}
fn tick(w: HWND) {
    // Si el icono se perdió (o la barra no estaba lista al arrancar) se vuelve a poner
    let mut d = data(w);
    d.uFlags = NIF_TIP | NIF_SHOWTIP;
    put(&mut d.szTip, &tip());
    if unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) } == 0 {
        add_icon(w);
    }
    sync(w, &Settings::load());
    let (alerts, usb) = ST.with(|s| {
        let mut g = s.borrow_mut();
        let Some(s) = g.as_mut() else { return (vec![], 0) };
        let now = removable();
        let new = now & !s.drives;
        s.drives = now;
        let a = std::mem::take(&mut *s.scan.alerts.lock().unwrap());
        // Lo resuelto en la ventana se olvida aquí para volver a avisar si reaparece
        if !a.is_empty() || s.scan.found.lock().unwrap().len() > 200 {
            s.scan.found.lock().unwrap().retain(|f| f.path.exists());
        }
        (a, new)
    });
    if sys::taken(sys::GUI_LOCK) {
        return; // la ventana abierta ya muestra estos avisos
    }
    if let Some(n) = alerts.first() {
        let t = if alerts.len() > 1 { format!("«{n}» y {} archivos más", alerts.len() - 1) } else { format!("«{n}»") };
        balloon(w, "Colibrí encontró algo sospechoso", &format!("{t}. Pulsa aquí para decidir qué hacer."), true, vec!["--antivirus".into()]);
    } else if usb != 0 {
        let l = (b'A' + usb.trailing_zeros() as u8) as char;
        balloon(w, &format!("USB conectado en {l}:"), "Pulsa aquí para buscar virus en la unidad.", false, vec!["--analizar".into(), format!("{l}:")]);
    }
}
fn open(args: &[&str]) {
    if sys::taken(sys::GUI_LOCK) {
        sys::show_gui();
    } else {
        spawn(args);
    }
}
unsafe fn menu(w: HWND) {
    let m = CreatePopupMenu();
    let set = Settings::load();
    AppendMenuW(m, MF_STRING, 1, wide("Abrir Colibrí").as_ptr());
    AppendMenuW(m, MF_STRING, 2, wide("Análisis rápido").as_ptr());
    AppendMenuW(m, MF_STRING | if set.shield { MF_CHECKED } else { 0 }, 3, wide("Escudo en tiempo real").as_ptr());
    AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(m, MF_STRING, 4, wide("Salir y desactivar el escudo").as_ptr());
    SetMenuDefaultItem(m, 1, 0);
    let mut p: POINT = std::mem::zeroed();
    GetCursorPos(&mut p);
    SetForegroundWindow(w);
    let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, w, std::ptr::null());
    PostMessageW(w, WM_NULL, 0, 0);
    DestroyMenu(m);
    match r {
        1 => open(&[]),
        2 => open(&["--analizar"]),
        3 => {
            let s = Settings { shield: !set.shield, ..set };
            s.save();
            sync(w, &s);
        }
        4 => {
            DestroyWindow(w);
        }
        _ => {}
    }
}
unsafe extern "system" fn proc(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        CB => {
            match (lp as u32) & 0xffff {
                NIN_SELECT | NIN_KEYSELECT => open(&[]),
                WM_CONTEXTMENU => menu(w),
                NIN_BALLOONUSERCLICK => {
                    let a = ST.with(|s| s.borrow().as_ref().map(|s| s.click.clone()).unwrap_or_default());
                    open(&a.iter().map(String::as_str).collect::<Vec<_>>());
                }
                _ => {}
            }
            0
        }
        WM_TIMER => {
            tick(w);
            0
        }
        WM_DESTROY => {
            Shell_NotifyIconW(NIM_DELETE, &data(w));
            PostQuitMessage(0);
            0
        }
        _ => {
            let tb = ST.with(|s| s.try_borrow().ok().and_then(|s| s.as_ref().map(|s| s.taskbar_msg)));
            if tb == Some(m) {
                add_icon(w);
                return 0;
            }
            DefWindowProcW(w, m, wp, lp)
        }
    }
}
