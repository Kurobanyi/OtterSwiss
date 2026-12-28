# Hallazgos de la auditoría (24/11/2026)

Índice corto de lo que **no está resuelto**. Causa, evidencia y cierre de cada hallazgo (también los resueltos) viven en
`docs/BUGS-detalle.md`, con ancla `#id` en minúscula. Origen: auditoría estática completa del 24/11/2026 (v3.5.1, `11cb659`),
sin compilar ni ejecutar. Agentes para repetirla: `.claude/agents/security-auditor.md`, `code-auditor.md`, `design-challenger.md`.

## Cómo leer

- **IDs**: `B-` bug · `M-` mejora · `SEC-` seguridad · `SYS-` cambio al sistema y rollback · `ERR-` manejo de errores y procesos ·
  `CON-` concurrencia · `ARQ-` arquitectura · `UI-` interfaz · `UX-` diseño y producto · `TST-` pruebas. Correlativos por prefijo,
  sin reutilizar.
- **Severidad** (bugs): Crítica · Alta · Media · Baja. **Prioridad** (mejoras): P1 antes de la próxima release · P2 siguiente versión · P3 pulido.
- **Estado**: Pendiente · Parcial · Pendiente de decisión · Aceptado · Diferido · Resuelto. Sin evidencia no se cierra.
- Un hallazgo nuevo se documenta en el detalle antes de arreglarlo. Al cerrarlo se actualiza su estado allí y los conteos de abajo;
  deja de aparecer en este índice.

## Resumen

Estado al 26/11/2026, rama `auditoria/buenas-practicas`: `cargo test` (99 unitarios y 4 de integración, más 3 ignorados y 8 de VM) y
`clippy --all-targets -- -D warnings` en verde en Windows. La interfaz se recorrió sin elevación en tema oscuro y claro, en español e
inglés, el 25/11 y de nuevo el 26/11 con las vistas ya partidas, el aviso «Modo estándar» y la ventana al ancho mínimo (`UI-23`). **Acciones que cambian el sistema probadas como
administrador** en Windows Sandbox con `tests/vm_sistema.rs` (`cargo test --release --test vm_sistema -- --ignored --nocapture
--test-threads=1`, solo en una máquina desechable): optimizar y revertir, Debloater (registro) y revertir, DNS IPv4/IPv6, limpiador con
junction trampa, comprimir y extraer, desinstalar y purgar una app falsa, revertir todo y `--rollback`: 0 fallos. El 26/11 se repitió en una
VM de Hyper-V (Windows 11 Enterprise 25H2): 7 de 7, con una app Appx real quitada (`ERR-26`), y la tienda con winget real (`paso_8_tienda`: instalar por equipo y por usuario, cancelar, quitar; `ERR-27`). Sin probar: drivers de fabricante, proxy de máquina y la ventana en tamaño chico.

| Tipo | Total | Abiertos o parciales | Diferidos | Pendientes de decisión | Resueltos |
|---|---|---|---|---|---|
| Seguridad (`SEC-`) | 37 | 0 | 0 | 0 | 37 |
| Sistema y rollback (`SYS-`) | 28 | 0 | 0 | 0 | 28 |
| Errores y procesos (`ERR-`) | 34 | 2 | 0 | 0 | 32 |
| Concurrencia (`CON-`) | 4 | 0 | 0 | 0 | 4 |
| Arquitectura (`ARQ-`) | 5 | 0 | 0 | 0 | 5 |
| Interfaz (`UI-`) | 33 | 0 | 0 | 0 | 33 |
| Diseño y producto (`UX-`) | 4 | 0 | 0 | 0 | 4 |
| Pruebas (`TST-`) | 3 | 0 | 0 | 0 | 3 |
| **Total** | **148** | **2** | **0** | **0** | **146** |

La auditoría del código de v4.2.0 (25/11, al final de `docs/BUGS-detalle.md`) abrió 28; todos están resueltos: `ERR-24` se cerró probando la tienda en la VM y `ERR-25` (Intel) quitando esa fuente.

Las mejoras de arquitectura, código limpio, temas, i18n y herramientas (auditoría de buenas prácticas del 24/11) viven en
`docs/PRACTICAS.md`; aquí solo quedan los defectos que esa auditoría encontró.

## Abiertos

| ID | Título | Afecta | Sev. | Estado |
|---|---|---|---|---|
| [`UI-11`](BUGS-detalle.md#ui-11) | Textos de core sin traducir y mezcla de idiomas | Usuario | Media | Resuelto |
| [`ERR-34`](BUGS-detalle.md#err-34) | Cierre al inicializar FSR Vulkan en RX 7600 | Prueba real | Alta | Parcial |
| [`ERR-33`](BUGS-detalle.md#err-33) | FSR 1.0 no sostiene 1080p60 en RX 7600 | Usuario | Media | Parcial |
| [`UI-26`](BUGS-detalle.md#ui-26) | Controles multimedia del reproductor no reaparecen al mover el mouse en pantalla completa / maximizado | Usuario | Media | Resuelto |

## Diferidos y pendientes de decisión

Ninguno. Los cuatro que quedaban (`SEC-17`, `SYS-24`, `UX-02` y `UX-03`) se resolvieron el 26/11 por decisión del autor; cada
expediente conserva el motivo del enfoque elegido y lo descartado.

## Siguiente

1. Drivers en un equipo real: instalar y quitar uno de cada camino. El 26/11 `tests/drivers_reales.rs` (`buscar`, como
   administrador) no encontró nada que instalar en el equipo del autor (245 dispositivos; Windows Update, NVIDIA y el Catálogo
   en 0), así que falta un equipo con un driver pendiente para correr `instalar_y_quitar`. Proxy de máquina (`SEC-32`) y otra
   cuenta (`SYS-24`) ya se probaron en una VM el 26/11.
2. `UI-11`: los detalles técnicos de core que no están en el catálogo siguen en español con la app en inglés (los títulos, las
   operaciones de administrador y las notas de Sensores ya se traducen).
3. Mejoras de `docs/PRACTICAS.md`: no queda ninguna pendiente.

## Patrones

Familias de falla que ya ocurrieron en este código, con sus IDs como evidencia. Léelos antes de escribir código y, al cerrar un
hallazgo, busca las demás instancias del mismo patrón.

| # | Patrón | Evidencia | Qué comprobar |
|---|---|---|---|
| 1 | Efecto irreversible antes de la validación | `SEC-01`, `SEC-25`, `SYS-17` | Que ningún handle se abra con `DELETE_ON_CLOSE`, `CREATE_ALWAYS` o `TRUNCATE`, ni se cambie un estado del sistema, antes de validar; la validación va sobre el handle y el efecto después. |
| 2 | Una ruta de descarga o ejecución que esquiva `security/download.rs`, o que verifica y luego reabre por ruta | `SEC-02`, `SEC-05`, `SEC-14`, `SEC-30`, `SEC-33` | Que todo binario descargado o ejecutado pase por `secure_download_and_verify` y se ejecute desde el mismo handle verificado. Buscar `File::create`, `InternetOpenUrlW`, `Command::new` y `CreateProcessW` fuera de `trust.rs`. |
| 3 | Proceso hijo con pipes que no se leen mientras corre, o del que solo se espera al padre | `ERR-01`, `SYS-05`, `ERR-11` | Que cada `Stdio::piped()` tenga un lector concurrente o use `output()`; que la espera sea por el Job completo. |
| 4 | Un JSON de `ProgramData` que se aplica como admin sin validar su contenido ni su dueño | `SEC-03`, `SEC-09`, `SEC-10`, `SEC-04` | Que cada entrada leída de un respaldo se compare con el catálogo embebido antes de escribir registro, DNS o servicios, y que el archivo sea de Administradores o SYSTEM. |
| 5 | Rutas privilegiadas tomadas de variables de entorno, HKCU o comparación léxica | `SEC-06`, `SEC-07`, `SEC-11`, `SEC-19`, `SEC-20` | Usar `SHGetKnownFolderPath`, canonizar ambos lados antes de comparar, rechazar reparse points en cada componente y no fiarse de HKCU para decidir qué tocar fuera del perfil. |
| 6 | Un error tragado que acaba sobrescribiendo o borrando el estado original | `SYS-06`, `SYS-09`, `SYS-10`, `SYS-11` | Buscar `let _ =`, `.ok()`, `if let Ok` y `unwrap_or_default()` en respaldo y rollback: si falla leer el original, se aborta, nunca se asume «vacío». |
| 7 | La UI anuncia éxito sin mirar el resultado real | `UI-01`, `UI-02`, `ERR-07`, `ERR-10`, `SYS-02`, `SYS-16`, `ERR-15`, `ERR-18`, `ERR-20` | Que cada banner y contador salga de los campos de fallo del informe (`failed_items`, `error`, exit code) y no solo del `Ok`. |
| 8 | Acción destructiva sin confirmación y con todo preseleccionado | `UX-01`, `SYS-20`, `SYS-03`, `ERR-07`, `SYS-01`, `UX-04`, `SEC-37` | Toda acción irreversible pide confirmación con la lista concreta y deja sin marcar lo que no es seguro por defecto. |
| 9 | Binario que se ejecuta elevado desde una ruta que el usuario puede escribir, o con un token que puede fallar en silencio | `SEC-31`, `SEC-06` | Rutas absolutas bajo System32 o Program Files, nunca `LocalAppData` ni nombres relativos; si el token del usuario falla, abortar en vez de elevar. |

---

## Auditoría interna de la Fase 1 (Gestor de inicio — v5.1.0)

Hallazgos detectados y corregidos antes de cerrar la Fase 1:

| ID | Archivo | Hallazgo | Corrección aplicada | Estado |
|---|---|---|---|---|
| `F1-01` | `src/core/startup/mod.rs`, `classify.rs` | `safety_reason` exponía texto fijo en español desde `core` (`UI-11`). | Sustituido por enum `SafetyReason`, traducido en `src/ui/i18n/startup.rs`. | Resuelto |
| `F1-02` | `src/core/startup/folder.rs` | Import `CoreError` sin usar (`clippy -D warnings`). | Eliminado el import sobrante. | Resuelto |
| `F1-03` | `src/core/startup/tasks.rs` | Rama `if/else` idéntica (`StartupScope::Machine`) disparaba `clippy::if_same_then_else`. | Simplificado a asignación directa con comentario explicativo. | Resuelto |
| `F1-04` | `src/core/startup/backup.rs` | Helper sin uso `open_key_write_check_ok` y parámetro `&PathBuf` (`clippy::ptr_arg`). | Eliminado helper muerto e imports `winreg`; cambiado a `&Path`. | Resuelto |
| `F1-05` | `src/core/startup/tasks.rs` | Si `SetEnabled` tenía éxito pero fallaba guardar el respaldo JSON, quedaba cambio sin respaldo (Patrón 1). | Si falla `record_original_once`, se restaura `was_enabled` por COM antes de devolver error. | Resuelto |
| `F1-06` | `src/core/startup/{registry,folder,services}.rs` | Riesgo de asumir estado previo vacío si fallaba la lectura Win32 (Patrón 6). | Todo error en `read_raw_value` / `query_service_start_details` propaga `Err` antes de respaldar o modificar. | Resuelto |
| `F1-07` | `src/core/startup/*.rs` | Parámetros `if enable` y `if entry` disparaban falso positivo `"if en"` en `tests/indicadores.rs` (`HE-14`). | Renombrados a `activate` e `item`; `indicadores.rs` en verde (10/10). | Resuelto |
| `F1-08` | `src/ui/app.rs`, `src/ui/i18n/startup.rs`, `src/core/startup/mod.rs` | Clave duplicada `"Inicio"` entre `Dashboard` y `Startup` provocaba pánico de Dioxus en `SectionNav` (`keyed siblings`). | `SectionNav` usa `key: "{tab:?}"`, `Startup` pasa a llamarse `"Arranque"` en ES y `scan_startup_entries()` deduplica por `id`. | Resuelto |

---

## Auditoría interna de la Fase 2 (Salud de discos S.M.A.R.T. / NVMe)

Hallazgos detectados y corregidos antes de cerrar la Fase 2:

| ID | Archivo | Hallazgo | Corrección aplicada | Estado |
|---|---|---|---|---|
| `F2-01` | `src/core/hardware/smart.rs` | Riesgo de pánico por acceso indexado directo sobre sectores S.M.A.R.T. truncados. | Validación previa de longitud mínima `SMART_TABLE_MIN_BYTES` (362 bytes) y bucles acotados a 30 descriptores de 12 bytes. | Resuelto |
| `F2-02` | `src/core/hardware/smart.rs` | Errores de acceso denegado en Modo Estándar (`asInvoker`) podían interpretarse erróneamente como disco dañado. | Mapeo explícito a `SmartAvailability::RequiresAdmin` y veredicto `Unavailable` sin alarmas falsas. | Resuelto |
| `F2-03` | `src/ui/views/hardware.rs` | Cero inline `style:` en las tarjetas de discos y tablas S.M.A.R.T. (`HE-14`). | Se utilizan exclusivamente las clases CSS semánticas existentes (`card-item`, `badge-*`, `table-data`). | Resuelto |
| `F2-04` | `src/ui/i18n/hardware.rs` | Textos fijos de veredicto o atributos en inglés/español directo en el componente. | Catálogo tipado exhaustivo en `HardwareStrings` con pruebas en `textos_completos()`. | Resuelto |
```

---

## Resumen y Auditoría Final de la FASE 2

### 1. Archivos tocados / creados
* **Modificados:**
  * `src/core/hardware/mod.rs` (añade `pub mod smart;`)
  * `src/core/hardware/drives.rs` (añade `open_drive_with_access`)
  * `src/ui/i18n/hardware.rs` (añade catálogo bilingüe de salud y atributos S.M.A.R.T.)
  * `src/ui/views/hardware.rs` (añade sección de Salud de almacenamiento, badges, regla médica y tabla desplegable)
  * `tests/vm_sistema.rs` (añade `paso_11_salud_discos`)
  * `README.md` & `README.en.md` (ampliación de capacidad en Módulo 2)
  * `CHANGELOG.md`, `docs/PRACTICAS.md`, `docs/BUGS.md`
* **Creados:**
  * `src/core/hardware/smart.rs` (lógica pura de lectura NVMe/SATA, veredicto, tests unitarios)

### 2. Resultado de la auditoría interna obligatoria
* **`unwrap` / `expect` en producción:** 0 (solo en tests unitarios sintéticos).
* **`unsafe` sin `// SAFETY:`:** 0; cada llamada `DeviceIoControl` y lectura de punteros documenta alineación, tamaño y validez de búfer.
* **Tolerancia y Anti-Placebo:**
  * Solo lectura estricta: cero escrituras o llamadas destructivas a unidades de almacenamiento.
  * Discos USB, arreglos RAID o controladores en VM que no exponen passthrough devuelven `Unavailable` con regla explicada, sin errores ni fallos en la interfaz.
* **Reglas CI / `indicadores.rs` (`HE-14`):**
  * 0 `style:` inline añadidos en `src/ui/`.
  * 0 `if en` sueltos añadidos.
  * Todas las funciones en `smart.rs` y `hardware.rs` están bajo el límite de 180 líneas.

---
