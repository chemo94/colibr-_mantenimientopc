//! Estado del bloqueo de Windows Update y cómo quitarlo. Aplicarlo es una función de Enterprise.
//!
//! El bloqueo tiene cinco capas, todas reversibles:
//!
//! 1. Servicios wuauserv, UsoSvc y WaaSMedicSvc deshabilitados (el último es el que
//!    «repara» Windows Update cuando otros programas solo detienen el primero).
//! 2. Directivas de grupo que anulan la búsqueda y desvían el servidor a la propia PC.
//! 3. Fecha de pausa llevada al año 2099.
//! 4. Regla de firewall que corta la salida del servicio.
//! 5. Guardián: tarea de SYSTEM que repone el bloqueo al arrancar y cada 2 horas.
use crate::engine::{Job, Kind, Step};
use crate::reg::{self, lm, R, V::*};
use crate::sys;
use std::fmt::Write;

const WU: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const AU: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
const UX: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
const FAR: &str = "2099-12-31T00:00:00Z";
const START: &str = "2025-01-01T00:00:00Z";
pub const GUARD: &str = "ColibriGuardiaWU";
pub const RULE: &str = "ColibriBloqueoWU";

pub const SERVICES: &[(&str, &str, R)] = &[
    ("wuauserv", "Windows Update", lm(r"SYSTEM\CurrentControlSet\Services\wuauserv", "Start", D(4), D(3))),
    ("UsoSvc", "Orquestador de actualizaciones", lm(r"SYSTEM\CurrentControlSet\Services\UsoSvc", "Start", D(4), D(2))),
    ("WaaSMedicSvc", "Autorreparador de Update", lm(r"SYSTEM\CurrentControlSet\Services\WaaSMedicSvc", "Start", D(4), D(3))),
];
pub const POLICY: &[R] = &[
    lm(WU, "DisableWindowsUpdateAccess", D(1), None),
    lm(WU, "DoNotConnectToWindowsUpdateInternetLocations", D(1), None),
    lm(WU, "WUServer", S("http://127.0.0.1:8530"), None),
    lm(WU, "WUStatusServer", S("http://127.0.0.1:8530"), None),
    lm(WU, "UpdateServiceUrlAlternate", S("http://127.0.0.1:8530"), None),
    lm(AU, "UseWUServer", D(1), None),
    lm(AU, "NoAutoUpdate", D(1), None),
];
pub const PAUSE: &[R] = &[
    lm(UX, "PauseUpdatesStartTime", S(START), None),
    lm(UX, "PauseUpdatesExpiryTime", S(FAR), None),
    lm(UX, "PauseFeatureUpdatesStartTime", S(START), None),
    lm(UX, "PauseFeatureUpdatesEndTime", S(FAR), None),
    lm(UX, "PauseQualityUpdatesStartTime", S(START), None),
    lm(UX, "PauseQualityUpdatesEndTime", S(FAR), None),
];

#[derive(Clone, Default)]
pub struct Layer {
    pub name: &'static str,
    pub detail: String,
    pub on: bool,
}
#[derive(Clone, Default)]
pub struct Status {
    pub layers: Vec<Layer>,
}
impl Status {
    pub fn blocked(&self) -> bool {
        !self.layers.is_empty() && self.layers.iter().all(|l| l.on)
    }
    pub fn partial(&self) -> bool {
        !self.blocked() && self.layers.iter().any(|l| l.on)
    }
}

/// Lee el estado verdadero del sistema, no lo que el programa «cree» haber hecho.
pub fn status() -> Status {
    let mut det = String::new();
    let mut ok = true;
    for (id, name, r) in SERVICES {
        let running = sys::service_state(id).1;
        let dis = r.current().as_deref() == Some("4");
        ok &= dis && !running;
        let t = match (dis, running) {
            (true, false) => "bloqueado",
            (true, true) => "se apaga al reiniciar",
            (_, true) => "en ejecución",
            _ => "disponible",
        };
        let _ = write!(det, "{}{name}: {t}", if det.is_empty() { "" } else { " · " });
    }
    let l = |name, on, a: &str, b: &str| Layer { name, on, detail: if on { a } else { b }.to_string() };
    let hk = reg::root(true);
    let rule = hk
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules")
        .and_then(|k| k.get_value::<String, _>(RULE))
        .is_ok();
    let guard = hk
        .open_subkey(format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree\{GUARD}"))
        .is_ok();
    Status {
        layers: vec![
            Layer { name: "Servicios", detail: det, on: ok },
            l("Directivas de grupo", reg::applied(POLICY), "Windows no puede buscar ni descargar", "Windows busca actualizaciones con normalidad"),
            l("Pausa extendida", reg::applied(PAUSE), "En pausa hasta 2099", "Sin pausa"),
            l("Firewall", rule, "Salida a internet cortada para el servicio", "El servicio puede conectarse"),
            l("Guardián", guard, "Repone el bloqueo al arrancar y cada 2 horas", "Nadie vigila que el bloqueo se mantenga"),
        ],
    }
}

fn restore_script() -> String {
    let mut s = String::from("$ErrorActionPreference='SilentlyContinue';");
    for (n, _, r) in SERVICES {
        let v = reg::original_dword(r).unwrap_or(match r.off {
            D(d) => d,
            _ => 3,
        });
        let mode = if v == 2 { "auto" } else { "demand" };
        let _ = write!(s, "sc.exe config {n} start= {mode};Set-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Services\\{n}' Start {v};");
    }
    s.push_str("$k='HKLM:\\SOFTWARE\\Colibri';foreach($p in (Get-ItemProperty $k).TareasWU){$i=$p.LastIndexOf('\\')+1;$null=Enable-ScheduledTask -TaskPath $p.Substring(0,$i) -TaskName $p.Substring($i)};Remove-ItemProperty $k TareasWU");
    s
}
/// Registra una tarea de SYSTEM, la ejecuta y espera a que termine.
pub fn as_system(name: &str, script: &str, permanent: bool) -> String {
    debug_assert!(!script.contains('"'));
    let trig = if permanent {
        "-Trigger @((New-ScheduledTaskTrigger -AtStartup),(New-ScheduledTaskTrigger -Once -At (Get-Date) -RepetitionInterval (New-TimeSpan -Hours 2)))"
    } else {
        ""
    };
    let end = if permanent { "" } else { "Unregister-ScheduledTask $n -Confirm:$false;" };
    format!(
        "$ErrorActionPreference='Stop';$n='{name}';$c='{}';\
$a=New-ScheduledTaskAction -Execute \"$PSHOME\\powershell.exe\" -Argument ('-NoProfile -NonInteractive -WindowStyle Hidden -Command \"'+$c+'\"');\
$st=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -ExecutionTimeLimit (New-TimeSpan -Minutes 10);\
$null=Register-ScheduledTask $n -Action $a {trig} -Settings $st -User 'S-1-5-18' -RunLevel Highest -Force;\
Start-ScheduledTask $n;$i=0;do{{Start-Sleep -Milliseconds 700;$i++}}while((Get-ScheduledTask $n).State -eq 'Running' -and $i -lt 150);{end}\
'Tarea de SYSTEM ejecutada.'",
        script.replace('\'', "''")
    )
}

pub fn unblock_steps() -> Vec<Step> {
    vec![
        Step::Ps(format!("$t=Get-ScheduledTask {GUARD} -EA 0;if($t){{$t|Stop-ScheduledTask;$t|Unregister-ScheduledTask -Confirm:$false}};$null=Remove-NetFirewallRule -Name {RULE} -EA 0;$global:LASTEXITCODE=0;'Guardián y firewall retirados.'")),
        Step::Native(Box::new(|j: &Job| {
            reg::revert(POLICY)?;
            reg::revert(PAUSE)?;
            j.log(Kind::Good, "Directivas y pausa restauradas.");
            Ok(())
        })),
        Step::Ps(as_system("ColibriRestauraWU", &restore_script(), false)),
        Step::Ps("Start-Service wuauserv,UsoSvc -EA 0;$global:LASTEXITCODE=0;'Servicios iniciados.'".into()),
        Step::Native(Box::new(|j: &Job| {
            let sv: Vec<R> = SERVICES.iter().map(|s| s.2).collect();
            let bad: Vec<&str> = SERVICES.iter().filter(|s| s.2.current().as_deref() == Some("4")).map(|s| s.0).collect();
            if !bad.is_empty() || status().layers[1..].iter().any(|l| l.on) {
                return Err(format!("No se restauró todo. Servicios aún bloqueados: {}", if bad.is_empty() { "ninguno".into() } else { bad.join(", ") }));
            }
            reg::forget(&sv)?;
            j.log(Kind::Good, "Windows Update vuelve a funcionar.");
            Ok(())
        })),
    ]
}

#[cfg(test)]
mod t {
    use super::*;
    /// Todas las piezas de PowerShell deben ser sintácticamente válidas.
    #[test]
    fn scripts_validos() {
        for s in unblock_steps() {
            if let Step::Ps(p) = s {
                crate::catalog::check_ps(&p);
            }
        }
        crate::catalog::check_ps(&restore_script());
        assert!(!restore_script().contains('"'));
    }
    #[test]
    fn estado_tiene_cinco_capas() {
        assert_eq!(status().layers.len(), 5);
        assert!(!Status::default().blocked());
    }
}
