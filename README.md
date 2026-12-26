# Colibrí Mantenimiento PC

Herramientas de JSoft Solutions para diagnosticar, limpiar y reparar equipos con Windows 10 y 11 de 64 bits.

<!-- descargas:inicio -->
[![Descargar instalador para Windows](https://img.shields.io/badge/Descargar-Instalador-087A55?style=for-the-badge)](https://github.com/chemo94/colibr-_mantenimientopc/releases/download/v1.0.0-beta.7/Colibri-Beta-Instalador.exe)
[![Descargar versión portable para Windows](https://img.shields.io/badge/Descargar-Versi%C3%B3n_portable-145DA0?style=for-the-badge)](https://github.com/chemo94/colibr-_mantenimientopc/releases/download/v1.0.0-beta.7/Colibri.exe)

**Versión 1.0.0-beta.7** · [Notas de la versión](https://github.com/chemo94/colibr-_mantenimientopc/releases/tag/v1.0.0-beta.7) · [Compilar desde el código](#compilar) · [Licencia](LICENSE.md)

<!-- descargas:fin -->

![Pantalla de inicio](assets/captura.png)

> **Código público, gratis para la comunidad.** Community incluye las funciones esenciales sin costo para uso personal, educativo y no comercial.
> Las empresas y los técnicos que cobran por su servicio necesitan una [licencia comercial](LICENCIA-COMERCIAL.md).
> Solicítala por [correo](mailto:jsoftsolutions2019@gmail.com) o [WhatsApp](https://wa.me/51910498507).
>
> *Source-available, free for noncommercial use (PolyForm Noncommercial 1.0.0). Companies need a commercial license.*

## Instalar

Usa **Descargar instalador** para instalar o actualizar Colibrí. Elige **Descargar versión portable** para ejecutarlo sin instalarlo.
El instalador requiere permisos de administrador. Para explorar la aplicación sin elevar permisos, ejecuta `Colibri.exe --limitado`.

`Colibri-Beta-Instalador.exe` instala en `Archivos de programa\JSoft\Colibri`, crea los accesos directos y deja a
Colibrí junto al reloj desde que enciende la PC. Volver a ejecutarlo actualiza la versión instalada.

| Uso | Comando |
|---|---|
| Instalación silenciosa | `Colibri-Beta-Instalador.exe /S` |
| Desinstalar | Configuración > Aplicaciones, o `Colibri.exe --desinstalar` (`--silencio` para no preguntar) |

Al desinstalar se restaura Windows Update si estaba bloqueado. Los ajustes y la cuarentena se conservan.

`Colibri.exe` también funciona suelto, sin instalar. En ese caso no puede iniciarse con Windows.

## Funciones

### Mi PC

Memoria instalada y ranuras libres, velocidad actual y admitida, máximo de la placa, procesador, zócalo y procesadores
compatibles, BIOS, discos, gráficos y ranuras de expansión, con consejos de mejora. La ficha se puede copiar o guardar.

Lo marcado como «Referencia» sale de una tabla propia (`src/hw.rs`) por chipset y generación; no se lee del equipo.
Hay que confirmarlo en la web del fabricante de la placa antes de comprar.

### Residente junto al reloj

Es un proceso aparte, sin ventana, que mantiene el escudo activo al cerrar el programa. Avisa si detecta algo o
si conectas un USB. Clic: abrir. Clic derecho: análisis rápido, escudo y salir.
Arranca con la tarea programada `ColibriInicio`, con permisos y sin mostrar el aviso de Windows en cada inicio.

### Pantallas

| Pantalla | Qué hace |
|---|---|
| Inicio | Nota de salud (0 a 100) con sus motivos, medidores en vivo y el botón **Dar mantenimiento** |
| Limpiar | 12 categorías de archivos innecesarios y buscador de archivos gigantes |
| Acelerar | Ajustes reversibles de rendimiento, privacidad, escritorio y seguridad, y programas de inicio |
| Antivirus | Análisis rápido, completo, por carpeta o USB, cuarentena y escudo en tiempo real |
| Reparar | 16 problemas comunes explicados en lenguaje cotidiano |
| Programas y Office | Desinstalador, actualización con winget, retiro de apps de fábrica y Office |
| Windows Update | Bloqueo en cinco capas, con comprobación del estado real y restauración |
| Modo técnico | Catálogo de herramientas con sus comandos, gestión de procesos, consola e historial |

## Ediciones

| | Community | Enterprise |
|---|---|---|
| Uso | Personal, educativo y no comercial | Empresas y servicio técnico cobrado |
| Precio | Gratis | US$ 5 al mes o US$ 60 al año, por una licencia para 1 equipo |
| Mantenimiento, limpieza, ajustes y programas de inicio | Sí | Sí |
| Antivirus, cuarentena y escudo | Sí | Sí, y además importa firmas |
| Las 16 reparaciones comunes | Sí | Sí |
| Mi PC y desinstalador | Sí | Sí |
| Modo técnico | Consultas, consolas de Windows y opciones para deshacer cambios | Todas las herramientas y la consola |
| Bloqueo de Windows Update | Solo quitarlo | Sí |
| Office | Ver el estado y desinstalar | Descargar, instalar, activar y reparar |
| Actualizar todos los programas | No | Sí |
| Cuenta e internet | No hacen falta | Correo, y conexión al menos cada 30 días |

El Inicio muestra siempre qué edición tienes. Si Enterprise vence, lo que ya aplicaste se conserva y puedes deshacerlo en Community.

Para pasar a Enterprise, pulsa **Community · Pasar a Enterprise** al pie del menú. Allí entras con un código que llega a
tu correo, envías la solicitud, ves el estado del pago y activas la PC. Antes de activar se muestra qué datos se envían.
Más detalles en [LICENCIA-COMERCIAL.md](LICENCIA-COMERCIAL.md).

## Office

Descarga Microsoft 365, Office 2024 u Office LTSC 2024 con la herramienta oficial de implementación, desde los
servidores de Microsoft y comprobando su firma. Puede instalar directamente o dejar una carpeta y una ISO para
instalar sin internet. También repara o quita Office, y gestiona claves propias y el servidor KMS de una organización.

**Hace falta una licencia válida.** Colibrí no incluye claves ni activadores, y no se aceptan contribuciones que los
agreguen. Las claves no se guardan en el historial, la carpeta ni la ISO. Sin licencia, ofrece instalar LibreOffice.

## Bloqueo de Windows Update

1. Deshabilita `wuauserv`, `UsoSvc` y `WaaSMedicSvc` (este último es el que reactiva a los demás).
2. Aplica directivas de grupo que impiden buscar actualizaciones y desvían el servidor a `127.0.0.1`.
3. Lleva la pausa de actualizaciones al año 2099.
4. Crea una regla de firewall que corta la salida del servicio.
5. Registra la tarea `ColibriGuardiaWU` (SYSTEM), que repone el bloqueo al arrancar y cada 2 horas.

Los valores originales se guardan en `HKLM\SOFTWARE\Colibri` y **Desbloquear** los devuelve.
El bloqueo impide recibir parches de seguridad. Mantén Windows Update activo salvo que necesites pausarlo temporalmente.
Con el bloqueo activo pueden fallar la Microsoft Store y `DISM /RestoreHealth`.

**En la versión portable, quita el bloqueo antes de borrar el `.exe`.** La tarea y las directivas viven en Windows. El desinstalador lo hace solo.

## Alcance del antivirus

Combina tres fuentes: el motor instalado en Windows mediante AMSI (normalmente Defender), huellas SHA-256
importables y heurística propia (doble extensión, suplantación de procesos de Windows, scripts ofuscados,
código cifrado, `autorun.inf`). No tiene protección a nivel de núcleo ni laboratorio de firmas propio:
**complementa a Defender, no lo sustituye.** El escudo vigila Descargas, Escritorio, Temporales e Inicio mientras el residente está activo.

## Compilar

En Windows x64 necesitas Git, Rust estable con Cargo para `x86_64-pc-windows-msvc` y las herramientas
de compilación de Visual Studio con **Desarrollo para el escritorio con C++** y el SDK de Windows.
Desde PowerShell, ejecuta lo siguiente.

```powershell
git clone https://github.com/chemo94/colibr-_mantenimientopc.git colibri
cd colibri
cargo test --locked
.\construir.ps1
```

El script genera `dist\Colibri-Comunidad.exe` y muestra su suma SHA-256.

**Este repositorio contiene Community.** Las funciones de Enterprise no están aquí: vienen en la versión oficial de
[Releases](https://github.com/chemo94/colibr-_mantenimientopc/releases), que incluye ambas ediciones en un solo programa
y habilita Enterprise al activar una licencia. El punto de conexión es [`src/ext.rs`](src/ext.rs).

Las pruebas opcionales de `cargo test --locked -- --ignored` ejecutan consultas del sistema,
y analizan archivos de programas instalados.

Opciones: `--limitado` abre sin pedir permisos; `--wgpu` usa DirectX en vez de OpenGL (se activa solo si OpenGL falla).

## Datos del programa

`%LOCALAPPDATA%\Colibri` guarda ajustes, historial, firmas importadas, cuarentena y la sesión de la cuenta, cifrada.
La licencia Enterprise se guarda en `HKLM\SOFTWARE\Colibri` y vale para todos los usuarios de la PC.

## Comunidad y licencia

- [LICENSE.md](LICENSE.md): qué puedes hacer gratis y cuándo hace falta licencia.
- [LICENCIA-COMERCIAL.md](LICENCIA-COMERCIAL.md): cómo pedirla para una empresa.
- [CONTRIBUTING.md](CONTRIBUTING.md): cómo aportar código, ideas o correcciones.
- [SECURITY.md](SECURITY.md): cómo avisar de una vulnerabilidad.
- [TERCEROS.txt](TERCEROS.txt): componentes usados y sus licencias.

El código está disponible para consulta. La licencia gratuita se limita al uso no comercial.
