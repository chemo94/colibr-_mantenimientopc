//! Instalación en Archivos de programa, arranque con Windows y desinstalación.
use crate::engine::{ps_output, Job};
use crate::{agent, reg, sys, wu};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Colibri";
/// Nombre visible del acceso directo, y el que tenía hasta la beta.3
const LNK: &str = "Colibrí Mantenimiento PC.lnk";
const OLD_LNK: &str = "Colibri.lnk";
const TASK: &str = "ColibriInicio";

/// Dónde se instala. Las pruebas usan otra carpeta y HKCU.
pub struct Place {
    pub dir: PathBuf,
    pub menu: PathBuf,
    pub desktop: PathBuf,
    pub lm: bool,
}
impl Place {
    /// Carpeta fija: el arranque con permisos exige que nadie sin ellos pueda cambiar el .exe
    pub fn real() -> Place {
        let pf = sys::env_dir("ProgramW6432").or(sys::env_dir("ProgramFiles")).unwrap_or(r"C:\Program Files".into());
        let pd = sys::env_dir("ProgramData").unwrap_or(r"C:\ProgramData".into());
        let pu = sys::env_dir("PUBLIC").unwrap_or(r"C:\Users\Public".into());
        Place { dir: pf.join(r"JSoft\Colibri"), menu: pd.join(r"Microsoft\Windows\Start Menu\Programs"), desktop: pu.join("Desktop"), lm: true }
    }
    pub fn exe(&self) -> PathBuf {
        self.dir.join("Colibri.exe")
    }
}
pub fn is_installed() -> bool {
    let e = Place::real().exe();
    std::env::current_exe().is_ok_and(|c| c.to_string_lossy().eq_ignore_ascii_case(&e.to_string_lossy()))
}
#[cfg(any(test, feature = "instalador"))]
pub fn installed_version(p: &Place) -> Option<String> {
    reg::root(p.lm).open_subkey(KEY).and_then(|k| k.get_value("DisplayVersion")).ok()
}
pub fn autostart() -> bool {
    reg::root(true).open_subkey(format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree\{TASK}")).is_ok()
}
fn q(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}
fn autostart_script(exe: &Path) -> String {
    // Grupo Usuarios con «permisos más altos»: arranca elevado sin mostrar UAC en cada inicio
    format!(
        "$ErrorActionPreference='Stop';$a=New-ScheduledTaskAction -Execute '{}' -Argument '--bandeja';$t=New-ScheduledTaskTrigger -AtLogOn;\
$p=New-ScheduledTaskPrincipal -GroupId 'S-1-5-32-545' -RunLevel Highest;\
$s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -ExecutionTimeLimit ([TimeSpan]::Zero) -Priority 5 -MultipleInstances Parallel;\
$null=Register-ScheduledTask {TASK} -Action $a -Trigger $t -Principal $p -Settings $s -Force",
        q(exe)
    )
}
pub fn set_autostart(on: bool) -> Result<(), String> {
    if on {
        ps_output(&autostart_script(&Place::real().exe())).map(|_| ())
    } else if autostart() {
        ps_output(&format!("Unregister-ScheduledTask {TASK} -Confirm:$false -EA Stop")).map(|_| ())
    } else {
        Ok(())
    }
}
#[cfg(any(test, feature = "instalador"))]
fn shortcut(dir: &Path, exe: &Path) -> Result<(), String> {
    // Se crea sin acentos y se renombra: WScript.Shell falla con ellos en algunos idiomas de Windows
    let lnk = &dir.join(OLD_LNK);
    ps_output(&format!(
        "$ErrorActionPreference='Stop';$l=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$l.TargetPath='{}';$l.WorkingDirectory='{}';$l.Description='Mantenimiento y proteccion para Windows, por JSoft';$l.Save()",
        q(lnk),
        q(exe),
        q(exe.parent().unwrap())
    ))
    .and_then(|_| std::fs::rename(lnk, dir.join(LNK)).map_err(|e| e.to_string()))
}

/// Cierra la ventana y el residente, y espera a que suelten el .exe
fn stop_running(exe: &Path) {
    let mut asked = false;
    let until = Instant::now() + Duration::from_secs(8);
    loop {
        let mut s = sysinfo::System::new();
        s.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let me = std::process::id();
        let l: Vec<_> = s.processes().values().filter(|p| p.pid().as_u32() != me && p.exe().is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()))).collect();
        if l.is_empty() {
            return;
        }
        if !asked {
            // Solo si lo que corre es la copia que se va a reemplazar
            asked = true;
            agent::quit();
            sys::close_gui();
        }
        if Instant::now() > until {
            l.iter().for_each(|p| {
                p.kill();
            });
            std::thread::sleep(Duration::from_millis(500));
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Copia, registra y crea accesos. `step(avance, mensaje)` informa a la interfaz.
#[cfg(any(test, feature = "instalador"))]
pub fn install(p: &Place, exe: &[u8], desktop: bool, mut step: impl FnMut(f32, &str)) -> Result<(), String> {
    let e = |x: std::io::Error| x.to_string();
    step(0.10, "Cerrando versiones anteriores");
    stop_running(&p.exe());
    step(0.35, "Copiando el programa");
    std::fs::create_dir_all(&p.dir).map_err(e)?;
    let new = p.dir.join("Colibri.nuevo");
    std::fs::write(&new, exe).map_err(e)?;
    std::fs::rename(&new, p.exe()).map_err(|x| {
        let _ = std::fs::remove_file(&new);
        format!("No se pudo reemplazar Colibri.exe: {x}")
    })?;
    step(0.55, "Creando accesos directos");
    shortcut(&p.menu, &p.exe())?;
    if desktop || p.desktop.join(OLD_LNK).exists() {
        shortcut(&p.desktop, &p.exe())?;
    }
    step(0.75, "Registrando en Windows");
    let (k, _) = reg::root(p.lm).create_subkey(KEY).map_err(e)?;
    let x = p.exe().display().to_string();
    for (n, v) in [
        ("DisplayName", format!("{} Beta", sys::NAME)),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").into()),
        ("Publisher", "JSoft Solutions".into()),
        ("DisplayIcon", x.clone()),
        ("InstallLocation", p.dir.display().to_string()),
        ("UninstallString", format!("\"{x}\" --desinstalar")),
        ("QuietUninstallString", format!("\"{x}\" --desinstalar --silencio")),
    ] {
        k.set_value(n, &v).map_err(e)?;
    }
    for (n, v) in [("EstimatedSize", (exe.len() / 1024) as u32), ("NoModify", 1), ("NoRepair", 1)] {
        k.set_value(n, &v).map_err(e)?;
    }
    Ok(())
}
fn remove(p: &Place) {
    for d in [&p.menu, &p.desktop] {
        let _ = std::fs::remove_file(d.join(LNK));
        let _ = std::fs::remove_file(d.join(OLD_LNK));
    }
    let _ = reg::root(p.lm).delete_subkey_all(KEY);
}

pub fn uninstall(silent: bool) {
    if !sys::is_admin() {
        sys::relaunch_as_admin(if silent { "--desinstalar --silencio" } else { "--desinstalar" });
        return;
    }
    if !silent && !sys::message("¿Quieres desinstalar Colibrí Mantenimiento PC?\n\nSi Windows Update está bloqueado, se restaurará. Los demás ajustes y los archivos en cuarentena se conservan.", true) {
        return;
    }
    let p = Place::real();
    stop_running(&p.exe());
    let mut notes = String::new();
    // Sin esto el guardián de Windows Update quedaría activo sin programa que lo quite
    let st = wu::status();
    if st.layers.iter().any(|l| l.on && matches!(l.name, "Guardián" | "Firewall")) {
        let j = Job::new("Restaurar Windows Update", false);
        crate::engine::run_job(&j, wu::unblock_steps());
        if j.state() != crate::engine::State::Ok {
            if silent || sys::message("No se pudo restaurar Windows Update por completo.\n\n¿Dejar Colibrí instalado para volver a intentarlo?", true) {
                std::process::exit(1);
            }
            notes = "\n\nWindows Update puede seguir bloqueado.".into();
        }
    }
    if let Err(e) = set_autostart(false) {
        notes += &format!("\n\nLa tarea de inicio no se pudo quitar: {e}");
    }
    remove(&p);
    if !silent {
        sys::message(&format!("Colibrí se desinstaló.{notes}"), false);
    }
    // El .exe no puede borrarse a sí mismo: lo hace cmd cuando este proceso termina
    if is_installed() {
        use std::os::windows::process::CommandExt;
        let d = p.dir.display();
        let _ = std::process::Command::new(sys::system32().join("cmd.exe"))
            .raw_arg(format!("/D /S /C \"ping -n 4 127.0.0.1 >nul & rd /s /q \"{d}\" & rd \"{}\"\"", p.dir.parent().unwrap().display()))
            .current_dir(sys::system32())
            .creation_flags(sys::CREATE_NO_WINDOW)
            .spawn();
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn instala_y_quita_en_carpeta_de_prueba() {
        let b = std::env::temp_dir().join(format!("colibri_inst_{}", std::process::id()));
        for d in ["menu", "escritorio"] {
            std::fs::create_dir_all(b.join(d)).unwrap();
        }
        let p = Place { dir: b.join("JSoft O'Prueba"), menu: b.join("menu"), desktop: b.join("escritorio"), lm: false };
        std::fs::write(p.desktop.join(OLD_LNK), "de una beta anterior").unwrap();
        let mut last = 0.0;
        for data in [&b"version uno"[..], &b"version dos"[..]] {
            install(&p, data, true, |f, _| last = f).unwrap(); // la segunda vez actualiza
            assert_eq!(std::fs::read(p.exe()).unwrap(), data);
        }
        assert!(last > 0.5 && p.menu.join(LNK).exists() && p.desktop.join(LNK).exists());
        assert!(!p.menu.join(OLD_LNK).exists() && !p.desktop.join(OLD_LNK).exists());
        assert_eq!(installed_version(&p).as_deref(), Some(env!("CARGO_PKG_VERSION")));
        remove(&p);
        assert!(installed_version(&p).is_none() && !p.menu.join(LNK).exists() && !p.desktop.join(LNK).exists());
        std::fs::remove_dir_all(b).unwrap();
    }
    #[test]
    fn tarea_de_inicio_valida() {
        crate::catalog::check_ps(&autostart_script(&Place::real().exe()));
    }
}
