# Registro de buenas prácticas

Índice de las mejoras de arquitectura, código, estilos, idiomas y herramientas que **no están hechas**. Evidencia y propuesta de
cada una viven en `docs/PRACTICAS-detalle.md`, con ancla `#id` en minúscula. Origen: auditoría de buenas prácticas del 24/11/2026
sobre `main` (`adf794d`). Los defectos que encontró (no mejoras) están en `docs/BUGS.md`: `SEC-29`, `ERR-14`, `UI-17` y `UI-18`.

## Cómo leer

- **IDs**: `OR-` orden de archivos y carpetas · `AR-` arquitectura · `CL-` código limpio y reutilizable · `TE-` temas, tokens y CSS · `IN-` idiomas ·
  `HE-` herramientas, linters y repositorio. Correlativos por prefijo, sin reutilizar.
- **Prioridad**: P1 antes de que crezca el código o de la próxima release · P2 siguiente versión · P3 pulido.
  **Esfuerzo**: S horas · M un día o dos · L varios días, por etapas.
- **Estado**: Pendiente · En curso · Hecho · Descartado. Al hacerla se anota el cierre en el detalle y sale de este índice.
- Cambian estructura, no comportamiento: cada una se hace en su propio commit, con `cargo test` y `clippy -D warnings` en verde
  antes y después.

## Resumen

Avance al 26/11/2026: **115 hechas y 1 descartada** de 116. Las últimas, `TE-30` y `TE-31`, son el rediseño de la interfaz (26/11). Las 27 últimas (`OR-06` en adelante) son del código de
v4.2.0, auditado tras fusionarlo (sección final del detalle). Las hechas salen de las tablas de abajo; su cierre está en el detalle.

| Tipo | Total | P1 | P2 | P3 |
|---|---|---|---|---|
| Orden de archivos (`OR-`) | 7 | 2 | 3 | 2 |
| Arquitectura (`AR-`) | 29 | 9 | 18 | 2 |
| Código limpio (`CL-`) | 25 | 8 | 12 | 5 |
| Temas, tokens y CSS (`TE-`) | 31 | 4 | 18 | 9 |
| Idiomas (`IN-`) | 10 | 1 | 8 | 1 |
| Herramientas (`HE-`) | 14 | 3 | 6 | 5 |
| **Total** | **116** | **27** | **65** | **24** |

Punto de partida: `clippy` por defecto da 0 avisos, `fmt --check` está limpio, no hay `unwrap`, `expect` ni `panic!` fuera de los
tests, el grafo de módulos de core no tiene ciclos, las vistas no llaman a Win32 ni al registro, la UI no tiene `unsafe` y las 16
dependencias directas se usan.

## P1

| ID | Título | Esf. | Estado |
|---|---|---|---|
| [`CL-05`](PRACTICAS-detalle.md#cl-05) | Funciones de unas 400 líneas | M | Hecho |
| [`AR-02`](PRACTICAS-detalle.md#ar-02) | Dos pilas de respaldo de registro y tres almacenes JSON casi iguales | M | Hecha |
| [`AR-26`](PRACTICAS-detalle.md#ar-26) | Core arma textos y la UI los vuelve a leer como datos | M | Hecha |

## P2

| ID | Título | Esf. | Estado |
|---|---|---|---|
| [`AR-06`](PRACTICAS-detalle.md#ar-06) | `CoreError` por módulo y no por causa; 161 `source: None` | L | Hecha |
| [`AR-17`](PRACTICAS-detalle.md#ar-17) | Textos de presentación generados en core | M | Hecha |
| [`AR-18`](PRACTICAS-detalle.md#ar-18) | Tres versiones del crate `windows` y dependencias duplicadas | M | Hecha |
| [`IN-02`](PRACTICAS-detalle.md#in-02) | No hay catálogo de textos: 253 `if en {…} else {…}` | L | Hecha |

## P3

| ID | Título | Esf. | Estado |
|---|---|---|---|
| [`AR-19`](PRACTICAS-detalle.md#ar-19) | Tres estilos de API en core | M | Hecha |
| [`HE-11`](PRACTICAS-detalle.md#he-11) | rustfmt no formatea `rsx!` | S | Descartada |

## Siguiente

No queda ninguna mejora pendiente. Con una VM desechable, correr `tests/vm_sistema.rs` sobre lo refactorizado (motor, búsqueda
de restos, módulos de core pasados a funciones por `AR-19`) y recorrer en la app las vistas partidas por `CL-05`.

## Lo que hay que conservar

- `win_common` con RAII sólidos (`SafeHandle`, `ScHandle`, `JobObject`, `NamedMutex`, `ComGuard`) y `safe_fs` como punto único de
  E/S verificada; `AlignedBuf` y `SHGetKnownFolderPath` en vez de variables de entorno.
- Catálogos embebidos con lista blanca y respaldos validados contra ellos; `atomic_write_new` y `read_bounded_bytes`.
- `thiserror` con `CoreResult` como base del rediseño de errores; `catch_unwind` que se convierte en `CoreError::Panic`.
- `Modal`, `ConfirmDialog`, `StatusBanner` y `Tone`: extender ese criterio, no reemplazarlo.
- Los diez temas definen los mismos tokens y `tests/temas.rs` les exige AA (TE-29), todos los `var(--…)` usados existen y todas las clases definidas se usan.
- Traducciones completas por construcción (el compilador exige ES y EN): cualquier catálogo nuevo debe conservar esa garantía.
- `build.rs` con `compile_for` y `test = false` en el binario; perfil release coherente; `Cargo.lock` versionado.
- Comentarios con el porqué y el ID del hallazgo; tests junto al código con nombres que describen la regla.

---

## Decisiones de la Fase 1 (Gestor de programas de inicio — v5.1.0)

- **Sin dependencias nuevas:** Todo se apoya en `windows` 0.61 añadiendo únicamente la feature `Win32_System_TaskScheduler`.
- **Aislamiento COM STA en hilos dedicados:** `IShellLinkW` (`.lnk`) e `ITaskService` (Programador de tareas) corren en hilos con guarda RAII (`COINIT_APARTMENTTHREADED` + `CoUninitialize`) para no interferir con el hilo STA de Dioxus/WebView2.
- **Respaldos separados por ámbito (`asInvoker` + `SYS-24`):**
  - Ámbito usuario (`HKCU` y carpeta Inicio del usuario) en `%LOCALAPPDATA%\OtterSwiss\startup_user_backup.json` (resuelto por `FOLDERID_LocalAppData`, rechazando symlinks/redirecciones y bloqueado si `shell_user_differs()`), usable sin UAC.
  - Ámbito equipo (`HKLM` 64/32, carpeta Inicio común, tareas y servicios) en `%ProgramData%\OtterSwiss\startup_machine_backup.json` (ACL solo-admin), validando lista blanca de subclaves, tamaños, rutas de tarea y nombres de servicio antes de restaurar (Patrón 4 de `BUGS.md`).
- **Separación estricta de UI e i18n (`UI-11`, `HE-14`):** Las razones de advertencia crítica usan el enum `SafetyReason` en `core` y se traducen en `src/ui/i18n/startup.rs` (pestaña `Arranque` / `Startup`); `src/ui/views/startup.rs` reutiliza las clases `.tl-*`, `.arc-segmented`, `.badge-*` y `ConfirmDialog` sin `style:` inline ni `if en`.
- **Claves únicas en Dioxus (`SectionNav` y `StartupRow`):** La barra de navegación usa `key: "{tab:?}"` (único por variante del enum) en lugar de la etiqueta visible, y `scan_startup_entries()` deduplica por `id` antes de renderizar.

---

## Decisiones de la Fase 2 (Salud de discos S.M.A.R.T. / NVMe)

- **Cero dependencias externas nuevas:** Se reutilizan `Win32_System_Ioctl`, `Win32_Storage_FileSystem` y `AlignedBuf` ya auditados.
- **Operaciones 100% de solo lectura:** Se consultan exclusivamente descriptores de propiedades y lectura pasiva S.M.A.R.T. sin comandos de autodiagnóstico destructivos o escrituras de firmware.
- **Tolerancia a USB/RAID y entornos virtualizados:** Discos que no soportan passthrough ATA/NVMe reportan `SmartAvailability::UnsupportedBus` o `Unavailable` en lugar de propagar errores o bloquear la vista.
- **Carga asíncrona no bloqueante:** La salud se sondea en hilo separado (`tokio::task::spawn_blocking`) al montar la vista de Hardware, sin demorar el inicio de la app ni el renderizado de la ficha técnica.

---

## Decisiones de la Fase 3 (Analizador de espacio y duplicados)

- **Escaneo paralelo y exclusión de junctions:** El escáner (`scanner.rs`) procesa subdirectorios en paralelo con `std::thread::scope` y descarta incondicionalmente cualquier entrada con `FILE_ATTRIBUTE_REPARSE_POINT`, previniendo recursiones infinitas y saltos no controlados a otros volúmenes.
- **Pipeline de duplicados en 3 etapas sin I/O innecesario:** Los archivos se descartan primero por tamaño único; luego se verifica un hash SHA-256 de prefijo (primeros 16 KB); solo los que coinciden en ambos leen el archivo completo en bloques de 64 KB con `sha2`.
- **Eliminación exclusiva a la Papelera de reciclaje:** Se prohíbe el borrado directo en disco (`std::fs::remove_file`). Todo borrado se despacha a la API Win32 `SHFileOperationW` con `FOF_ALLOWUNDO`, retirando prefijos `\\?\` y permitiendo restaurar archivos desde la Papelera.
- **Cero `style:` inline en UI (`HE-14`):** Las barras proporcionales usan el componente existente `ProgressBar` y el treemap usa `<svg>` con atributos geométricos nativos y tokens CSS de tema (`--accent`, `--text`, `--bg`).