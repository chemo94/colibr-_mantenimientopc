//! Catálogo de herramientas. Los comandos se muestran al técnico tal como se ejecutan.
use crate::engine::{Job, Kind, Step};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Risk {
    /// Solo lee información
    Read,
    Safe,
    /// Cambia configuración o interrumpe algo: pide confirmación
    Care,
    /// Puede dejar algo sin funcionar: confirmación destacada
    High,
}
#[derive(Clone, Copy)]
pub enum S {
    C(&'static str),
    P(&'static str),
    O(&'static str),
    N(fn(&Job) -> Result<(), String>),
}
pub struct Task {
    pub cat: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub risk: Risk,
    pub admin: bool,
    pub reboot: bool,
    /// (etiqueta, valor inicial) si necesita un dato
    pub input: Option<(&'static str, &'static str)>,
    pub steps: &'static [S],
}
use Risk::*;
use S::*;

pub const REP: &str = "Reparar Windows";
pub const DSK: &str = "Discos";
pub const NET: &str = "Red e internet";
pub const PER: &str = "Rendimiento y energía";
pub const SEC: &str = "Seguridad";
pub const DRV: &str = "Controladores";
pub const INF: &str = "Información e informes";
pub const SOF: &str = "Programas";
pub const USR: &str = "Usuarios y arranque";
pub const WIN: &str = "Consolas de Windows";
pub const CATS: &[&str] = &[REP, DSK, NET, PER, SEC, DRV, INF, SOF, USR, WIN];

/// Tabla de herramientas: CATEGORÍA Riesgo [a = administrador] [r = reinicio] [(dato, valor)]: "nombre", "descripción" => [pasos];
#[macro_export]
macro_rules! tasks {
    ($( $cat:ident $risk:ident $($flag:ident)* $(($lab:expr, $def:expr))? : $name:expr, $desc:expr => [$($s:expr),* $(,)?]; )*) => {
        &[$( $crate::catalog::Task { cat: $cat, name: $name, desc: $desc, risk: $risk, admin: $crate::tasks!(@has a $($flag)*), reboot: $crate::tasks!(@has r $($flag)*),
            input: $crate::tasks!(@inp $(($lab, $def))?), steps: &[$($s),*] } ),*]
    };
    (@has a a $($r:ident)*) => { true };
    (@has r r $($r:ident)*) => { true };
    (@has $x:ident $h:ident $($r:ident)*) => { $crate::tasks!(@has $x $($r)*) };
    (@has $x:ident) => { false };
    (@inp) => { None };
    (@inp ($l:expr, $d:expr)) => { Some(($l, $d)) };
}

/// Herramientas de Community: consultas, consolas de Windows, lo que usa «Reparar», lo que protege
/// la PC y lo que deshace un cambio. Nadie debe pagar para volver atrás.
pub const TASKS: &[Task] = tasks! {
    // ───────── Reparar
    REP Safe a r: "Reparación completa de Windows", "Recupera la imagen del sistema y después los archivos dañados. Puede tardar 30 minutos." => [C("DISM /Online /Cleanup-Image /RestoreHealth"), C("sfc /scannow")];
    REP Read a: "Verificar archivos sin reparar", "Igual que SFC, pero solo informa." => [C("sfc /verifyonly")];
    REP Read a: "DISM: estado rápido de la imagen", "Indica si ya se detectó daño en el almacén de componentes." => [C("DISM /Online /Cleanup-Image /CheckHealth")];
    REP Read a: "DISM: análisis profundo de la imagen", "Busca daños en el almacén de componentes." => [C("DISM /Online /Cleanup-Image /ScanHealth")];
    REP Safe: "Arreglar iconos y miniaturas", "Reconstruye la caché de iconos. El escritorio parpadea un momento." => [P("Stop-Process -Name explorer -Force -EA 0;Start-Sleep 1;Remove-Item \"$env:LOCALAPPDATA\\IconCache.db\",\"$env:LOCALAPPDATA\\Microsoft\\Windows\\Explorer\\iconcache_*.db\",\"$env:LOCALAPPDATA\\Microsoft\\Windows\\Explorer\\thumbcache_*.db\" -Force -EA 0;Start-Sleep 1;if(-not(Get-Process explorer -EA 0)){Start-Process explorer};'Iconos reconstruidos.'")];
    REP Safe: "Reiniciar el Explorador", "Solución rápida si la barra de tareas o el escritorio no responden." => [P("Stop-Process -Name explorer -Force -EA 0;Start-Sleep 2;if(-not(Get-Process explorer -EA 0)){Start-Process explorer};'Explorador reiniciado.'")];
    REP Safe: "Reparar menú Inicio y búsqueda", "Reinicia los procesos del menú Inicio y del buscador." => [P("Stop-Process -Name StartMenuExperienceHost,SearchHost,SearchApp,ShellExperienceHost -Force -EA 0;'Listo. Abre el menú Inicio para comprobarlo.'")];
    REP Safe a: "Arreglar el sonido", "Reinicia los servicios de audio cuando la PC se queda muda." => [P("Restart-Service AudioEndpointBuilder -Force -EA Stop;Start-Service Audiosrv -EA Stop;'Servicios de audio reiniciados.'")];
    REP Safe a: "Destrabar la impresora", "Vacía la cola de impresión atascada y reinicia el servicio." => [P("Stop-Service Spooler -Force -EA Stop;Remove-Item \"$env:SystemRoot\\System32\\spool\\PRINTERS\\*\" -Force -EA 0;Start-Service Spooler -EA Stop;'Cola de impresión vacía.'")];
    REP Safe a: "Arreglar Bluetooth", "Reinicia el servicio Bluetooth." => [P("Restart-Service bthserv -Force -EA Stop;'Bluetooth reiniciado. Vuelve a conectar tu dispositivo.'")];
    REP Safe a: "Sincronizar fecha y hora", "Corrige el reloj. Una hora errónea causa fallos en páginas web." => [P("Set-Service w32time -StartupType Manual;Start-Service w32time -EA Stop;w32tm /resync /force")];
    REP Safe: "Reparar la Microsoft Store", "Borra la caché de la Tienda y la vuelve a abrir." => [O("wsreset.exe")];
    REP Care: "Volver a registrar apps de Windows", "Repara Calculadora, Fotos y otras apps que no abren." => [P("Get-AppxPackage | Where-Object {$_.InstallLocation -and -not $_.IsFramework} | ForEach-Object { $_.Name; Add-AppxPackage -DisableDevelopmentMode -Register \"$($_.InstallLocation)\\AppXManifest.xml\" -EA SilentlyContinue };'Terminado. Las apps en uso se omiten.'")];
    REP Safe a: "Reconstruir el índice de búsqueda", "Úsalo si Windows no encuentra tus archivos. Tarda en rehacerse." => [P("Stop-Service WSearch -Force -EA Stop;Set-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows Search' SetupCompletedSuccessfully 0 -EA Stop;Start-Service WSearch -EA Stop;'Índice en reconstrucción.'")];
    REP Safe a r: "Reconstruir caché de fuentes", "Corrige letras cortadas o símbolos extraños." => [P("Stop-Service FontCache -Force -EA Stop;Remove-Item \"$env:SystemRoot\\ServiceProfiles\\LocalService\\AppData\\Local\\FontCache\\*\" -Recurse -Force -EA 0;Start-Service FontCache -EA 0;'Caché de fuentes borrada.'")];
    REP Read a: "Verificar repositorio WMI", "Comprueba la base de datos de administración de Windows." => [C("winmgmt /verifyrepository")];
    REP Read: "Ver archivo hosts", "Muestra redirecciones. Los virus lo usan para suplantar páginas." => [P("Get-Content \"$env:SystemRoot\\System32\\drivers\\etc\\hosts\"")];
    REP Safe a: "Crear punto de restauración", "Guarda el estado actual para poder volver atrás." => [N(restore_point)];
    REP Read a: "Ver puntos de restauración", "Lista las copias disponibles." => [P("Get-ComputerRestorePoint | Format-Table SequenceNumber,Description,@{n='Fecha';e={$_.ConvertToDateTime($_.CreationTime)}} -AutoSize | Out-String -Width 160")];
    REP Safe: "Volver a un punto anterior", "Abre el asistente de restauración del sistema." => [O("rstrui.exe")];
    REP Read a: "Estado del entorno de recuperación", "Comprueba si Windows RE está habilitado." => [C("reagentc /info")];
    // ───────── Discos
    DSK Read: "Salud física de los discos", "Estado, tipo, desgaste, temperatura y horas de uso." => [P("Get-PhysicalDisk | ForEach-Object { $r=$_|Get-StorageReliabilityCounter -EA SilentlyContinue; [pscustomobject]@{Disco=$_.FriendlyName;Tipo=$_.MediaType;Salud=$_.HealthStatus;GB=[math]::Round($_.Size/1GB);Temp=$r.Temperature;'Desgaste%'=$r.Wear;Horas=$r.PowerOnHours;ErrLectura=$r.ReadErrorsUncorrected} } | Format-Table -AutoSize | Out-String -Width 180")];
    DSK Read a ("Unidad", "C:"): "Revisar disco sin detenerlo", "Análisis en línea de NTFS." => [C("chkdsk {input} /scan")];
    DSK Care a r ("Unidad", "C:"): "Reparar disco al reiniciar", "Programa una revisión completa con búsqueda de sectores dañados. Puede tardar horas." => [C("(echo S& echo Y)| chkdsk {input} /f /r")];
    DSK Read a ("Unidad", "C:"): "¿El disco tiene errores pendientes?", "Consulta la marca de volumen dañado." => [C("fsutil dirty query {input}")];
    DSK Read a ("Unidad", "C:"): "Analizar fragmentación", "Indica si conviene optimizar." => [C("defrag {input} /A /V")];
    DSK Read a: "¿Está activo TRIM?", "0 significa activo." => [C("fsutil behavior query DisableDeleteNotify")];
    DSK Read a: "Tamaño del almacén de componentes", "Cuánto ocupa WinSxS y si conviene limpiarlo." => [C("DISM /Online /Cleanup-Image /AnalyzeComponentStore")];
    DSK Read: "¿Windows está comprimido?", "Consulta el estado de Compact OS." => [C("compact /compactos:query & exit /b 0")];
    DSK Safe a: "Descomprimir Windows", "Deshace Compact OS." => [C("compact /compactos:never")];
    DSK Read: "Particiones y volúmenes", "Mapa completo del almacenamiento." => [P("Get-Partition | Format-Table DiskNumber,PartitionNumber,DriveLetter,Type,@{n='GB';e={[math]::Round($_.Size/1GB,1)}} -AutoSize | Out-String -Width 160;Get-Volume | Format-Table DriveLetter,FileSystemLabel,FileSystem,HealthStatus,@{n='LibreGB';e={[math]::Round($_.SizeRemaining/1GB,1)}},@{n='TotalGB';e={[math]::Round($_.Size/1GB,1)}} -AutoSize | Out-String -Width 160")];
    DSK Read a: "Medir velocidad del disco C:", "Prueba de lectura y escritura con WinSAT." => [C("winsat disk -drive c")];
    DSK Read a: "Espacio de copias sombra", "Uso de restauración del sistema por unidad." => [C("vssadmin list shadowstorage")];
    DSK Safe a: "Activar hibernación", "Vuelve a crear hiberfil.sys." => [C("powercfg /hibernate on")];
    DSK Care ("Unidad USB", "E:"): "Recuperar archivos ocultos en USB", "Los virus de accesos directos ocultan tus carpetas. Esto las vuelve a mostrar." => [P("$d='{input}'.Trim().Substring(0,1);if($d -eq $env:SystemDrive.Substring(0,1)){throw 'No se puede usar en el disco de Windows.'};if(-not(Test-Path \"${d}:\\\")){throw 'Esa unidad no existe.'};attrib -h -r -s \"${d}:\\*\" /s /d;'Archivos visibles de nuevo.'")];
    // ───────── Red
    NET Safe a r: "Reparar internet por completo", "Limpia DNS, renueva la dirección y restablece Winsock y TCP/IP." => [C("ipconfig /flushdns"), C("ipconfig /release >nul 2>&1 & ipconfig /renew"), C("netsh winsock reset"), C("netsh int ip reset >nul 2>&1 & echo TCP/IP restablecido."), C("netsh winhttp reset proxy")];
    NET Safe: "Vaciar caché DNS", "Soluciona páginas que no cargan tras un cambio de servidor." => [C("ipconfig /flushdns")];
    NET Safe a: "Volver al DNS automático", "Usa el que asigna tu router." => [P("Get-NetAdapter -Physical | Set-DnsClientServerAddress -ResetServerAddresses -EA Stop;Clear-DnsClientCache;'DNS automático.'")];
    NET Safe: "Quitar proxy", "Algunos virus configuran un proxy que corta la navegación." => [P("Set-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings' ProxyEnable 0;Remove-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings' AutoConfigURL -EA 0;'Proxy desactivado.'")];
    NET Read ("Servidor", "1.1.1.1"): "Ping", "Mide respuesta y pérdida de paquetes." => [C("ping -n 10 {input}")];
    NET Read ("Servidor", "1.1.1.1"): "Trazar ruta", "Muestra en qué salto se corta la conexión." => [C("tracert -d {input}")];
    NET Read ("Servidor", "1.1.1.1"): "Pérdida por salto (PathPing)", "Estadística de 5 minutos." => [C("pathping -n {input}")];
    NET Read ("Dominio", "microsoft.com"): "Consultar DNS", "Resuelve un dominio." => [C("nslookup {input}")];
    NET Read ("Servidor:puerto", "microsoft.com:443"): "Probar un puerto", "Comprueba si un puerto TCP responde." => [P("$h,$p='{input}'.Split(':');Test-NetConnection $h -Port $p | Format-List ComputerName,RemoteAddress,RemotePort,TcpTestSucceeded | Out-String")];
    NET Read: "Prueba de velocidad", "Descarga 25 MB desde Cloudflare y calcula tu velocidad." => [P("$t=curl.exe -s -o NUL -m 60 -w '%{speed_download}' 'https://speed.cloudflare.com/__down?bytes=25000000';'Bajada: {0:N1} Mbps' -f ([double]::Parse($t,[Globalization.CultureInfo]::InvariantCulture)*8/1e6)")];
    NET Read: "Configuración IP completa", "Adaptadores, puertas de enlace y DNS." => [C("ipconfig /all")];
    NET Read: "Conexiones activas por programa", "Quién se conecta a internet y a dónde." => [P("Get-NetTCPConnection -State Established,Listen | ForEach-Object { [pscustomobject]@{Programa=(Get-Process -Id $_.OwningProcess -EA SilentlyContinue).Name;Estado=$_.State;Local=\"$($_.LocalAddress):$($_.LocalPort)\";Remoto=\"$($_.RemoteAddress):$($_.RemotePort)\"} } | Sort-Object Estado,Programa | Format-Table -AutoSize | Out-String -Width 200")];
    NET Read: "Equipos en la red local", "Tabla ARP." => [C("arp -a")];
    NET Read: "Tabla de rutas", "Rutas IPv4 e IPv6." => [C("route print")];
    NET Read: "Estado del Wi-Fi", "Señal, canal y velocidad." => [C("netsh wlan show interfaces")];
    NET Read: "Redes Wi-Fi cercanas", "Canales y seguridad de cada red. Ayuda a elegir canal." => [C("netsh wlan show networks mode=bssid")];
    NET Read: "Redes Wi-Fi guardadas", "Perfiles de este equipo." => [C("netsh wlan show profiles")];
    NET Read a ("Nombre de la red", ""): "Ver clave de un Wi-Fi guardado", "Muestra la contraseña de una red a la que ya te conectaste." => [C("netsh wlan show profile name=\"{input}\" key=clear")];
    NET Read a: "Informe detallado de Wi-Fi", "Historial de 3 días en una página web." => [C("netsh wlan show wlanreport"), O("%ProgramData%\\Microsoft\\Windows\\WlanReport\\wlan-report-latest.html")];
    NET Read: "Carpetas compartidas", "Qué expone este equipo a la red." => [C("net share")];
    // ───────── Rendimiento
    PER Safe: "Liberar memoria RAM", "Pide a los programas que suelten memoria inactiva. El efecto es temporal." => [N(free_ram)];
    PER Safe: "Plan de energía: equilibrado", "Recomendado para portátiles." => [C("powercfg /setactive 381b4222-f694-41f0-9685-ff5bb260df2e")];
    PER Read: "Ver planes de energía", "Lista los planes y marca el activo." => [C("powercfg /list")];
    PER Read: "Programas que más memoria usan", "Los 20 primeros." => [P("Get-Process | Group-Object Name | ForEach-Object { [pscustomobject]@{Programa=$_.Name;Procesos=$_.Count;MB=[math]::Round(($_.Group|Measure-Object WorkingSet64 -Sum).Sum/1MB)} } | Sort-Object MB -Descending | Select-Object -First 20 | Format-Table -AutoSize | Out-String")];
    PER Read a: "¿Qué retrasa el arranque?", "Tiempo de los últimos arranques y programas lentos según Windows." => [P("Get-WinEvent -FilterHashtable @{LogName='Microsoft-Windows-Diagnostics-Performance/Operational';Id=100,101,102,103} -MaxEvents 40 -EA Stop | ForEach-Object { $x=([xml]$_.ToXml()).Event.EventData.Data; [pscustomobject]@{Fecha=$_.TimeCreated;Id=$_.Id;Nombre=($x|Where-Object Name -eq 'Name').'#text';Segundos=[math]::Round([double](($x|Where-Object {$_.Name -in 'BootTime','TotalTime'}|Select-Object -First 1).'#text')/1000,1)} } | Format-Table -AutoSize | Out-String -Width 180")];
    PER Read a: "Informe de energía", "Analiza 60 segundos y detecta qué impide ahorrar energía." => [C("powercfg /energy /output \"%PUBLIC%\\colibri_energia.html\" & if exist \"%PUBLIC%\\colibri_energia.html\" exit /b 0"), O("%PUBLIC%\\colibri_energia.html")];
    PER Read: "Informe de batería", "Capacidad real frente a la de fábrica." => [C("powercfg /batteryreport /output \"%PUBLIC%\\colibri_bateria.html\""), O("%PUBLIC%\\colibri_bateria.html")];
    PER Read a: "¿Qué impide suspender la PC?", "Programas que mantienen el equipo despierto." => [C("powercfg /requests")];
    PER Read: "Módulos de memoria instalados", "Ranura, tamaño, velocidad y fabricante." => [P("Get-CimInstance Win32_PhysicalMemory | Format-Table DeviceLocator,@{n='GB';e={$_.Capacity/1GB}},Speed,ConfiguredClockSpeed,Manufacturer,PartNumber -AutoSize | Out-String -Width 160")];
    PER Safe a: "Activar SysMain", "Vuelve al valor de fábrica." => [P("Set-Service SysMain -StartupType Automatic -EA Stop;Start-Service SysMain -EA Stop;'SysMain activo.'")];
    PER Safe a: "Activar indexación de búsqueda", "Vuelve al valor de fábrica." => [P("Set-Service WSearch -StartupType Automatic -EA Stop;Start-Service WSearch -EA Stop;'Indexación activa.'")];
    // ───────── Seguridad
    SEC Read: "Estado de Microsoft Defender", "Motor, firmas y protección en tiempo real." => [P("Get-MpComputerStatus -EA Stop | Format-List AMRunningMode,AntivirusEnabled,RealTimeProtectionEnabled,IsTamperProtected,AntivirusSignatureLastUpdated,AntivirusSignatureVersion,QuickScanEndTime,FullScanEndTime | Out-String")];
    SEC Safe: "Análisis rápido con Defender", "Usa el motor completo de Microsoft." => [P("Start-MpScan -ScanType QuickScan -EA Stop;'Análisis rápido terminado.';Get-MpThreat -EA 0 | Format-Table ThreatName,IsActive | Out-String")];
    SEC Safe a: "Actualizar firmas de Defender", "Descarga directa de Microsoft. Funciona aunque Windows Update esté bloqueado." => [P("$m=\"$env:ProgramFiles\\Windows Defender\\MpCmdRun.exe\";& $m -SignatureUpdate -MMPC;(Get-MpComputerStatus).AntivirusSignatureLastUpdated")];
    SEC Read: "Historial de amenazas", "Lo que Defender ha detectado." => [P("$d=Get-MpThreatDetection -EA Stop | Sort-Object InitialDetectionTime -Descending | Select-Object -First 30;if($d){$d|Format-List InitialDetectionTime,ThreatID,ProcessName,Resources|Out-String}else{'Sin detecciones registradas.'}")];
    SEC Read a: "Exclusiones de Defender", "El malware se añade aquí para esconderse." => [P("Get-MpPreference -EA Stop | Format-List ExclusionPath,ExclusionExtension,ExclusionProcess,ExclusionIpAddress | Out-String")];
    SEC Safe a: "Activar protección en tiempo real", "Enciende Defender si quedó apagado." => [P("Set-MpPreference -DisableRealtimeMonitoring $false -EA Stop;'Protección en tiempo real activada.'")];
    SEC Safe a: "Activar el firewall", "Protege los tres perfiles de red." => [C("netsh advfirewall set allprofiles state on")];
    SEC Read: "Estado del firewall", "Perfiles de dominio, privado y público." => [C("netsh advfirewall show allprofiles state")];
    SEC Read: "Todo lo que arranca con Windows", "Claves de registro y carpetas de inicio." => [P("Get-CimInstance Win32_StartupCommand | Format-List Name,Command,Location,User | Out-String -Width 200")];
    SEC Read: "Tareas programadas ajenas a Windows", "Escondite habitual de adware y mineros." => [P("Get-ScheduledTask | Where-Object {$_.TaskPath -notlike '\\Microsoft\\*'} | ForEach-Object { [pscustomobject]@{Tarea=$_.TaskPath+$_.TaskName;Estado=$_.State;Accion=(($_.Actions|ForEach-Object{\"$($_.Execute) $($_.Arguments)\"}) -join '; ')} } | Format-List | Out-String -Width 220")];
    SEC Read: "Servicios fuera de Windows", "Servicios cuyo programa no está en la carpeta del sistema." => [P("Get-CimInstance Win32_Service | Where-Object {$_.PathName -and $_.PathName -notmatch '\\\\Windows\\\\'} | Sort-Object State | Format-Table Name,State,StartMode,PathName -AutoSize | Out-String -Width 220")];
    SEC Read: "Procesos sin firma digital", "Programas en ejecución que no están firmados. No siempre son malos." => [P("$p=Get-Process | Where-Object Path | Select-Object -ExpandProperty Path -Unique;$r=$p | Get-AuthenticodeSignature | Where-Object Status -ne 'Valid' | Select-Object Status,Path;if($r){$r|Format-Table -AutoSize|Out-String -Width 220}else{'Todos los procesos visibles están firmados.'}")];
    SEC Read: "Administradores del equipo", "Quién tiene control total." => [P("Get-LocalGroupMember -SID S-1-5-32-544 -EA Stop | Format-Table Name,ObjectClass,PrincipalSource -AutoSize | Out-String")];
    SEC Read a: "Inicios de sesión fallidos", "Intentos de los últimos 7 días." => [P("$e=Get-WinEvent -FilterHashtable @{LogName='Security';Id=4625;StartTime=(Get-Date).AddDays(-7)} -MaxEvents 50 -EA SilentlyContinue;if($e){$e|ForEach-Object{[pscustomobject]@{Fecha=$_.TimeCreated;Usuario=$_.Properties[5].Value;Origen=$_.Properties[19].Value}}|Format-Table -AutoSize|Out-String}else{'Ningún intento fallido.'};$global:LASTEXITCODE=0")];
    SEC Read a: "Arranque seguro, TPM y BitLocker", "Protección de hardware y cifrado." => [P("try{\"Arranque seguro: $(Confirm-SecureBootUEFI -EA Stop)\"}catch{'Arranque seguro: no compatible'};Get-Tpm | Format-List TpmPresent,TpmReady,TpmEnabled | Out-String;manage-bde -status")];
    SEC Care a: "Cerrar Escritorio remoto", "Nadie podrá conectarse por RDP." => [P("Set-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Terminal Server' fDenyTSConnections 1 -EA Stop;'Escritorio remoto cerrado.'")];
    // ───────── Controladores
    DRV Read: "Dispositivos con problemas", "Hardware sin controlador o con error." => [P("$d=Get-PnpDevice -PresentOnly -EA SilentlyContinue | Where-Object Status -ne 'OK';if($d){$d|Format-Table Status,Class,FriendlyName,InstanceId -AutoSize|Out-String -Width 200}else{'Todos los dispositivos funcionan bien.'};$global:LASTEXITCODE=0")];
    DRV Read: "Controladores de terceros", "Versión, fecha y fabricante." => [C("pnputil /enum-drivers")];
    DRV Care a: "Instalar controladores respaldados", "Instala todo lo que haya en C:\\Colibri_Drivers." => [C("pnputil /add-driver \"%SystemDrive%\\Colibri_Drivers\\*.inf\" /subdirs /install")];
    DRV Read: "Controladores cargados y su firma", "Lista completa del núcleo." => [C("driverquery /si")];
    DRV Read: "Tarjeta gráfica y controlador", "Modelo, versión, fecha y resolución." => [P("Get-CimInstance Win32_VideoController | Format-List Name,DriverVersion,DriverDate,VideoModeDescription,Status | Out-String")];
    // ───────── Información
    INF Read: "Ficha completa del equipo", "Sistema, placa, procesador, memoria y actualizaciones." => [C("systeminfo")];
    INF Read: "Hardware resumido", "Procesador, placa, BIOS, gráficos y discos." => [P("$c=Get-CimInstance Win32_Processor|Select-Object -First 1;$b=Get-CimInstance Win32_BaseBoard;$i=Get-CimInstance Win32_BIOS;$s=Get-CimInstance Win32_ComputerSystem;[pscustomobject]@{Equipo=\"$($s.Manufacturer) $($s.Model)\";Procesador=$c.Name;Nucleos=\"$($c.NumberOfCores)/$($c.NumberOfLogicalProcessors)\";Placa=\"$($b.Manufacturer) $($b.Product)\";BIOS=\"$($i.SMBIOSBIOSVersion) ($($i.ReleaseDate.ToString('yyyy-MM-dd')))\";Serie=$i.SerialNumber;RAM_GB=[math]::Round($s.TotalPhysicalMemory/1GB,1);Graficos=((Get-CimInstance Win32_VideoController).Name -join ', ');Discos=((Get-CimInstance Win32_DiskDrive).Model -join ', ')}|Format-List|Out-String -Width 200")];
    INF Read: "Errores graves de la última semana", "Eventos críticos y de error del sistema." => [P("$e=Get-WinEvent -FilterHashtable @{LogName='System';Level=1,2;StartTime=(Get-Date).AddDays(-7)} -MaxEvents 60 -EA SilentlyContinue;if($e){$e|Group-Object ProviderName,Id|Sort-Object Count -Descending|ForEach-Object{\"[$($_.Count)x] $($_.Name)  último: $($_.Group[0].TimeCreated)\";'     '+(($_.Group[0].Message -split \"`n\")[0])}}else{'Sin errores graves.'};$global:LASTEXITCODE=0")];
    INF Read: "Historial de pantallazos azules", "Código de cada fallo y apagados inesperados." => [P("$e=Get-WinEvent -FilterHashtable @{LogName='System';Id=41,1001,6008} -MaxEvents 30 -EA SilentlyContinue | Where-Object {$_.ProviderName -match 'Kernel-Power|BugCheck|WER-SystemErrorReporting|EventLog'};if($e){$e|ForEach-Object{\"$($_.TimeCreated)  $(($_.Message -split \"`n\")[0])\"}}else{'No hay pantallazos ni apagados inesperados.'};$global:LASTEXITCODE=0")];
    INF Read: "Estado de activación", "Vencimiento y canal de la licencia." => [C("cscript //nologo %SystemRoot%\\System32\\slmgr.vbs /xpr"), C("cscript //nologo %SystemRoot%\\System32\\slmgr.vbs /dli")];
    INF Read a: "Clave de Windows guardada en la placa", "Clave OEM de fábrica, si existe." => [P("$k=(Get-CimInstance SoftwareLicensingService).OA3xOriginalProductKey;if($k){$k}else{'Esta placa no guarda una clave OEM.'}")];
    INF Read: "Actualizaciones instaladas", "Parches y fecha." => [P("Get-HotFix | Sort-Object InstalledOn -Descending -EA SilentlyContinue | Format-Table HotFixID,Description,InstalledOn -AutoSize | Out-String")];
    INF Read: "Tiempo encendido", "Desde el último arranque." => [P("$b=(Get-CimInstance Win32_OperatingSystem).LastBootUpTime;$t=(Get-Date)-$b;\"Encendido desde $b ($($t.Days) días, $($t.Hours) horas)\"")];
    INF Read: "Directivas aplicadas", "Qué políticas controlan este equipo." => [C("gpresult /r /scope user")];
    INF Read: "Variables de entorno", "Rutas y configuración del usuario." => [C("set")];
    INF Read: "Temperatura de la placa", "Depende del fabricante. Muchos equipos no la publican." => [P("$t=Get-CimInstance -Namespace root/cimv2 -ClassName Win32_PerfFormattedData_Counters_ThermalZoneInformation -EA SilentlyContinue;if($t){$t|ForEach-Object{\"$($_.Name): $($_.Temperature-273) °C\"}}else{'Tu placa no publica este dato.'};$global:LASTEXITCODE=0")];
    INF Read: "Monitor de confiabilidad", "Línea de tiempo de fallos y cambios." => [O("perfmon.exe|/rel")];
    INF Read: "Información del sistema", "Abre MSInfo32." => [O("msinfo32.exe")];
    INF Read: "Diagnóstico DirectX", "Abre DxDiag." => [O("dxdiag.exe")];
    // ───────── Programas
    SOF Read: "Buscar programas desactualizados", "Consulta con winget." => [C("winget upgrade --include-unknown --accept-source-agreements --disable-interactivity")];
    SOF Read: "Lista de programas instalados", "Inventario completo." => [C("winget list --accept-source-agreements --disable-interactivity")];
    SOF Read a: "Características de Windows activas", "Lista los componentes opcionales." => [P("Get-WindowsOptionalFeature -Online | Where-Object State -eq 'Enabled' | Sort-Object FeatureName | Format-Table FeatureName,State -AutoSize | Out-String")];
    // ───────── Usuarios y arranque
    USR Read: "Cuentas del equipo", "Estado y último acceso." => [P("Get-LocalUser | Format-Table Name,Enabled,LastLogon,PasswordRequired,Description -AutoSize | Out-String -Width 180")];
    USR Read: "Permisos de mi sesión", "Grupos y privilegios." => [C("whoami /all")];
    USR Safe a: "Desactivar cuenta Administrador", "Recomendado cuando no la uses." => [P("Get-LocalUser | Where-Object {$_.SID -like '*-500'} | Disable-LocalUser -EA Stop;'Cuenta desactivada.'")];
    USR Read a: "Configuración de arranque (BCD)", "Entradas del cargador." => [C("bcdedit /enum all")];
    USR Safe a r: "Salir del modo seguro", "El próximo arranque será normal." => [C("bcdedit /deletevalue {current} safeboot")];
    USR Safe: "Cancelar reinicio pendiente", "Detiene un apagado programado." => [C("shutdown /a")];
    // ───────── Consolas
    WIN Safe: "Administrador de tareas", "Taskmgr" => [O("taskmgr.exe")];
    WIN Safe: "Administrador de dispositivos", "devmgmt.msc" => [O("devmgmt.msc")];
    WIN Safe: "Administración de discos", "diskmgmt.msc" => [O("diskmgmt.msc")];
    WIN Safe: "Servicios", "services.msc" => [O("services.msc")];
    WIN Safe: "Visor de eventos", "eventvwr.msc" => [O("eventvwr.msc")];
    WIN Safe: "Editor del registro", "regedit" => [O("regedit.exe")];
    WIN Safe: "Configuración del sistema", "msconfig" => [O("msconfig.exe")];
    WIN Safe: "Programador de tareas", "taskschd.msc" => [O("taskschd.msc")];
    WIN Safe: "Administración de equipos", "compmgmt.msc" => [O("compmgmt.msc")];
    WIN Safe: "Monitor de recursos", "resmon" => [O("resmon.exe")];
    WIN Safe: "Monitor de rendimiento", "perfmon" => [O("perfmon.exe")];
    WIN Safe: "Directivas de grupo", "gpedit.msc, no incluido en Home" => [O("gpedit.msc")];
    WIN Safe: "Directiva de seguridad", "secpol.msc, no incluido en Home" => [O("secpol.msc")];
    WIN Safe: "Usuarios y grupos locales", "lusrmgr.msc, no incluido en Home" => [O("lusrmgr.msc")];
    WIN Safe: "Firewall avanzado", "wf.msc" => [O("wf.msc")];
    WIN Safe: "Certificados", "certlm.msc" => [O("certlm.msc")];
    WIN Safe: "Conexiones de red", "ncpa.cpl" => [O("ncpa.cpl")];
    WIN Safe: "Programas y características", "appwiz.cpl" => [O("appwiz.cpl")];
    WIN Safe: "Propiedades del sistema", "sysdm.cpl" => [O("sysdm.cpl")];
    WIN Safe: "Protección del sistema", "Puntos de restauración" => [O("SystemPropertiesProtection.exe")];
    WIN Safe: "Características opcionales", "optionalfeatures" => [O("optionalfeatures.exe")];
    WIN Safe: "Panel de control", "control" => [O("control.exe")];
    WIN Safe: "Todas las tareas (modo Dios)", "Más de 200 accesos en una carpeta" => [O("explorer.exe|shell:::{ED7BA470-8E54-465E-825C-99712043E01C}")];
    WIN Safe: "Carpeta de inicio", "shell:startup" => [O("explorer.exe|shell:startup")];
    WIN Safe: "Conexión a Escritorio remoto", "mstsc" => [O("mstsc.exe")];
    WIN Safe: "Asistencia rápida", "Ayuda a distancia de Microsoft" => [O("ms-quick-assist:")];
    WIN Safe: "Solucionadores de problemas", "Configuración de Windows" => [O("ms-settings:troubleshoot")];
    WIN Safe: "Almacenamiento", "Configuración de Windows" => [O("ms-settings:storagesense")];
    WIN Safe: "Seguridad de Windows", "Centro de Defender" => [O("windowsdefender:")];
    WIN Safe: "Símbolo del sistema", "cmd" => [O("cmd.exe")];
    WIN Safe: "PowerShell", "powershell" => [O("WindowsPowerShell\\v1.0\\powershell.exe")];
};

/// Accesos de la pantalla «Reparar», en lenguaje cotidiano: (problema, tarea)
pub const EASY: &[(&str, &str)] = &[
    ("No tengo internet", "Reparar internet por completo"),
    ("No se escucha nada", "Arreglar el sonido"),
    ("La impresora no imprime", "Destrabar la impresora"),
    ("Windows falla o se cierra", "Reparación completa de Windows"),
    ("Los iconos se ven mal", "Arreglar iconos y miniaturas"),
    ("La barra de tareas no responde", "Reiniciar el Explorador"),
    ("El menú Inicio no abre", "Reparar menú Inicio y búsqueda"),
    ("El Bluetooth no conecta", "Arreglar Bluetooth"),
    ("La hora está mal", "Sincronizar fecha y hora"),
    ("No encuentro mis archivos", "Reconstruir el índice de búsqueda"),
    ("La Tienda no funciona", "Reparar la Microsoft Store"),
    ("Las apps de Windows no abren", "Volver a registrar apps de Windows"),
    ("Mi USB muestra accesos directos", "Recuperar archivos ocultos en USB"),
    ("El disco hace cosas raras", "Reparar disco al reiniciar"),
    ("Las letras se ven cortadas", "Reconstruir caché de fuentes"),
    ("Quiero volver atrás", "Volver a un punto anterior"),
];
/// Lo incluido en Community más lo que aporte Enterprise, si está presente
pub fn all() -> impl Iterator<Item = &'static Task> + Clone {
    TASKS.iter().chain(crate::ext::tasks())
}
pub fn by_name(n: &str) -> &'static Task {
    all().find(|t| t.name == n).unwrap_or_else(|| panic!("tarea inexistente: {n}"))
}

/// Solo caracteres sin significado para cmd o PowerShell.
pub fn valid_input(s: &str) -> bool {
    !s.trim().is_empty() && s.len() < 200 && s.chars().all(|c| c.is_alphanumeric() || " .:-_\\/".contains(c))
}

impl Task {
    /// Incluida en Community
    pub fn free(&self) -> bool {
        !crate::ext::tasks().iter().any(|t| std::ptr::eq(t, self))
    }
    pub fn build(&self, input: &str) -> Vec<Step> {
        self.steps
            .iter()
            .map(|s| match *s {
                C(c) => Step::Cmd(c.replace("{input}", input.trim())),
                P(c) => Step::Ps(c.replace("{input}", input.trim())),
                O(c) => Step::Open(expand_env(c)),
                N(f) => Step::Native(Box::new(f)),
            })
            .collect()
    }
    pub fn source(&self) -> String {
        let v: Vec<&str> = self
            .steps
            .iter()
            .map(|s| match s {
                C(c) | P(c) | O(c) => *c,
                N(_) => "Función interna de Colibrí",
            })
            .collect();
        v.join("\n")
    }
}
fn expand_env(s: &str) -> String {
    let mut o = s.to_string();
    for v in ["ProgramData", "PUBLIC", "SystemRoot"] {
        if let Some(p) = crate::sys::env_dir(v) {
            o = o.replace(&format!("%{v}%"), &p.to_string_lossy());
        }
    }
    o
}

pub fn free_ram(j: &Job) -> Result<(), String> {
    let (n, b) = crate::sys::trim_memory();
    j.log(Kind::Good, format!("{n} procesos ajustados. Memoria recuperada: {}", crate::sys::human(b)));
    Ok(())
}
/// Crea un punto de restauración y confirma que Windows lo guardó de verdad.
pub fn restore_point(j: &Job) -> Result<(), String> {
    j.log(Kind::Out, "Creando punto de restauración…");
    let r = crate::engine::ps_output("$ErrorActionPreference='Stop';Enable-ComputerRestore -Drive \"$env:SystemDrive\\\";$k='HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\SystemRestore';$p='SystemRestorePointCreationFrequency';$o=(Get-ItemProperty $k -Name $p -EA 0).$p;Set-ItemProperty $k $p 0 -Type DWord;$a=(Get-ComputerRestorePoint|Measure-Object SequenceNumber -Maximum).Maximum;try{Checkpoint-Computer -Description 'Colibri' -RestorePointType MODIFY_SETTINGS}finally{if($null -eq $o){Remove-ItemProperty $k $p}else{Set-ItemProperty $k $p $o}};$b=(Get-ComputerRestorePoint|Measure-Object SequenceNumber -Maximum).Maximum;if($b -gt $a){'ok'}else{throw 'Windows no guardó el punto'}");
    match r {
        Ok(_) => {
            j.log(Kind::Good, "Punto de restauración creado.");
            Ok(())
        }
        Err(e) => Err(format!("No se pudo crear el punto de restauración: {}", e.lines().next().unwrap_or(""))),
    }
}

#[cfg(any(test, feature = "pruebas"))]
pub fn check_ps(s: &str) {
    check_many(&[s.to_string()]);
}
#[cfg(any(test, feature = "pruebas"))]
pub fn check_many(v: &[String]) {
    let f = std::env::temp_dir().join(format!("colibri_ps_{:?}.json", std::thread::current().id()));
    std::fs::write(&f, serde_json::to_string(v).unwrap()).unwrap();
    let r = crate::engine::ps_output(&format!(
        "$l=[IO.File]::ReadAllText('{}')|ConvertFrom-Json;foreach($s in $l){{$e=$null;$null=[Management.Automation.Language.Parser]::ParseInput($s,[ref]$null,[ref]$e);if($e){{\"$($e[0].Message) >> $s\"}}}}",
        f.display()
    ))
    .unwrap();
    let _ = std::fs::remove_file(f);
    assert!(r.trim().is_empty(), "{r}");
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn catalogo_coherente() {
        let mut n: Vec<_> = TASKS.iter().map(|t| t.name).collect();
        n.sort();
        let total = n.len();
        n.dedup();
        assert_eq!(n.len(), total, "nombres repetidos");
        println!("{total} herramientas");
        for t in TASKS {
            assert!(CATS.contains(&t.cat));
            assert_eq!(t.input.is_some(), t.source().contains("{input}"), "{}", t.name);
            // lo que reinicia o es destructivo nunca se ejecuta sin preguntar
            if t.source().contains("shutdown /r") || t.source().contains("Disabled") && t.source().contains("Set-Service") {
                assert!(matches!(t.risk, Care | High), "{}", t.name);
            }
        }
        EASY.iter().for_each(|e| {
            by_name(e.1);
        });
    }
    #[test]
    fn powershell_valido() {
        let v: Vec<String> = TASKS
            .iter()
            .flat_map(|t| t.build("x"))
            .filter_map(|s| if let Step::Ps(p) = s { Some(p) } else { None })
            .collect();
        assert!(v.len() > 50);
        check_many(&v);
    }
    #[test]
    fn entrada_segura() {
        for ok in ["1.1.1.1", "C:", "microsoft.com:443", "D:\\sources\\install.wim", "Mi Casa"] {
            assert!(valid_input(ok));
        }
        for bad in ["", "a & calc", "x\"|y", "$(calc)", "a;b", "`a", "%PATH%", "a'b", "a>b"] {
            assert!(!valid_input(bad), "{bad}");
        }
    }
    #[test]
    fn usb_nunca_toca_el_disco_de_windows() {
        let j = Job::new("t", false);
        crate::engine::run_job(&j, by_name("Recuperar archivos ocultos en USB").build("C:"));
        assert_eq!(j.state(), crate::engine::State::Warn);
        assert!(j.lines.lock().unwrap().iter().any(|l| l.0 == Kind::Error && l.1.contains("disco de Windows")));
    }
    /// cargo test -- --ignored : ejecuta de verdad las consultas de solo lectura
    #[test]
    #[ignore]
    fn consultas_reales() {
        let skip = ["PathPing", "Trazar", "batería", "desactualizados", "Lista de programas"];
        let l: Vec<&Task> = TASKS
            .iter()
            .filter(|t| t.risk == Read && !t.admin && !t.steps.iter().any(|s| matches!(s, O(_))) && !skip.iter().any(|k| t.name.contains(k)))
            .collect();
        std::thread::scope(|sc| {
            for part in l.chunks(l.len().div_ceil(4)) {
                sc.spawn(move || {
                    for t in part {
                        let j = Job::new(t.name, false);
                        crate::engine::run_job(&j, t.build(t.input.map(|i| i.1).unwrap_or("")));
                        let ls = j.lines.lock().unwrap();
                        let errs: Vec<_> = ls.iter().filter(|l| l.0 == Kind::Error).map(|l| l.1.clone()).take(3).collect();
                        println!("{:?} {:.1}s {} ({} líneas) {errs:?}", j.state(), j.seconds(), t.name, ls.len());
                    }
                });
            }
        });
    }
}
