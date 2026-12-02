# Changelog — OtterSwiss

## [6.2.1] — 2026-12-02

### Correcciones
- **Motor de Audio Retro (`otterswiss-audio.exe`, `src/core/audio/engine.rs`):**
  - **Ciclo de vida del hilo de audio:** Aislado `Drop` en `Arc<AudioEngineInner>` para evitar que clones temporales de `AudioEngineBridge` en los re-renders de Dioxus detuvieran el motor antes de reproducir la pista inicial.
  - **Inicialización y filtros en `libmpv`:** Habilitado `idle=yes` con salida WASAPI automática nativa y unificación de `af` (`equalizer` + `pan` + `alimiter`), eliminando errores silenciosos y capturando fallos asíncronos de `MPV_EVENT_END_FILE` directamente en la pantalla ámbar.
  - **Metadatos y avance automático:** Refresco continuo de duración y bitrate (`KBPS`) y reproducción automática de la siguiente pista al terminar la actual.
- **Interfaz y Controles (`src/ui/views/audio_player.rs`, `src/ui/document.rs`):**
  - El botón Play (`▶`) ahora inicia la pista actual si estaba detenido o abre el selector de archivos si la cola está vacía.
  - Añadidos conmutadores de **Aleatorio (`SHF`)**, **Repetir (`RPT`)** y **Añadir carpeta (`+ CARPETA`)**, además de redimensionamiento automático de la ventana al desplegar los paneles `EQ` y `PL` sin recortar el borde derecho.

---

## [6.2.0] — 2026-12-01

### Novedades
- **Reproductor de Música Retro Clásico (`otterswiss-audio.exe`, `src/bin/audio.rs`, `src/core/audio`):**
  - **Ventana modular compacta ultra ligera (< 15 MB RAM):** Arranque instantáneo independiente de la suite principal y desacoplado del reproductor de video.
  - **Pantalla LCD / LED en Ámbar Cálido (`#ffb000`):** Marquesina de texto animada con desplazamiento continuo del título y artista, reloj digital retro de tiempo transcurrido, y badges técnicos en tiempo real (`KBPS`, `KHZ`, `STEREO/MONO` y formato).
  - **Analizador de Espectro Dinámico (16 Bandas SVG):** Visualizador de barras rítmicas con caída gravitacional suave y retención de picos (*Peak Hold*) sin estilos inline para máxima aceleración gráfica.
  - **Consola de Control Táctil:** Botones clásicos (Anterior, Play, Pausa, Stop, Siguiente, Abrir archivo/carpeta), deslizador de búsqueda milimétrico, potenciómetro de **Volumen** (0–130%) y **Balance Estéreo** (L / Centro / R).
  - **Ecualizador de 10 Bandas Acoplable (`EQ`):** Drawer expandible para moldear las frecuencias de `31 Hz` a `16 kHz` en tiempo real mediante filtros paramétricos de alta fidelidad.
  - **Lista de Reproducción Acoplable (`PL`):** Drawer con soporte para añadir canciones o carpetas completas, cambio instantáneo de pista con clic, botón de limpieza rápida y persistencia en `%APPDATA%\OtterSwiss\audio_prefs.json`.
  - **Integración en Windows:** Opción en el instalador Inno Setup (`otterswiss.iss`) para integrar *«Reproducir con OtterSwiss Audio»* y asociación nativa en «Abrir con» para `.mp3`, `.flac`, `.wav`, `.aac`, `.m4a`, `.ogg`, `.opus`, `.wma`.
  - **Redirección transparente:** `otter_swiss.exe` detecta automáticamente si el usuario abre cualquier archivo de audio y transfiere la reproducción a `otterswiss-audio.exe` cerrándose en el acto.

---

## [6.1.0] — 2026-12-01

### Novedades
- **Motor de Frame Generation Propio por GPU (OtterMotion FG):**
  - Implementación de un pipeline de shaders GLSL nativo de alta velocidad, 100% propio de OtterSwiss bajo licencia MIT (`src/core/player/shaders.rs`).
  - **Estimación de flujo óptico (`otterswiss_ottermotion_flow.glsl`):** Análisis temporal por bloques comparando el fotograma actual con el buffer histórico en GPU para extraer vectores de movimiento bidimensionales $(\Delta x, \Delta y)$ y grado de coherencia.
  - **Síntesis con compensación de movimiento (`otterswiss_ottermotion_warp.glsl`):** En lugar de un desvanecimiento estático (*blending*), desplaza dinámicamente las coordenadas de textura a lo largo de las trayectorias de movimiento de los objetos, recreando fotogramas intermedios reales a 60–120 FPS sin sobrecargar la CPU.
  - **Filtro adaptativo de oclusiones (`otterswiss_ottermotion_clamp.glsl`):** Limitación de bordes para eliminar desgarros (*tearing*) y halos visuales en cortes rápidos de plano.
- **Integración y Presets Combinados:**
  - Modo `OtterMotion FG` accesible directamente desde el selector de SmoothMotion (tecla `I`) y desde el menú de Shaders (tecla `S`).
  - Nuevos presets combinados en tiempo real: `OtterMotion + FSR` (generación de cuadros + nitidez AMD CAS/EASU) y `OtterMotion + Anime4K` (generación de cuadros + reconstrucción de líneas anime).

---

## [6.0.1] — 2026-12-01

### Correcciones y Mejoras
- **Redirección Inteligente al Reproductor Satélite:**
  - `otter_swiss.exe` ahora inspecciona los argumentos de entrada: si recibe un archivo de video compatible (`.mp4`, `.mkv`, etc.), delega la apertura de forma inmediata y transparente a `otterswiss-player.exe` y se cierra sin abrir la suite pesada de herramientas.
- **Experiencia de Usuario en Pantalla Completa:**
  - Salida limpia del modo pantalla completa con la tecla `F`, doble clic izquierdo o `Esc`.
  - Controles inferiores auto-ocultables: reaparecen suavemente al mover el ratón en pantalla completa y se ocultan a los 2,5 segundos de inactividad, recalculando la geometría de la subventana Win32 sin parpadeos.
- **Persistencia de Audio y Preferencias:**
  - El volumen y el estado de silencio ahora se guardan automáticamente en `%APPDATA%\OtterSwiss\player_prefs.json` y se restauran al iniciar cualquier video.
- **Consola Vertical de Ecualizador (10 Bandas):**
  - Rediseño del panel flotante (`--eq-panel`): las 10 bandas ahora se muestran lado a lado como controles verticales (`31 Hz` a `16 kHz`), con línea de referencia visual de 0 dB y botones de presets reactivos (`Plano`, `Bass`, `Cine`, `Voz`).
- **Integración Profunda en el Sistema (Windows 11 / 10):**
  - Registro de asociaciones directas por extensión y clave `Applications\otterswiss-player.exe` con `OpenWithList` para que el reproductor aparezca directamente en el menú principal **«Abrir con»** de Windows 11 sin tener que pulsar «Mostrar más opciones».
- **Automatización del Instalador y CI:**
  - Corrección en Inno Setup (`ParseVersion`) para garantizar el nombre exacto de la versión (`OtterSwiss-Setup-v6.0.1.exe`) en los artefactos de GitHub Releases.

---

## [6.0.0] — 2026-12-01

### Novedades
- **Reproductor Satélite Independiente (`otterswiss-player.exe`, `src/bin/player.rs`, `src/core/player`):**
  - **Ventana propia Dioxus 0.7 frameless + lienzo Win32 (`WS_CHILD` / `--wid`):** Interfaz nativa de OtterSwiss con barra superior arrastrable, icono oficial incrustado en `build.rs` (barra de tareas, Alt+Tab y explorador) y temas sincronizados WCAG AA.
  - **Carga dinámica de `libmpv-2.dll` (`src/core/player/mpv_ffi.rs`):** Resolución en tiempo de ejecución vía `LoadLibraryExW` + `GetProcAddress` sin requerir SDK en compilación (`ytdl=no`, `load-scripts=no`, `vo=gpu-next,gpu`, `hwdec=auto-safe`).
  - **SmoothMotion 60–120 Hz 100% GPU (sin IA):** 5 niveles seleccionables en vivo (`Off`, `GPU Linear`, `GPU Mitchell`, `GPU Bicubic` y `GPU Ultra Sphinx` con `tscale-clamp=0.0` y `display-resample`).
  - **Resolution Upscaler por GPU y Shaders GLSL integrados (`src/core/player/shaders.rs`):** Escalado nativo (`bilinear`, `ewa_lanczossharp`, `spline36`, `catmull_rom`) y soporte de shaders en vivo para **AMD FSR (EASU + CAS)**, **Anime4K Fast**, **Anime4K HQ** y **Anime4K + FSR**, priorizando automáticamente archivos `.glsl` externos si existen en `<carpeta_exe>\shaders\`.
  - **Controles completos y Pantalla Completa interactiva:** Barra de progreso, `-10s` / `+10s`, volumen y silencio persistentes en `%APPDATA%\OtterSwiss\player_prefs.json`, controles auto-ocultables al mover el ratón en pantalla completa y salida segura con `F`, doble clic o `Esc`.
- **Ecualizador Vertical de 10 Bandas (`--eq-panel`, `src/ui/views/eq_panel.rs`):**
  - Ventana flotante dedicada (`470×275`, WebView2 aislado) con 10 deslizadores verticales (`31 Hz`–`16 kHz`, `±12 dB`), guía de `0 dB`, 4 presets (`Plano`, `Bass`, `Cine`, `Voz`), persistencia en `%APPDATA%\OtterSwiss\eq_profile.json` y aplicación en vivo mediante filtros paramétricos calibrados (`width_type=q:width=1.41` + `alimiter=limit=0.95`).
- **Extractor de Audio a FLAC (`--extract-panel`, `src/core/player/extractor.rs` y `src/ui/views/extract_panel.rs`):**
  - Extracción por rango de tiempo con estimación de peso y salida `.flac` sin colisiones de nombre.
  - Motor principal puro en Rust con `symphonia` + `hound` (MP4/M4V/MOV/MKV/WEBM), respaldo automático PCM vía `libmpv` para códecs propietarios o contenedores AVI/FLV/WMV, codificación mediante `flacx` y limpieza garantizada del `.wav` temporal.
- **IPC y Menú Contextual de Video (`src/core/player/ipc.rs`, `shell.rs`, `installer/otterswiss.iss`):**
  - Comunicación por Named Pipe exclusivo por PID (`\\.\pipe\otterswiss_eq_<PID>`) protegido con SDDL de dueño+SYSTEM, `FILE_FLAG_FIRST_PIPE_INSTANCE`, `PIPE_REJECT_REMOTE_CLIENTS` y lectura acotada.
  - Integración limpia en `HKCU\Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer` y empaquetado conjunto en Inno Setup (`otter_swiss.exe`, `otterswiss-player.exe`, `libmpv-2.dll`).

---

## [5.3.0] — 2026-11-30

### Novedades
- **Monitor de procesos y conexiones en vivo (`src/core/monitor`, pestaña `Procesos` / `Processes`):**
  - Muestreo diferencial de CPU %, RAM de trabajo (*Working Set*) y tasa de I/O de disco (`bytes/s`) mediante `GetProcessTimes`, `GetProcessIoCounters` y `GetSystemTimes` sin consumo apreciable en reposo.
  - Protección anti-BSoD contra terminación accidental de procesos críticos de Windows y diálogo modal de confirmación para procesos comunes.
  - Listado de conexiones TCP/UDP IPv4/IPv6 (`GetExtendedTcpTable` / `GetExtendedUdpTable`) con cruce de proceso propietario y filtros rápidos (`Todos`, `TCP`, `UDP`, `Escuchando`, `Establecidas`).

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