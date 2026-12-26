# Cómo contribuir

Gracias por ayudar a mejorar Colibrí. Se agradecen reportes de errores, traducciones, nuevas herramientas y
correcciones a las tablas de compatibilidad de `src/hw.rs`.

## Antes de enviar un cambio

1. Abre una incidencia si el cambio es grande, para acordarlo primero.
2. Ejecuta `cargo test`. No debe haber fallos ni advertencias.
3. Si agregas un comando a `src/catalog.rs`, asígnale su nivel de riesgo real y pruébalo en una máquina virtual.
4. Todo ajuste del sistema debe poder revertirse: usa `src/reg.rs`, que guarda el valor original.
5. Si cambias dependencias, ejecuta `python herramientas/licencias.py` para actualizar `TERCEROS.txt`.

No se aceptan activadores, claves ni copias de software de terceros. Tampoco cambios que envíen datos del usuario, desactiven otro antivirus o descarguen ejecutables sin verificar.

## Qué hay en este repositorio

Aquí está Community completo: la aplicación, la pantalla de planes y todo lo necesario para deshacer cambios.
Las funciones de Enterprise se mantienen en otro proyecto y se conectan mediante `src/ext.rs`.
Al compilar este código obtienes Community. La versión oficial, con ambas ediciones, se descarga desde
[Releases](https://github.com/chemo94/colibr-_mantenimientopc/releases).

Una herramienta que solo consulta, protege la PC o deshace un cambio siempre pertenece a Community.

## Licencia de tu contribución

Colibrí tiene licencia doble, así que JSoft Solutions necesita permiso para incluir tu código en ambas.
Al enviar una contribución declaras que:

- Es tuya o tienes derecho a aportarla.
- Conservas tus derechos de autor sobre ella.
- Concedes a JSoft Solutions una licencia mundial, perpetua, irrevocable, no exclusiva y gratuita para usarla,
  modificarla, distribuirla y sublicenciarla con cualquier licencia, incluida la comercial.
- Se publica también con la licencia no comercial del proyecto.

Confírmalo firmando cada commit con `git commit -s`.
