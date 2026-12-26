//! Office instalado: estado, licencias y desinstalación con la herramienta oficial.
//! Instalarlo, activarlo y repararlo son funciones de Enterprise.
//! Todo sale de los servidores de Microsoft y solo se ejecuta si lleva su firma.
use crate::engine::{self, Job, Kind, Step};
use crate::sys;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Herramienta de implementación de Office, en la red de distribución de Microsoft
const SETUP: &str = "https://officecdn.microsoft.com/pr/wsus/setup.exe";

// ───────── Estado
#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Lic {
    pub id: String,
    pub name: String,
    pub office: bool,
    pub status: u32,
    pub desc: String,
    pub minutes: u64,
    pub tail: String,
}
impl Lic {
    pub fn title(&self) -> String {
        if !self.office {
            return self.name.replace("(R)", "").replace(" edition", "").replace(", ", " ");
        }
        let s = self.name.split(", ").nth(1).unwrap_or(&self.name).split([' ', '_']).next().unwrap_or("");
        let s = s.strip_prefix("Office").unwrap_or(s).trim_start_matches(|c: char| c.is_ascii_digit());
        format!("Office: {}", s.strip_suffix("VL").or(s.strip_suffix('R')).unwrap_or(s))
    }
    pub fn state(&self) -> String {
        let s = match self.status {
            1 => "Activado",
            2 | 3 | 6 => "En periodo de prueba",
            4 => "Windows no la reconoce como original",
            5 => "Sin activar",
            _ => "Sin licencia",
        };
        let ch = if self.desc.contains("KMS") { " · servidor KMS" } else if self.desc.contains("MAK") { " · clave MAK" } else { "" };
        let left = if self.minutes > 0 { format!(" · quedan {} días", self.minutes / 1440) } else { String::new() };
        format!("{s}{ch}{left} · clave terminada en {}", self.tail)
    }
}
#[derive(Clone, Default, Debug)]
pub struct Status {
    /// Productos instalados, separados por coma
    pub products: String,
    pub version: String,
    pub platform: String,
    pub culture: String,
    pub lics: Vec<Lic>,
}
const LICS: &str = "$l=@(Get-CimInstance SoftwareLicensingProduct -Filter 'PartialProductKey is not null' -EA 0 | ForEach-Object {[pscustomobject]@{id=\"$($_.ID)\";name=\"$($_.Name)\";office=(\"$($_.ApplicationID)\" -eq '0ff1ce15-a989-479d-af46-f275c6370663');status=[int]$_.LicenseStatus;desc=\"$($_.Description)\";minutes=[int]$_.GracePeriodRemaining;tail=\"$($_.PartialProductKey)\"}});ConvertTo-Json -InputObject $l -Compress";
pub fn status() -> Status {
    let k = crate::reg::root(true).open_subkey(r"SOFTWARE\Microsoft\Office\ClickToRun\Configuration").ok();
    let g = |n: &str| k.as_ref().and_then(|k| k.get_value::<String, _>(n).ok()).unwrap_or_default();
    let mut lics: Vec<Lic> = engine::ps_output(LICS).ok().and_then(|s| serde_json::from_str(s.trim()).ok()).unwrap_or_default();
    lics.sort_by_key(|l| !l.office);
    Status { products: g("ProductReleaseIds").replace(',', ", "), version: g("VersionToReport"), platform: g("Platform"), culture: g("ClientCulture"), lics }
}

// ───────── Trabajos
/// Solo los administradores pueden escribir aquí: nadie puede cambiar el programa entre comprobarlo y ejecutarlo
fn work_dir() -> Result<PathBuf, String> {
    let d = sys::env_dir("ProgramW6432").or(sys::env_dir("ProgramFiles")).ok_or("No se encontró Archivos de programa.")?.join(r"JSoft\Office");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| format!("No se pudo preparar la carpeta de trabajo: {e}"))?;
    Ok(d)
}
pub struct Temp(pub PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        // También borra la configuración, que puede llevar la clave
        let _ = std::fs::remove_dir_all(&self.0);
        let _ = std::fs::remove_dir(self.0.parent().unwrap_or(&self.0));
    }
}
pub fn q(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}
fn fetch_script(to: &Path) -> String {
    format!(
        "$ErrorActionPreference='Stop';$f='{}';[Net.ServicePointManager]::SecurityProtocol='Tls12';\
Invoke-WebRequest -UseBasicParsing '{SETUP}' -OutFile $f;$s=Get-AuthenticodeSignature $f;\
if($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch '(^|, )O=Microsoft Corporation(,|$)'){{Remove-Item $f;throw 'El archivo no lleva la firma de Microsoft. No se usará.'}};\
'Firma de Microsoft comprobada.'",
        q(to)
    )
}
/// Descarga la herramienta oficial y comprueba su firma
pub fn fetch(job: &Arc<Job>) -> Result<(Temp, PathBuf), String> {
    let t = Temp(work_dir()?);
    let exe = t.0.join("setup.exe");
    job.log(Kind::Command, format!("Descargando la herramienta oficial: {SETUP}"));
    engine::run_ps(job, &fetch_script(&exe), &[]).map_err(|_| "No se pudo obtener la herramienta de Microsoft. Revisa tu conexión.".to_string())?;
    Ok((t, exe))
}
pub fn configure(job: &Arc<Job>, xml: &str) -> Result<(), String> {
    let (t, exe) = fetch(job)?;
    let f = t.0.join("configuracion.xml");
    std::fs::write(&f, xml).map_err(|e| e.to_string())?;
    job.log(Kind::Command, "> setup.exe /configure configuracion.xml");
    engine::run_exe(job, &exe, &format!("/configure \"{}\"", f.display()))
}
pub fn uninstall() -> Vec<Step> {
    vec![Step::Run(Box::new(|j| configure(j, "<Configuration>\r\n  <Remove All=\"TRUE\" />\r\n  <Display Level=\"Full\" />\r\n</Configuration>\r\n")))]
}
pub fn libre() -> Vec<Step> {
    vec![Step::Cmd("winget install --id TheDocumentFoundation.LibreOffice -e --source winget --silent --accept-source-agreements --accept-package-agreements --disable-interactivity".into())]
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn scripts_validos() {
        for s in [fetch_script(Path::new(r"C:\O'Prueba\x")), LICS.into()] {
            crate::catalog::check_ps(&s);
        }
    }
    #[test]
    fn nombres_de_licencia() {
        let l = |n: &str| Lic { name: n.into(), office: true, ..Default::default() }.title();
        assert_eq!(l("Office 21, Office21ProPlus2021VL_MAK_AE1 edition"), "Office: ProPlus2021");
        assert_eq!(l("Office 16, Office16O365HomePremR_Subscription1 edition"), "Office: O365HomePrem");
    }
}
