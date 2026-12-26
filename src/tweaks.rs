//! Ajustes con interruptor. Cada uno se puede deshacer.
use crate::reg::{cu, lm, R, V::*};

pub struct Tweak {
    pub group: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    /// Requiere reiniciar o cerrar sesión para notarse
    pub restart: bool,
    pub regs: &'static [R],
}
macro_rules! tw {
    ($g:expr, $n:expr, $d:expr, $r:expr, [$($x:expr),* $(,)?]) => { Tweak { group: $g, name: $n, desc: $d, restart: $r, regs: &[$($x),*] } };
}
const ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const PW: &str = "Rendimiento";
const PR: &str = "Privacidad";
const DE: &str = "Escritorio";
const SE: &str = "Seguridad";
pub const UP: &str = "Actualizaciones";
pub const GROUPS: &[&str] = &[PW, PR, DE, SE];

pub const TWEAKS: &[Tweak] = &[
    tw!(PW, "Quitar animaciones de ventanas", "Las ventanas aparecen al instante. Se nota mucho en equipos modestos.", true, [
        cu(r"Control Panel\Desktop\WindowMetrics", "MinAnimate", S("0"), S("1")), cu(ADV, "TaskbarAnimations", D(0), D(1))]),
    tw!(PW, "Quitar transparencias", "Menos trabajo para la tarjeta gráfica.", false, [
        cu(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", D(0), D(1))]),
    tw!(PW, "Menús inmediatos", "Reduce la espera al abrir submenús de 400 a 80 milisegundos.", true, [
        cu(r"Control Panel\Desktop", "MenuShowDelay", S("80"), S("400"))]),
    tw!(PW, "Arranque sin espera", "Tus programas de inicio cargan sin el retraso que añade Windows.", true, [
        cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec", D(0), None)]),
    tw!(PW, "Desactivar grabación de juegos", "Apaga Game DVR, que graba en segundo plano mientras juegas.", true, [
        cu(r"System\GameConfigStore", "GameDVR_Enabled", D(0), D(1)), lm(r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR", D(0), None)]),
    tw!(PW, "Apps en segundo plano apagadas", "Las apps de la Tienda no consumen recursos si no las abres. Puede retrasar sus avisos.", true, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", "LetAppsRunInBackground", D(2), None)]),
    tw!(PW, "Edge no se precarga", "Edge deja de quedarse abierto en memoria sin que lo uses.", true, [
        lm(r"SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", D(0), None), lm(r"SOFTWARE\Policies\Microsoft\Edge", "BackgroundModeEnabled", D(0), None)]),
    tw!(PW, "Quitar widgets y noticias", "Elimina el panel de noticias y sus procesos.", true, [
        lm(r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", D(0), None)]),
    tw!(PW, "No compartir actualizaciones", "Tu PC deja de enviar partes de actualizaciones a otros equipos.", false, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", D(0), None)]),
    tw!(PW, "Apagado completo", "Desactiva el inicio rápido. Corrige fallos raros de controladores, a cambio de un arranque algo más lento.", false, [
        lm(r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", D(0), D(1))]),

    tw!(PR, "Reducir telemetría", "Envía a Microsoft solo los datos mínimos que tu edición permite.", true, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", D(0), None),
        lm(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "DoNotShowFeedbackNotifications", D(1), None)]),
    tw!(PR, "Sin identificador de publicidad", "Las apps no pueden usar tu perfil para mostrar anuncios.", false, [
        cu(r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", D(0), D(1))]),
    tw!(PR, "Sin anuncios ni apps sugeridas", "Quita sugerencias del menú Inicio e instalaciones silenciosas.", true, [
        cu(CDM, "SystemPaneSuggestionsEnabled", D(0), D(1)), cu(CDM, "SilentInstalledAppsEnabled", D(0), D(1)),
        cu(CDM, "SoftLandingEnabled", D(0), D(1)), cu(CDM, "SubscribedContent-338388Enabled", D(0), D(1)),
        cu(CDM, "SubscribedContent-338389Enabled", D(0), D(1)), cu(CDM, "SubscribedContent-353694Enabled", D(0), D(1)),
        cu(CDM, "SubscribedContent-353696Enabled", D(0), D(1))]),
    tw!(PR, "Buscar solo en la PC", "El menú Inicio deja de mezclar resultados de internet.", true, [
        cu(r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", D(1), None)]),
    tw!(PR, "Sin historial de actividad", "Windows no guarda ni sube lo que abres.", false, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", D(0), None),
        lm(r"SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities", D(0), None)]),
    tw!(PR, "Desactivar Copilot y Recall", "Apaga el asistente integrado y las capturas periódicas de pantalla.", true, [
        cu(r"Software\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", D(1), None),
        lm(r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", D(1), None)]),
    tw!(PR, "Desactivar ubicación", "Ninguna app conoce dónde estás. Mapas y clima pedirán la ciudad.", false, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors", "DisableLocation", D(1), None)]),

    tw!(DE, "Ver extensiones de archivo", "Distingue un «foto.jpg» de un «foto.jpg.exe» peligroso.", true, [cu(ADV, "HideFileExt", D(0), D(1))]),
    tw!(DE, "Ver archivos ocultos", "Muestra carpetas y archivos ocultos en el Explorador.", true, [cu(ADV, "Hidden", D(1), D(2))]),
    tw!(DE, "Barra de tareas a la izquierda", "Coloca el botón Inicio en la esquina, como en Windows 10.", true, [cu(ADV, "TaskbarAl", D(0), D(1))]),
    tw!(DE, "Explorador abre en Este equipo", "Ves tus discos al entrar, en vez de los archivos recientes.", false, [cu(ADV, "LaunchTo", D(1), D(2))]),
    tw!(DE, "Sin aviso de teclas especiales", "Pulsar Mayús cinco veces ya no abre la ventana de accesibilidad.", true, [
        cu(r"Control Panel\Accessibility\StickyKeys", "Flags", S("506"), S("510"))]),
    tw!(DE, "Rutas largas permitidas", "Acepta rutas de más de 260 caracteres. Útil para programadores.", true, [
        lm(r"SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", D(1), D(0))]),

    tw!(SE, "Bloquear autoarranque de USB", "Una memoria infectada no puede ejecutarse sola.", false, [
        lm(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer", "NoDriveTypeAutoRun", D(255), None)]),
    tw!(SE, "Bloquear scripts .vbs y .js", "Apaga Windows Script Host, vía habitual de virus por correo. Algunos programas antiguos lo necesitan.", false, [
        lm(r"SOFTWARE\Microsoft\Windows Script Host\Settings", "Enabled", D(0), None)]),
    tw!(SE, "Defender frena apps no deseadas", "Detecta barras, adware e instaladores engañosos.", false, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows Defender", "PUAProtection", D(1), None)]),
    tw!(SE, "Desactivar SMB 1", "Cierra el protocolo antiguo que usó WannaCry. Impresoras o NAS muy viejos pueden necesitarlo.", true, [
        lm(r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", "SMB1", D(0), None)]),
    tw!(SE, "Desactivar asistencia remota", "Nadie puede pedir control de tu equipo por esa vía.", false, [
        lm(r"SYSTEM\CurrentControlSet\Control\Remote Assistance", "fAllowToGetHelp", D(0), D(1))]),
    tw!(SE, "Desactivar LLMNR", "Evita que otro equipo de la red suplante nombres y robe contraseñas.", true, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient", "EnableMulticast", D(0), None)]),

    tw!(UP, "No instalar controladores", "Windows Update no reemplaza los drivers que ya funcionan.", false, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate", "ExcludeWUDriversInQualityUpdate", D(1), None)]),
    tw!(UP, "No reiniciar con sesión abierta", "La PC no se reinicia sola mientras trabajas.", false, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoRebootWithLoggedOnUsers", D(1), None)]),
    tw!(UP, "Avisar antes de descargar", "Tú decides cuándo se baja cada actualización.", false, [
        lm(r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "AUOptions", D(2), None)]),
];
