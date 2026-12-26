//! Utilidades de bajo nivel: rutas del sistema, elevación y texto.
use std::path::PathBuf;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::MultiByteToWideChar;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Ruta real de System32 (no depende de variables de entorno manipulables).
pub fn system32() -> PathBuf {
    let mut b = [0u16; 300];
    let n = unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 300) } as usize;
    PathBuf::from(String::from_utf16_lossy(&b[..n]))
}
pub fn windir() -> PathBuf {
    let mut b = [0u16; 300];
    let n = unsafe { GetSystemWindowsDirectoryW(b.as_mut_ptr(), 300) } as usize;
    PathBuf::from(String::from_utf16_lossy(&b[..n]))
}
pub fn powershell() -> PathBuf {
    system32().join(r"WindowsPowerShell\v1.0\powershell.exe")
}

/// PATH con las carpetas de Windows primero: ningún otro programa suplanta sus comandos.
pub fn safe_path() -> std::ffi::OsString {
    let s = system32();
    let first = [s.clone(), windir(), s.join("Wbem"), s.join(r"WindowsPowerShell\v1.0")];
    let old = std::env::var_os("PATH").unwrap_or_default();
    std::env::join_paths(first.into_iter().chain(std::env::split_paths(&old))).unwrap_or(old)
}

pub fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}
/// Carpeta de datos del programa en el perfil del usuario.
pub fn data_dir() -> PathBuf {
    let p = env_dir("LOCALAPPDATA").unwrap_or_else(std::env::temp_dir).join("Colibri");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn is_admin() -> bool {
    unsafe {
        let mut tok: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) == 0 {
            return false;
        }
        let mut el = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut n = 0;
        let ok = GetTokenInformation(tok, TokenElevation, &mut el as *mut _ as *mut _, 4, &mut n);
        CloseHandle(tok);
        ok != 0 && el.TokenIsElevated != 0
    }
}

/// Vuelve a abrir el programa pidiendo permisos de administrador (UAC).
pub fn relaunch_as_admin(args: &str) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            wide("runas").as_ptr(),
            wide(&exe.to_string_lossy()).as_ptr(),
            wide(args).as_ptr(),
            std::ptr::null(),
            1,
        )
    };
    r as isize > 32
}

/// Decodifica la salida de consola: UTF-16 (sfc), UTF-8 o página OEM.
pub fn decode_console(raw: &[u8]) -> String {
    let nul = raw.iter().filter(|b| **b == 0).count();
    if raw.len() >= 4 && nul * 3 > raw.len() {
        let clean: Vec<u8> = raw.iter().copied().filter(|b| *b != 0).collect();
        return decode_console(&clean);
    }
    if let Ok(s) = std::str::from_utf8(raw) {
        return s.replace('\0', "");
    }
    decode_oem(raw)
}
fn decode_oem(raw: &[u8]) -> String {
    unsafe {
        let mut out = vec![0u16; raw.len() * 2 + 2];
        let n = MultiByteToWideChar(1, 0, raw.as_ptr(), raw.len() as i32, out.as_mut_ptr(), out.len() as i32);
        String::from_utf16_lossy(&out[..n.max(0) as usize])
    }
}

pub fn human(b: u64) -> String {
    let u = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (b as f64, 0);
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i < 2 { format!("{v:.0} {}", u[i]) } else { format!("{v:.1} {}", u[i]) }
}

/// Reduce el conjunto de trabajo de los procesos. Efecto temporal.
pub fn trim_memory() -> (u32, u64) {
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    let before = s.available_memory();
    s.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut n = 0;
    for pid in s.processes().keys() {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid.as_u32());
            if !h.is_null() {
                if K32EmptyWorkingSet(h) != 0 {
                    n += 1;
                }
                CloseHandle(h);
            }
        }
    }
    s.refresh_memory();
    (n, s.available_memory().saturating_sub(before))
}

/// (existe, en ejecución)
pub fn service_state(name: &str) -> (bool, bool) {
    use windows_sys::Win32::System::Services::*;
    unsafe {
        let m = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if m.is_null() {
            return (false, false);
        }
        let s = OpenServiceW(m, wide(name).as_ptr(), SERVICE_QUERY_STATUS);
        let mut r = (false, false);
        if !s.is_null() {
            let mut st: SERVICE_STATUS = std::mem::zeroed();
            QueryServiceStatus(s, &mut st);
            r = (true, st.dwCurrentState != SERVICE_STOPPED);
            CloseServiceHandle(s);
        }
        CloseServiceHandle(m);
        r
    }
}

/// Reserva un nombre único. None si otro proceso ya lo tiene.
pub fn single(name: &str) -> Option<usize> {
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, wide(name).as_ptr());
        if h.is_null() {
            return None; // creado por un proceso con más permisos
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return None;
        }
        Some(h as usize)
    }
}
pub fn taken(name: &str) -> bool {
    match single(name) {
        Some(h) => {
            unsafe { CloseHandle(h as HANDLE) };
            false
        }
        None => true,
    }
}
pub const GUI_LOCK: &str = "Local\\ColibriVentana";
pub const NAME: &str = "Colibrí Mantenimiento PC";
pub const TITLE: &str = "Colibrí Mantenimiento PC (Beta)";
/// Título hasta la beta.3: permite cerrar esa versión al actualizar
const OLD_TITLE: &str = "Colibrí Beta";
fn gui_window() -> HWND {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if !taken(GUI_LOCK) {
        return std::ptr::null_mut();
    }
    let find = |t: &str| unsafe { FindWindowW(std::ptr::null(), wide(t).as_ptr()) };
    let w = find(TITLE);
    if w.is_null() { find(OLD_TITLE) } else { w }
}
pub fn show_gui() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let w = gui_window();
    if !w.is_null() {
        unsafe {
            ShowWindow(w, SW_RESTORE);
            SetForegroundWindow(w);
        }
    }
}
pub fn close_gui() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let w = gui_window();
    if !w.is_null() {
        unsafe { PostMessageW(w, WM_CLOSE, 0, 0) };
    }
}
/// Cuadro de mensaje nativo. `ask` muestra Sí/No.
pub fn message(text: &str, ask: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let k = if ask { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(TITLE).as_ptr(), k | MB_SETFOREGROUND) == IDYES }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn decodifica() {
        assert_eq!(decode_console("Reparación".as_bytes()), "Reparación");
        let u16b: Vec<u8> = "Comprobar 20%".encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        assert_eq!(decode_console(&u16b), "Comprobar 20%");
        assert!(system32().join("cmd.exe").exists() && powershell().exists());
        assert_eq!(human(1536 * 1024), "1.5 MB");
    }
}
