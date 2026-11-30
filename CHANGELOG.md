# Changelog — OtterSwiss

## [5.3.0] — 2026-11-30

### Novedades
- **Monitor de procesos y conexiones en vivo (`src/core/monitor`, pestaña `Procesos` / `Processes`):**
  - Muestreo diferencial de alto rendimiento para porcentaje de CPU %, memoria de trabajo (*Working Set*) y tasas de transferencia I/O de disco (`bytes/s`) calculadas por deltas de tiempo del kernel (`GetProcessTimes`, `GetProcessIoCounters`, `GetSystemTimes`), sin generar sobrecarga ni consumo en reposo.
  - Protección estricta contra terminación accidental de procesos críticos del kernel y subsistema de Windows (`is_critical_system_process` / prevención de BSoD), con distintivo visual (*Sistema protegido*) y botón de finalización deshabilitado.
  - Diálogo modal destructivo de confirmación previa para terminar procesos no críticos con reporte de éxito o error en banner interactivo.
  - Enumeración y mapeo de conexiones de red activas IPv4 e IPv6 vía `GetExtendedTcpTable` y `GetExtendedUdpTable`, cruzando automáticamente cada socket con el PID y nombre del proceso propietario.
  - Filtros instantáneos por protocolo y estado (`Todos`, `TCP`, `UDP`, `Escuchando`, `Establecidas`) y barra de búsqueda reactiva por nombre, PID, dirección IP o puerto.
  - Desmontaje reactivo de la vista al cambiar de pestaña para detener inmediatamente el sondeo en segundo plano sin consumir ciclos innecesarios.
- **Navegación e integración en el Shell:**
  - Registro de `ActiveTab::Monitor` en la navegación superior horizontal (`Top`) y en la barra lateral contraíble (`Side`), restableciendo el orden exacto de descripciones en el encabezado.

### Calidad de código y Win32
- **Seguridad de memoria:** Incorporación de comentarios de invariante `// SAFETY:` documentados en bloques Win32 de lectura de cadenas UTF-16 terminadas en NUL (`from_wide_ptr`) y verificación con la suite de pruebas de seguridad (`ningun_modulo_se_exime_de_safety`).
- **Lints y Clippy:** Cero advertencias (`-D warnings`) con `cargo clippy`. Comparación determinista de punteros de formato en internacionalización mediante `std::ptr::fn_addr_eq` para resolver `unpredictable-function-pointer-comparisons` y optimización de clonaciones redundantes en componentes reactivos de Dioxus 0.7.
- **Pruebas:** 124 pruebas automáticas pasando al 100% (unitarias, contratos de seguridad, contrastes de temas y VM).

---

## [5.2.0] — 2026-11-30

### Novedades
- **Salud de discos físicos (`src/core/hardware/smart`, pestaña `Hardware`):**
  - Lectura nativa de registros de salud NVMe (`Log Page 0x02`: porcentaje de vida usada, espacio de reserva disponible vs. umbral, errores de medio, horas de encendido, ciclos y temperatura).
  - Lectura de atributos ATA S.M.A.R.T. (`SMART_RCV_DRIVE_DATA` / `IOCTL_STORAGE_PREDICT_FAILURE`) con tabla desplegable de atributos (sectores reasignados, pendientes, incorregibles y errores CRC UltraDMA).
  - Veredicto simple (`Bien`, `Atención`, `Crítico`, `No disponible`) con la regla aplicada explicada y tolerancia total a unidades USB, RAID y VMs sin fallos ni cuelgues.
- **Analizador de espacio y buscador de duplicados (`src/core/analyzer`, pestaña `Espacio` / `Disk Space`):**
  - Escaneo paralelo y cancelable mediante `std::thread::scope` + `FindFirstFileExW` / `FindNextFileW` omitiendo estrictamente symlinks y junctions (`FILE_ATTRIBUTE_REPARSE_POINT`), con progreso en tiempo real.
  - Vista de carpetas ordenable (por tamaño, nombre o cantidad de archivos), navegación jerárquica y vista **Treemap** proporcional interactiva.
  - Buscador de duplicados por etapas: tamaño exacto → hash parcial (16 KB) → hash completo SHA-256 (`sha2`), con selección rápida (*Conservar más antiguos* / *Conservar más nuevos*).
  - Eliminación exclusiva a la Papelera de reciclaje de Windows (`SHFileOperationW` con `FOF_ALLOWUNDO`), nunca borrado directo, con modal de vista previa (*dry run*).

---

## [5.1.0] — 2026-11-29

### Novedades
- **Gestor de programas de inicio (`src/core/startup`, pestaña `Arranque` / `Startup`):**
  - Enumeración nativa de claves `Run`/`RunOnce` (`HKCU`, `HKLM` 64 bits y vista de 32 bits `WOW6432Node`), carpetas Startup (usuario y común) resolviendo accesos directos `.lnk` vía COM (`IShellLinkW` + `IPersistFile`), tareas programadas con disparadores de arranque/inicio de sesión vía COM (`ITaskService`) y servicios automáticos vía SCM.
  - Inspección informativa de firma Authenticode del editor (`inspect_authenticode_on_handle`, encadenado a raíces del equipo sin peticiones de red) y clasificación automática de elementos críticos de Windows/seguridad como «No recomendado tocar».
  - Activación y desactivación no destructiva mediante `StartupApproved` (Registro y StartupFolder), `IRegisteredTask::SetEnabled`, `ChangeServiceConfigW` y respaldo íntegro para `RunOnce`.
  - Modal de vista previa (*dry run*) antes de aplicar cambios y reversión completa con respaldos atómicos separados por ámbito (usuario en `%LOCALAPPDATA%` sin UAC y equipo en `%ProgramData%` solo-admin validado antes de restaurar), integrada en `--rollback`.
- **Documentación:** Añadido `README.en.md` completo en inglés con selector de idioma en ambos README.

---

## [5.0.0] — 2026-11-26

### Novedades
- **Interfaz nueva:** encabezado por sección, estilo abierto sin una caja por elemento, portada de Inicio con la nutria y el equipo, iconos de Windows y logos reales de las apps de la tienda (Simple Icons, CC0).
- **Configuración:** navegación arriba (predeterminada) o barra lateral contraíble, tema con vista previa de cada uno e idioma.
- **Arranca sin administrador:** avisa del modo estándar y ofrece «Reabrir como administrador»; cada acción que lo necesita lo pide.
- **Tienda por winget** (corre con la cuenta del usuario), detección de apps de la Store y avisos claros si winget está viejo.
- **Drivers:** Catálogo de Microsoft verificado, respeto de la política del equipo, confirmación con respaldo, historial para quitar lo instalado y búsqueda cancelable. Sale la fuente Intel.
- Confirmación antes de revertir el perfil, el registro del Debloater y de quitar el menú contextual; Archivos muestra el destino con «Abrir carpeta».

### Seguridad
- Descargas por el proxy de la máquina (nunca el del usuario), firmas encadenadas a las raíces del equipo y paquetes de fabricante verificados; con otra cuenta de administrador no se tocan los ajustes del usuario.

### Calidad
- 107 pruebas automáticas y pruebas de sistema en VM (optimizar, Debloater, DNS, limpiador, archivador, desinstalador, tienda, proxy y otra cuenta). 131 hallazgos de auditoría resueltos.

### Buenas prácticas (rama `auditoria/buenas-practicas`, detalle en [`docs/PRACTICAS.md`](docs/PRACTICAS.md))
- Defectos: el build falla si no puede incrustar el manifiesto de administrador; `--apply-profile` fuera de los flags de relanzamiento elevado; spinner de carga visible y error distinto de «sin datos»; textos de estado con contraste AA.
- Código ordenado por capas (`core/platform`, `security`, `hardware`, `optimize`, `debloat`, `uninstall`, `archive`, `store`), sin dependencias de una capa hacia la de encima, y módulos de más de 900 líneas partidos.
- Un solo cliente HTTPS, un solo camino para descargar y ejecutar instaladores, un solo lanzador de herramientas con timeout (el escaneo de Appx ya no puede colgarse) y un solo lector de respaldos JSON.
- Tema «Según Windows» y selector de tema; idioma inicial según Windows; `color-scheme` (barras y casillas oscuras en temas oscuros); `prefers-reduced-motion`; icono de 5 KB en lugar del GIF de 1,7 MB; catálogo de textos con plurales.
- CI (formato, clippy, tests, MSRV, `cargo-deny`), lints del proyecto, edición 2024, `.gitattributes` y publicación por tag; la versión del instalador sale del ejecutable.
- Sale `sysinfo`; `thiserror` 2 y `dirs` 6.

### Auditoría del 24/11/2026 (PR #1)
- Arreglos de seguridad y robustez (detalle en [`docs/BUGS.md`](docs/BUGS.md) y [`docs/BUGS-detalle.md`](docs/BUGS-detalle.md)).

## [4.2.0] — 2026-04-20

### Novedades
- **Tienda y restaurador UWP:** catálogo de 50 aplicaciones (35 de escritorio y 15 UWP con `winget msstore`) con instalación desatendida, detección de ya instaladas y apertura directa en segundo plano sin consolas emergentes.
- **Perfiles y rollback:** detección automática de hardware (`LowEnd`, `MidRange`, `HighEnd`), respaldo atómico en `backup.json` y reversión completa al desinstalar (`--rollback`).

## [4.0.0] — 2026-04-06

### Novedades
- **Gestor de drivers:** inventario PnP con SetupAPI/CfgMgr32, respaldo OEM, búsqueda en Windows Update Agent y Microsoft Update Catalog (`.cab`).
- **Desinstalador profundo:** escaneo de restos en disco y registro con respaldo automático previo en `RegBackups`.
- **Archivador:** compresión y extracción nativa de ZIP, 7Z y TAR.GZ con progreso en vivo.

## [3.x] — 2026-03

- Inspector de hardware (`CPUID`, `RSMB`, `DXGI`, discos) y monitor térmico (NVIDIA NVML, AMD ADL2, zonas ACPI, puente WMI LibreHardwareMonitor/OpenHardwareMonitor).
- Limpiador seguro con apertura por `HANDLE` contra TOCTOU, Debloater y optimizador DNS.