# Changelog — OtterSwiss

## [Sin publicar]

## [8.2.1] — 2026-12-30

### Correcciones y mejoras
- **Clasificación por entrada en archivos RAR mixtos (`ERR-35`, `vendor/otter-unrar/src/lib.rs`, `src/core/archive/format_rar.rs`):** añadido `RarExtractError { message, is_locked }` junto a `extract_all_detailed` y `extract_parallel_detailed` para propagar el estado de cifrado de la entrada concreta que falló; evita clasificar un fallo de CRC en una entrada sin cifrar como `CoreError::InvalidPassword` cuando el archivo RAR contiene otras entradas cifradas, con pruebas de regresión `rar3_mixed_archive_reports_per_entry_locked_flag` y `rar_mixto_no_pide_contrasena_si_falla_crc_en_entrada_sin_cifrar`.
- **Limpieza en memoria de contraseñas RAR (`vendor/otter-unrar/src/lib.rs`, `src/core/archive/mod.rs`, `src/ui/views/{archiver,mini_archive}.rs`):** añadido `zeroize_secret` en Rust seguro (sin `unsafe`) aplicado en `RarArchive::Drop`, tras cada intento de extracción y al limpiar/cerrar los formularios de contraseña.
- **Disparador de publicación (`.github/workflows/release.yml`):** eliminado el disparador por `branches: [main]` / `paths: [Cargo.toml]` que generaba ejecuciones duplicadas o fallidas al subir cambios de `Cargo.toml`, conservando únicamente `tags: ['v*.*.*']`, `workflow_dispatch` y control de concurrencia.

## [8.2.0] — 2026-12-29

### Novedades y mejoras
- **Avisos de terceros y licencias (`THIRD_PARTY_NOTICES.md`, `licenses/APACHE-2.0.txt`):** añadida atribución a `rars-crypto` (Apache-2.0) con el texto completo de la licencia Apache-2.0 y los avisos de las nuevas dependencias aceleradas de `otter_unrar` (`aes`, `cbc`, `cipher`, `block-padding`, `inout`, `crc32fast`, `sha2`, `blake2s_simd`, `constant_time_eq`).
- **Soporte de contraseña para archivos RAR (`src/core/archive/format_rar.rs`, `src/core/archive/mod.rs`, `src/core/error.rs`, `src/ui/views/{archiver,mini_archive}.rs`, `src/ui/i18n/`):** añadido `extract_archive_with_password` y variantes `CoreError::PasswordRequired`/`CoreError::InvalidPassword` (incluyendo cabeceras cifradas `-hp` y fallos de CRC en RAR 3/4), con diálogo/formulario de contraseña en español e inglés que permite reintentar o cancelar sin guardar ni registrar la clave, más tests para contraseña correcta/incorrecta/ausente, `-hp`, volúmenes, cancelación y rutas maliciosas.
- **Rendimiento en extracción RAR de muchos archivos pequeños (`src/core/archive/format_rar.rs`):** eliminado `file.sync_all()` por archivo en `RarEvent::End` manteniendo intacto el directorio de *staging* (`create_staging_dir` / `discard_staging` / `finalize_staging_dir`) para que ante error o cancelación no quede nada en el destino.
- **Aceleración SIMD/criptográfica y `opt-level = 3` para RAR (`vendor/otter-unrar/Cargo.toml`, `Cargo.toml`, `.cargo/config.toml`):** declarada la feature `accelerated` (`aes`, `cbc`, `crc32fast`, `sha2`, `blake2s_simd` con las mismas versiones de `v1.0.0`), activada desde `OtterSwiss`, configurado `opt-level = 3` en el perfil `release` para `otter_unrar` y esas dependencias, y replicado `rustflags = ["--cfg", "aes_armv8"]` para ARM64.
- **Actualización de `vendor/otter-unrar` a OtterUnrar `v1.0.0`:** portadas las correcciones de `v1.0.0` (`bit_input.rs` con umbral `refill_at`, decodificación UTF-16 RAR3 en `headers_old.rs`, `output_size()`/`window_budget`/enlaces y propietario en `stream.rs`, reutilización de `vm::Machine` en `unpack30`, reserva falible `Unpacker50::try_new` y `volumes::Archive`) manteniendo `lib.rs`, la extracción paralela y la API `RarArchive`/`RarEvent` usada por `format_rar.rs`.

## [8.1.1] - 2026-12-29

- El archivador RAR extrae y verifica grupos independientes con hasta ocho trabajadores, dentro del presupuesto de memoria. Cada cadena sólida mantiene el orden del diccionario.
- El motor RAR se compila para velocidad y acelera la comprobación BLAKE2sp con SIMD cuando el equipo lo admite. La cuota de extracción sigue siendo global y los archivos se publican tras comprobar la integridad.

## [8.1.0] - 2026-12-28

- RIFE en vivo: nueva opción **FSR Vulkan** (FSR 1.0 EASU + RCAS) junto a 720p, desactivada por defecto para mantener compatibilidad. Solo reescala los cuadros generados; conserva originales y resolución de salida. Ante fallo o sobrecarga, vuelve a bicúbico.
- RIFE 4.17 Lite con inferencia adaptativa inicial 810p y salida 60 FPS para fuentes CFR compatibles. Prueba RX 7600: 810p + FSR, 100,1 % de avance y 0 descartes en 20 s; 900p no sostiene tiempo real. FSR es experimental y no mejora PSNR en esta muestra.
- Incluye el complemento Vulkan nativo y sus avisos de licencia en los instaladores x64 y el paquete Store.

## Experimental Dev — integración Vulkan (sobre Dev 1/2/3)

- Primera prueba real RX 7600: el plugin sin FSR funciona, pero FSR provoca una violación de acceso durante la inicialización. Corregido el contrato de reflexión SPIR-V de NCNN (ERR-34), revalidado 10/10 en RX 7600. A 810p el filtro Vulkan cumple 1080p60 con 100,1 % de avance y 0 descartes durante 20 s; a 900p no cumple (90,0 %, 873 descartes).
- Nueva ruta nativa RIFE v4 + FSR 1.0 en NCNN/Vulkan: EASU consume el búfer de la red y RCAS entrega el cuadro final antes de la única descarga. Elimina el puente D3D11 de la ruta automática; conserva bicúbico ante ausencia/fallo/sobrecarga.
- Compilación reproducible del complemento a partir del commit upstream fijado, en la misma rama `experimental-dev`. El flujo de CI genera el DLL separado y su SHA-256. Resultados reales y PSNR documentados en [RIFE Vulkan + FSR](docs/rife-vulkan-fsr.md).

## Experimental Dev 3 — FSR 1.0

- Integra EASU y RCAS oficiales de AMD en dos shaders D3D11, únicamente para los fotogramas RIFE generados con resolución reducida. Los originales conservan la ruta YUV420P10 sin FSR.
- Compila el puente x64 desde código fuente con el SDK de Windows y herramientas C++ de Visual Studio mediante `scripts/ensure-vapoursynth.ps1`. En caso de sobrecarga o fallo, vuelve a bicúbico antes de reducir la resolución de inferencia.
- Pruebas comparativas en RX 7600: el FSR todavía no cumple 1080p60 en tiempo real a 810p ni 900p. Resultados y metodología en [Experimental Dev 3](docs/experimental-dev-3.md).

## Experimental Dev 2 - 1080p60

- RIFE en vivo usa el modelo 4.17 Lite con tres hilos Vulkan y ocho cuadros concurrentes. Reconstruir el entorno con `scripts/ensure-vapoursynth.ps1` para incluir los pesos nuevos.
- Para 23,976/24/25/29,97/30 FPS constantes, cada original ocupa el instante de 60 Hz más cercano (hasta 8,34 ms de diferencia). Solo los huecos requieren inferencia. Se conserva el modo 2× para las demás frecuencias. La salida automática conserva la resolución y la inferencia comienza en 810p, con pasos a 768p y 720p. El selector manual de 720p también reduce la salida.
- Se sincroniza con el audio sin una segunda interpolación. Los cuadros generados pueden perder detalle fino. El metraje de frecuencia variable con cabecera de frecuencia constante puede presentar desajustes.
- Prueba local en RX 7600 con MP4 1080p23,976 y audio: 60 muestras a 1080p60, avance 100 %, 0 descartes tras calentamiento. Repetir con `./scripts/test-rife-live.ps1 -VideoPath muestra.mp4 -StartAt 420 -Seconds 60 -Height 810`. Prueba del filtro y los originales: `target/debug/vs/python.exe scripts/test-rife-adaptive.py`.

## Experimental Dev 1

- RIFE en vivo conserva los originales y prueba inferencia a 900p y 810p antes de volver a Oversample por lentitud. El modo manual a 720p sigue disponible y la autoprueba puede probarlo al final.
- Con RIFE 4.6 y RX 7600, una muestra sintética 1080p24 de 12 segundos en libmpv alcanzó 79,3 % de avance nativo, 91,2 % a 900p y 96,0 % a 810p. El umbral de la prueba es 85 %. No se garantiza tiempo real.
- Pruebas con el entorno portable preparado por `scripts/ensure-vapoursynth.ps1`: `target/debug/vs/python.exe scripts/test-rife-adaptive.py` y `./scripts/test-rife-live.ps1 -VideoPath muestra.mkv`.

## [8.0.1] — 2026-12-28

### Correcciones
- **Menú contextual para archivos `.rar` y demás formatos comprimidos (`installer/otterswiss.iss`, `src/core/context_menu.rs`, `src/ui/i18n/tools.rs`):**
  - Añadida la tarea `archivemenu` (activa por defecto) en el instalador Inno Setup para registrar en `HKCU` las entradas `.zip`, `.rar`, `.7z`, `.tar`, `.gz` (`*.tar.gz`) y `.tgz` apuntando a `--extract "%1"`.
  - Corregido `is_installed_in_hive` para comprobar todas las entradas `SiblingExe::Main` (no solo `MENU_ENTRIES[0]`), detectando menús desactualizados al migrar desde `v7.x`; añadido test de regresión `el_menu_incluye_extraccion_zip_y_rar`.
  - Actualizado `right_click_compress_zip_extract` en ES/EN a `(.zip, .rar, .7z, .tar)`.

## [8.0.0] — 2026-12-28

### Novedades y mejoras
- **Soporte nativo para archivos `.rar` mediante `OtterUnrar` (`vendor/otter-unrar`, `src/core/archive/format_rar.rs`, `src/core/archive/mod.rs`):**
  - Integrado el motor puro en Rust de **OtterUnrar** (`0.2.0`, 0 dependencias externas) como crate local en `vendor/otter-unrar` para lectura y extracción de archivos RAR 1.4, 1.5–4.x, 5.0/7.0 y SFX (solo extracción, conforme al párrafo 2 de la licencia de UnRAR).
  - Añadido `format_rar.rs` reutilizando `create_staging_dir`, `sanitize_archive_rel_path`, `create_verified_new_file`, cuotas de bytes, cancelación, telemetría de progreso y propagación de `Zone.Identifier`.
- **Reutilización de la ventana y flujo de `.zip` para `.rar` (`src/core/context_menu.rs`, `src/ui/views/archiver.rs`, `src/ui/i18n/archiver.rs`):**
  - Añadida la entrada `SystemFileAssociations\.rar\shell\OtterSwissExtract` en el menú contextual apuntando a `--extract "%1"` para abrir exactamente la misma mini ventana (`MiniArchiveView`) que los archivos `.zip`.
  - Actualizados los textos ES/EN y el placeholder de `ArchiverView` para indicar compatibilidad con `.rar` al descomprimir.

## [7.9.0] — 2026-12-26

### Novedades y mejoras
- **Pistas de audio/subtítulos, subtítulos externos y reanudación en `OtterSwiss Player` (`src/core/player/session.rs`, `src/ui/views/player_shell.rs`, `src/ui/i18n/multimedia.rs`):**
  - Añadido selector de pistas de audio (`aid`) y subtítulos (`sid`, incluyendo `Off`) a partir de `track-list` de `mpv`, más botón `+ Sub` para cargar `.srt`/`.ass`/`.ssa`/`.vtt`/`.sub` con `sub-add`.
  - Añadido historial local de reanudación (`%LOCALAPPDATA%\OtterSwiss\player_history.json`, máx. 100 entradas, ignora `<10 s` o `>=95 %`) con botón rápido **Reanudar MM:SS** al reabrir un vídeo.
- **Auto-prueba de «RIFE en vivo» dentro del reproductor (`src/core/player/rife_live.rs`, `src/ui/views/player_shell.rs`, `src/ui/i18n/multimedia.rs`):**
  - Añadida la máquina de estados `RifeAutoTest` y el botón **Test RIFE** en el dock: evalúa primero `1080p` y, si `RifeLiveWatchdog` detecta lentitud real (sin `estimated-vf-fps`), cambia automáticamente a `720p` antes de recomendar `1080p`, `720p` o `GPU Oversample`.
- **Perfil compartido opcional de la suite Otter (`src/core/prefs_backup/mod.rs`, `src/ui/views/settings.rs`, `src/ui/i18n/settings.rs`):**
  - Añadidas funciones `export_suite_prefs` / `import_suite_prefs` (`%LOCALAPPDATA%\OtterSuite\prefs.json`, 100 % local, validado con `safe_fs`) y botones en **Configuración** en los 10 idiomas.
- **Documentación y WinGet (`README.{pt,fr,de,it,ja,zh}.md`, `scripts/submit-winget.ps1`):**
  - Actualizados los 6 README traducidos con «RIFE en vivo» (`vs\`) y añadido script de validación/envío WinGet `scripts/submit-winget.ps1`.

## [7.8.1] — 2026-12-26

### Correcciones
- **Watchdog de «RIFE en vivo» (`src/core/player/rife_live.rs`, `src/ui/views/player_shell.rs`, `scripts/test-rife-live.ps1`, `ERR-32`):**
  - Eliminado `estimated-vf-fps` de `RifeLiveWatchdog` y del criterio de `scripts/test-rife-live.ps1` (en `mpv` permanecía en la tasa nominal `47,95` aunque la GPU no diera abasto).
  - Ahora vuelve automáticamente a `GPU Oversample` si, durante 5 s continuos, `time-pos` avanza menos del 85 % del tiempo real × `speed` o `frame-drop-count` crece de forma sostenida (sin condición de FPS), excluyendo pausa, saltos, buffering (`paused-for-cache`/`core-idle`) y fin de archivo (`eof-reached` / margen final de `duration`).

## [7.8.0] — 2026-12-26

### Novedades y mejoras
- **Suavizado de vídeo en `OtterSwiss Player` (`src/core/player/shaders.rs`, `src/ui/views/player_shell.rs`, `UI-31`, `UI-32`):**
  - Eliminado `OtterMotion FG` (`SmoothMode::OtterMotion`, presets `OtterMotionFg`, `OtterMotionPlusFsr`, `OtterMotionPlusAnime4k`, sus 3 shaders GLSL y su carga al arrancar) y los modos sobrantes `Linear`, `Bicubic` y `Sphinx`.
  - Simplificados los modos de suavizado a `Off`, `GPU Oversample` (`tscale=oversample`, por defecto y aplicado en `mpv` al iniciar con `interpolation=yes` y `video-sync=display-vdrop`, respetando `UI-28`/`UI-29`), `GPU Mitchell` y `RIFE NCNN (AI 2x)`.
  - Corregida la tecla `I` (`toggle-smooth`): ahora cicla solo `Off → Oversample → Mitchell → Off` pasando por `request_smooth`; `RIFE` se elige únicamente desde el selector con confirmación.
- **Interpolación local RIFE NCNN (`src/core/player/rife.rs`, `src/core/platform/{process,safe_fs}.rs`, `ERR-28`, `ERR-29`, `ERR-30`):**
  - Modo UHD automático (`-u`) en `rife-ncnn-vulkan` para vídeos `>= 2560×1440`.
  - Cálculo de FPS en fracción racional exacta (`24000/1001 → 48000/1001`, etc.) sin `clamp` que altere la duración, y extracción en CFR (`-fps_mode cfr -r <fps_origen>`) para evitar desfase A/V en vídeos VFR.
  - Asignación de `ffmpeg` y `rife-ncnn-vulkan` a un Job Object con `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` (termina ambos al cerrar el reproductor o cancelar), cancelación en extracción y ensamblado (`spawn` + `try_wait`), limpieza al inicio de carpetas `otterswiss_rife_*` de PIDs muertos y verificación previa de espacio libre en disco.
  - Salida en contenedor `.mkv` preservando audio, subtítulos y adjuntos del original, convirtiendo automáticamente pistas `mov_text` a `srt`.
- **RIFE en vivo dentro de `mpv` mediante VapourSynth portable (`src/core/player/rife_live.rs`, `src/core/player/rife_live.vpy`, `src/ui/views/player_shell.rs`, `scripts/ensure-vapoursynth.ps1`, `scripts/test-rife-live.ps1`, `UI-33`):**
  - Añadido `SmoothMode::RifeLive` en el selector del reproductor (sin alterar el ciclo de la tecla `I`: `Off → Oversample → Mitchell → Off`), con botón `720p` para interpolar a 720p y bloqueo automático en vídeos HDR.
  - Carga verificada de `vsscript.dll` exclusivamente desde `<exe>\vs\Lib\site-packages\vapoursynth\vsscript.dll` con `LoadLibraryExW` antes de activar `vf add @rife:vapoursynth=...`, alternando `hwdec=auto-copy-safe` + `GPU Oversample` (`display-vdrop`) mientras está activo y restaurando `hwdec=auto-safe` al salir.
  - Script `rife_live.vpy` con `misc.SCDetect` (`MiscFilters`), conversión a `RGBS`, `core.rife.RIFE(model_path=..., factor_num=2, sc=True)` y retorno a `YUV420P10` respetando la matriz de color vía `user-data`.
  - Watchdog en tiempo real: si `@rife` falla o la GPU no sostiene el doble de FPS varios segundos, quita el filtro, vuelve a `GPU Oversample` y avisa.
  - Scripts `scripts/ensure-vapoursynth.ps1` (versiones y SHA-256 fijados para Python 3.12.10 embeddable, VapourSynth R82 portable, MiscFilters R2, `librife_windows_x86-64.dll` `r9_mod_v33` y `rife-v4.6_ensembleFalse`) y `scripts/test-rife-live.ps1` para benchmarking en Windows, empaquetado de `<exe>\vs\` en `installer/otterswiss.iss` y `.github/workflows/release.yml`, y avisos en `THIRD_PARTY_NOTICES.md` y `licenses/`.
- **Ajustes al RIFE offline de respaldo (`src/core/player/rife.rs`, `src/ui/views/player_shell.rs`, `ERR-31`):**
  - Limpieza automática de carpetas temporales huérfanas `otterswiss_rife_*` al abrir el reproductor, y borrado del `.mkv` incompleto al cancelar o cerrar.
  - Al terminar RIFE offline, el resultado se reproduce con `GPU Oversample` en lugar de dejar la interpolación apagada.
  - Estimación previa de espacio en disco midiendo el tamaño real de una muestra de hasta 8 fotogramas extraídos (con respaldo por resolución si la muestra falla).
- **Documentación (`README*.md`, `docs/STORE-LISTINGS.md`):**
  - Eliminadas las referencias a `OtterMotion FG`, generación de fotogramas propia y `display-resample` en los 8 README y en las fichas de Microsoft Store.

## [7.7.0] — 2026-12-25

### Novedades y mejoras
- **Detección local y tarjeta «Suite Otter» en Herramientas + lanzamiento local desde `Ctrl+K` (`src/core/sys_tools.rs`, `src/ui/views/tools.rs`, `src/ui/i18n/tools.rs`, `src/ui/components/command_palette.rs`):**
  - Añadido `SuiteApp` (`OtterHtml`, `OtterOffice`), `candidate_suite_exe_paths`, `detect_suite_app` (validado con `canonical_dos_path` + `path_is_strictly_under` sobre `%LOCALAPPDATA%\Programs`, `Program Files` y `Program Files (x86)`, sin `unsafe`) y `open_or_download_suite_app` (lanza el ejecutable local si existe o abre el enlace oficial de descarga en OtterSolutions).
  - Añadida la tarjeta compacta `OtterSuiteCard` en **Herramientas** con estado (*Instalada* / *No instalada*) y botón **Abrir** / **Descargar** para **OtterHTML**, **OtterOffice** y **OtterSolutions**.
  - Añadido `PaletteAction::SuiteApp(SuiteApp)` en `CommandPalette` (`Ctrl+K`) para abrir **OtterHTML** y **OtterOffice** localmente cuando estén instaladas, o abrir su descarga oficial en caso contrario.
- **Exportar e importar preferencias en JSON (`src/core/prefs_backup/mod.rs`, `src/core/mod.rs`, `src/ui/views/settings.rs`, `src/ui/i18n/settings.rs`, `src/ui/i18n/mod.rs`, `src/ui/theme.rs`):**
  - Añadido el módulo `prefs_backup` para serializar, validar (aplicación `"OtterSwiss"`, `format: 1`, códigos de idioma y claves de tema válidos, límite seguro de tamaño), exportar de forma segura (`write_file_inside`) e importar (`read_bounded_bytes`) el archivo `otterswiss-settings.json`.
  - Añadida en **Configuración** la sección **Respaldo de configuración** con botones **Exportar configuración** (muestra la ruta guardada en un banner) e **Importar configuración** (valida y aplica idioma y tema en vivo), con textos completos en los 10 idiomas.

## [7.6.0] — 2026-12-25

### Novedades y mejoras
- **Hub de la suite Otter en `Ctrl+K` (`src/ui/components/command_palette.rs`, `src/ui/i18n/shell.rs`, `src/core/sys_tools.rs`):**
  - Añadidas 3 entradas rápidas al final del buscador `Ctrl+K` para abrir el portal oficial **OtterSolutions** y las secciones de descargas de **OtterHTML** y **OtterOffice** (`#app-OtterHTML`, `#app-OtterOffice`), con textos en los 10 idiomas y filtrado por palabras clave.
  - Añadido `open_external_url` en `src/core/sys_tools.rs` reutilizando `windows_dir()` y `explorer.exe` (solo URLs `https://`, sin `unsafe` ni dependencias nuevas).
- **Caché de binarios externos en CI (`.github/workflows/release.yml`):**
  - Añadido `actions/cache@v4` para cachear `target/release/libmpv-2.dll` y `target/release/rife` (RIFE + FFmpeg) con clave basada en `hashFiles('scripts/ensure-libmpv.ps1', 'scripts/ensure-rife.ps1')`.

## [7.5.0] — 2026-12-25

### Novedades y mejoras
- **Perfiles rápidos y registro de sesión en Herramientas (`src/ui/views/tools.rs`, `src/ui/i18n/tools.rs`, `src/ui/components/command_palette.rs`):**
  - Añadida la tarjeta **Perfiles rápidos** con acciones seguras de un clic reutilizando funciones existentes: limpieza rápida de temporales (`run_full_cleanup(24, false, …)` sin vaciar papelera), cambio a Plan Equilibrado / Máximo rendimiento y exportación de informe rápido JSON.
  - Añadido registro de sesión (últimas 6 acciones) compartido con las tarjetas de **Plan de energía** y **Menú contextual**, junto con botones rápidos para revertir el plan de energía o quitar el menú contextual (manteniendo `ConfirmDialog`).
  - Añadidas palabras clave de búsqueda (`perfiles`, `energia`, `historial`, `deshacer`, `informe`, etc.) para **Herramientas** en la paleta `Ctrl+K`.
- **Scripts de descarga más rápidos en CI (`scripts/ensure-rife.ps1`, `scripts/ensure-libmpv.ps1`):**
  - Añadido `$ProgressPreference = "SilentlyContinue"` en ambos scripts y extracción rápida con `[System.IO.Compression.ZipFile]::ExtractToDirectory` en `ensure-rife.ps1`, conservando intactas las URLs fijadas y las validaciones SHA-256.
- **Manifiesto WinGet y guía de publicación (`packaging/winget/Kurobanyi.OtterSwiss.yaml`, `docs/WINGET.md`):**
  - Añadido el manifiesto singleton `1.6.0` listo para rellenar el SHA-256 tras la release `v7.5.0` y la guía con los pasos de validación y envío a `microsoft/winget-pkgs`.

## [7.4.1] — 2026-12-25

### Correcciones
- **Menú contextual en instalaciones por usuario (`src/core/context_menu.rs`):**
  - Añadido soporte para registrar y desinstalar el menú contextual del Explorador en `HKCU\Software\Classes` (sin elevación) cuando OtterSwiss está instalado por usuario en `%LOCALAPPDATA%\Programs`.
  - Se mantiene `SEC-13` intacto: `HKLM` continúa restringido exclusivamente a instalaciones bajo `Program Files` / `Program Files (x86)` con elevación, y las copias portables fuera de esas dos rutas siguen rechazándose con un mensaje claro.

## [7.4.0] — 2026-12-25

### Novedades y mejoras
- **Buscador global con `Ctrl+K` (`src/ui/components/command_palette.rs`, `src/ui/app.rs`, `src/ui/document.rs`, `src/ui/i18n/shell.rs`, `assets/main.css`):**
  - Añadido diálogo `CommandPalette` accesible para saltar a cualquiera de las 14 secciones (`ActiveTab::ALL` + `Settings`), con normalización de mayúsculas/tildes, palabras clave en español/inglés, navegación con `ArrowUp`/`ArrowDown`/`Enter`/`Escape` y textos en los 10 idiomas.
  - Extraído `navigate_to_tab` en `src/ui/app.rs` (reutilizado por `SectionNav` y el buscador), añadido botón discreto en `TitleBar` con icono lupa y badge `Ctrl+K`, y registrado `COMMAND_PALETTE_SCRIPT` únicamente en `document_head()`.
- **Soporte ampliado a 10 idiomas (`src/ui/i18n/mod.rs`, `strings.rs`, `settings.rs`, `monitor.rs`, `shell.rs`, `multimedia.rs`, `cleaner.rs`):**
  - Añadidos **Lituano** (`Lang::Lt` / `lt` / `Lietuvių`) e **Hindi** (`Lang::Hi` / `hi` / `हिन्दी`) al enum `Lang`, `Lang::ALL`, `code()`, `native_name()`, `html_code()`, `t()` y a los catálogos multilingües (incluyendo los textos de `Ctrl+K` / `CommandPalette`).
  - Actualizados los tests unitarios de `i18n` para verificar los 10 idiomas (`diez_idiomas_completos_y_ciclo_cerrado`, `textos_completos` y `catalogos_completos_y_con_elipsis`).

## [7.3.2] — 2026-12-23

### Seguridad y legal
- **Versiones fijadas y verificación SHA-256 (`scripts/ensure-libmpv.ps1`, `scripts/ensure-rife.ps1`, `.github/workflows/release.yml`, `src/core/player/rife.rs`):**
  - Reemplazadas las descargas de `releases/latest` por URLs fijas verificadas con SHA-256 para `libmpv` (`2026-12-23-af4a2cd749`), `FFmpeg` (`n8.1.4-43-gfc652537fd`) y `RIFE` (`20221029`).
  - Eliminado `find_github_asset_url` en `rife.rs`; los temporales se borran ante error o cancelación y solo se extrae el subconjunto necesario de RIFE (`rife-ncnn-vulkan.exe`, `*.dll`, `LICENSE`, `rife-v4.6/`, `rife-anime/`).
- **Licencias y avisos (`licenses/`, `THIRD_PARTY_NOTICES.md`, `installer/otterswiss.iss`, `.github/workflows/release.yml`):**
  - Añadidos `licenses/LGPL-2.1.txt`, `LGPL-3.0.txt`, `GPL-3.0.txt` y `RIFE-MIT.txt` e incluidos junto a `LICENSE`, `PRIVACY.md` y `THIRD_PARTY_NOTICES.md` en el instalador y en el zip de Microsoft Store.
  - Reescrito `THIRD_PARTY_NOTICES.md` con versiones fijadas, hashes SHA-256 y atribución a AMD FidelityFX CAS (MIT).
- **Privacidad y etiquetas de shaders (`PRIVACY.md`, `src/ui/views/settings.rs`, `src/core/player/shaders.rs`, `README*.md`, `docs/STORE-LISTINGS.md`):**
  - Reescrito `PRIVACY.md` (ES/EN) enumerando todas las conexiones de salida reales y enlazado junto a `THIRD_PARTY_NOTICES.md` desde **Configuración**.
  - Actualizadas las etiquetas de presets integrados a «Estilo FSR» / «Estilo Anime4K».
- **Dependencias (`Cargo.lock`):**
  - Actualizados `serde_json` (`1.0.154` → `1.0.157`) y `serde`/`serde_core`/`serde_derive` (`1.0.229` → `1.0.230`) para resolver avisos de RustSec y crates *yanked*.

---

## [7.3.1] — 2026-12-06

### Novedades y mejoras
- **RIFE y FFmpeg integrados en la release (`.github/workflows/release.yml`, `installer/otterswiss.iss`, `scripts/ensure-rife.ps1`):**
  - Empaquetado automático de `rife-ncnn-vulkan.exe`, modelos (`rife-v4.6`, `rife-anime`) y `ffmpeg.exe` LGPL x64 dentro de la carpeta `rife\` del instalador y del paquete Store, evitando errores de permisos al intentar descargarlos en tiempo de ejecución.
- **Fichas de Microsoft Store (`docs/STORE-LISTINGS.md`):**
  - Añadidas las descripciones, características destacadas, novedades y términos de búsqueda para los 8 idiomas (`es`, `en`, `pt`, `fr`, `de`, `it`, `ja`, `zh`).

### Correcciones
- **Extractor de audio a FLAC (`src/core/player/extractor.rs`):**
  - Corregido el error `Canales de audio desconocidos` en archivos `.mp4` donde `symphonia` no expone `channels` o `sample_rate` a nivel de contenedor, activando automáticamente el respaldo PCM con `libmpv-2.dll`.

---

## [7.3.0] — 2026-12-06

### Novedades y mejoras
- **Visor y Editor 3D Offline (`src/core/viewer3d.rs`, `src/ui/views/viewer3d_panel.rs`, `src/core/cli.rs`):**
  - Ventana independiente (`--viewer3d` o al abrir `.stl`, `.obj`, `.glb`, `.gltf`) con renderizador WebGL2, cámara orbital, modos de sombreado (`Sólido`, `Alambre`, `Mixto`, `Rayos X`, `Normales`), grilla/ejes y estadísticas de malla.
  - Opciones de edición local (rotación X/Y/Z, escala uniforme, traslación, centrado en origen e inversión de normales) y botones **Guardar** (sobrescribe `.stl`/`.obj`) y **Guardar como…**.
- **Menú contextual y «Abrir con» de Windows (`src/core/context_menu.rs`, `installer/otterswiss.iss`, `docs/STORE.md`):**
  - Registro de `.stl`, `.obj`, `.glb` y `.gltf` en el menú contextual, `Applications\otter_swiss.exe\SupportedTypes`, `OpenWithList` y `OpenWithProgids` (`OtterSwiss.Mesh3D`).
- **Tema «Noche estrellada» (`src/ui/theme.rs`, `assets/main.css`):**
  - Nuevo tema nocturno con doble capa de estrellas animadas con parpadeo escalonado (`starry-blink-a` / `starry-blink-b`).
- **Orden en `Herramientas` (`src/ui/views/tools.rs`):**
  - Las herramientas nativas del sistema aparecen antes que la pestaña de App Store.
- **Documentación y flujo de Release (`.github/workflows/release.yml`, `README*.md`, `scripts/ensure-libmpv.ps1`):**
  - Las notas de cada GitHub Release ahora extraen únicamente la sección de la versión actual de `CHANGELOG.md`.
  - Actualizados `README.md` y `README.en.md` y generados los READMEs para los 6 idiomas adicionales (`pt`, `fr`, `de`, `it`, `ja`, `zh`).
  - Añadido `scripts/ensure-libmpv.ps1` y regla `.agents/rules/libmpv-test.md` para asegurar `libmpv-2.dll` en pruebas locales.

### Correcciones
- **Sincronización A/V en `OtterSwiss Player` (`UI-29`):** fijado `video-sync=audio` y desactivada la interpolación temporal en modos `OtterMotion`/`RifeNcnn`, evitando aceleración ~2× y desfase de audio, con registro en `docs/BUGS*.md` y test de regresión.

---

## [7.2.3] — 2026-12-06

### Novedades y mejoras
- **Limpieza profunda en `Limpiador` (`src/core/cleaner.rs`, `src/ui/views/cleaner.rs`):**
  - Añadidas cachés de shaders (`DirectX`, `NVIDIA DX/GL`, `AMD DX/DXC/Vulkan`) y limpieza cancelable de componentes `WinSxS` mediante `DISM /StartComponentCleanup`.
- **Planes de energía con respaldo (`src/core/optimize/power_plan.rs`, `src/ui/views/tools.rs`):**
  - Selector rápido en **Herramientas** para alternar entre *Equilibrado*, *Alto rendimiento* y *Máximo rendimiento*, guardando el plan previo para restaurarlo.
- **Firewall y disco en `Monitor` (`src/core/monitor/firewall.rs`, `src/ui/views/monitor.rs`):**
  - Bloqueo y desbloqueo de red por ejecutable desde el proceso seleccionado (`OtterSwiss-Block-…`), tercera gráfica en vivo de actividad de disco (`E/S`) y ordenamiento por columnas.
- **RIFE NCNN mejorado (`src/core/player/rife.rs`, `src/ui/views/player_shell.rs`):**
  - Progreso real por fotogramas con cancelación, selector de modelo (`rife-v4.6` / `rife-anime`) y descarga bajo demanda de `rife-ncnn-vulkan` + `ffmpeg.exe`.
- **`OtterSwiss Audio` (`src/core/audio/engine.rs`, `src/ui/views/audio_player.rs`):**
  - Botón `PIN` (*Always on Top*) y soporte global de teclas multimedia físicas (`Play/Pause`, `Stop`, `Next`, `Prev`).
- **Idiomas (`src/ui/i18n/`):**
  - Catálogos de `monitor`, `cleaner` y `multimedia` traducidos a los 8 idiomas (`ES`, `EN`, `PT`, `FR`, `DE`, `IT`, `JA`, `ZH`).

### Correcciones
- **Sincronización A/V en `OtterSwiss Player` (`UI-28`):** eliminado `swapchain-depth=3`, limitado `MPV_VIDEO_SYNC_MAX_CHANGE = "1"`, añadido `MPV_AUTOSYNC = "30"`, fijado `MPV_INTERPOLATION_THRESHOLD = "0.01"` y ajustado `OtterMotion` a `tscale=mitchell` para evitar ráfagas ~2× y desfase de audio, con registro en `docs/BUGS*.md` y test de regresión.

---

## [7.2.1] — 2026-12-05

### Correcciones
- **Monitor → Conexiones de red (`UI-27`):** corregido el panic `invalid key` en Dioxus cuando existen múltiples conexiones con el mismo protocolo, dirección local y PID, garantizando claves únicas por índice de fila en `src/ui/views/monitor.rs` con test de regresión y registro en `docs/BUGS*.md`.

---

## [7.2.0] — 2026-12-05

### Novedades
- **Monitor de procesos con gráficas en tiempo real y resaltado por proceso (`src/ui/views/monitor.rs`):**
  - Nuevas gráficas SVG en vivo (últimos 60 segundos) para **Uso de CPU (%)** y **Memoria RAM en uso**, junto a barras proporcionales instantáneas.
  - Al seleccionar un proceso en la tabla, se resalta sobre ambas gráficas su consumo histórico y actual, mostrando su porcentaje respecto al total del sistema.
- **Temas retro y visualizadores clásicos reactivos en `OtterSwiss Audio` (`src/ui/views/audio_player.rs`, `src/ui/document.rs`):**
  - 5 temas seleccionables y persistidos (`audio_skin.json`): Ámbar Clásico (`AMB`), Verde Fósforo (`MTX`), Azul Cobalto (`CBL`), Synthwave Violeta (`VPR`) y Hi-Fi Aluminio (`SLV`).
  - 4 visualizadores clásicos reactivos al audio (`audio_viz.json`): Barras con picos (`BAR`), Osciloscopio CRT (`OSC`), Espejo simétrico (`MIR`) y Vúmetro estéreo (`VU`).
- **Reglas de proyecto (`AGENTS.md`, `.agents/rules/commits.md`):**
  - Documentada la regla obligatoria de detallar qué cambió en cada commit y actualizar la documentación correspondiente.

---

## [7.1.1] — 2026-12-05

### Novedades y correcciones
- **Soporte ampliado a 8 idiomas en la interfaz:**
  - `Español`, `English`, `Português`, `Français`, `Deutsch`, `Italiano`, `日本語` y `中文` disponibles en el selector de **Configuración**, barra de título y reproductores (`src/ui/i18n/`).
- **Instaladores personalizados (`GitHub` vs `Microsoft Store` silencioso):**
  - Instalador de GitHub (`installer/otterswiss.iss`) personalizado con banner lateral y miniatura de la nutria (`assets/brand/wizard-banner.bmp`, `wizard-small.bmp`) y textos de bienvenida propios de `OtterSwiss`.
  - Edición Microsoft Store (`iscc /DStoreEdition installer\otterswiss.iss`) configurada para instalación silenciosa/desatendida (`OtterSwiss-Store-Setup-v7.1.1.exe`) además del paquete `.zip`.
- **Corrección del menú contextual «Reproducir con OtterSwiss» (`SYS-28`):**
  - Registradas las entradas `OtterSwissPlayer` (video) y `OtterSwissAudio` (audio y carpetas) también desde `src/core/context_menu.rs` y reforzado `otterswiss.iss` con `ChangesAssociations=yes`, `Applications\otterswiss-player.exe` y `OpenWithList`, con test de regresión.

---

## [7.1.0] — 2026-12-05

### Novedades y mejoras
- **Interpolación neuronal local `RIFE NCNN (AI 2x)` en `OtterSwiss Player`:**
  - Nuevo módulo `src/core/player/rife.rs` para interpolación offline al doble de FPS mediante `rife-ncnn-vulkan.exe` y `ffmpeg.exe`, generando archivos `<nombre> (RIFE 2x).mp4`.
  - Diálogo de confirmación previo con advertencia explícita sobre consumo de GPU, VRAM y energía, ocultando temporalmente la superficie nativa de video mientras el modal está abierto.
  - Avisos de licencias de terceros actualizados en `THIRD_PARTY_NOTICES.md` (`rife-ncnn-vulkan`, `ncnn`, `Practical-RIFE` y `FFmpeg`).
- **Balanceo de cargas CPU / GPU (8+ hilos y 6 GB VRAM):**
  - Reproducción configurada con `hwdec=auto-safe`, `gpu-api=d3d11`, `swapchain-depth=3`, `interpolation-threshold=0.01` y tope de hilos `vd-lavc-threads` para evitar saturación de CPU y stuttering.
  - Pipeline RIFE con detección automática de codificador por hardware (`h264_nvenc`, `h264_amf`, `h264_qsv`, con respaldo `libx264`), extracción `-hwaccel auto`, `-j 2:1:2`, tope de hilos de `ffmpeg` y prioridad `BELOW_NORMAL_PRIORITY_CLASS`.
- **Interfaz y accesibilidad:**
  - Ajustes visuales, contraste y foco accesible en `src/ui/document.rs` y `src/ui/i18n/multimedia.rs`.

---

## [7.0.0] — 2026-12-05

### Novedades y cambios mayores
- **Doble edición separada en compilación (`GitHub` vs `Microsoft Store`):**
  - **Build GitHub (por defecto):** mantiene el auto-actualizador nativo desde GitHub Releases y el instalador Inno Setup (`OtterSwiss-Setup-v7.0.0.exe`).
  - **Build Microsoft Store (`--features ms-store`):** excluye en tiempo de compilación todo el código, consultas de red e interfaz del auto-actualizador para recibir actualizaciones únicamente desde el canal de Microsoft Store (`OtterSwiss-Store-v7.0.0-x64.zip`).
  - Añadidos `installer/build-releases.ps1` y matriz dual en CI y `release.yml`.
- **Activación bilingüe completa (ES / EN) en toda la suite:**
  - Nuevo catálogo `src/ui/i18n/multimedia.rs` conectado en `OtterSwiss Audio`, `OtterSwiss Player`, paneles satélites (`eq_panel`, `extract_panel`) y mensajes de validación de entrada, con selector de idioma rápido en ambos reproductores y sincronización dinámica de `<html lang>`.
  - Etiquetas de navegación (`ShellStrings::page_labels`) y título nativo de ventana reactivos al cambio de idioma en tiempo real.
  - Mensajes de métricas, deriva (*drift*), perfiles y diagnósticos completamente localizados y reactivos (`Msg::new`) e instalador `otterswiss.iss` bilingüe mediante `[CustomMessages]`.
- **Endurecimiento de seguridad y calidad:**
  - `metrics.rs`: gestión RAII con `SafeHandle` sobre `CreateToolhelp32Snapshot` y persistencia protegida anti-junctions (`SEC-19`) mediante `safe_fs::{read_bounded_bytes, write_file_inside}`.
  - `hash.rs`: lectura única sobre el descriptor abierto para eliminar la ventana TOCTOU entre `metadata` y `open`.
  - `profiles.rs`: límite de tamaño (`MAX_PROFILE_BYTES`) con lectura acotada en importación de perfiles JSON.
  - `cleaner.rs`, `player.rs` y `tools.rs`: orden canónico, reutilización de `VIDEO_EXTENSIONS` y `aria-label` accesible en el verificador de hash.

---

## [6.4.0] — 2026-12-05

### Novedades
- **Compatibilidad con Microsoft Store (MSIX):**
  - Detección automática de identidad de paquete (`GetCurrentPackageFullName`), desactivación del auto-actualizador de GitHub en paquetes Store, panel de diagnóstico en Configuración y documentación de exclusiones HKCU en `docs/STORE.md`.
- **Ajustes opcionales (*Opt-in*) ampliados por categoría (`src/core/optimize`):**
  - 8 categorías en el Dashboard: Privacidad, Explorador, Teclado, Energía, Windows Update, Seguridad (con aviso de compatibilidad), Servicios opcionales (con bloqueo automático de `Spooler` si hay impresoras) y Tareas programadas de telemetría vía COM (`ITaskService`), todo respaldado en `backup.json` con rollback global.
- **Perfiles JSON y CLI sin ventana:**
  - Exportación e importación de perfiles JSON validados contra la whitelist, presets (`gaming`, `privacy`, `laptop`) y comandos `--list-profiles` y `--apply <perfil|ruta.json>`.
- **Métricas antes/después y detección de deriva (*drift*):**
  - Captura de Evento 100 (tiempo de arranque), RAM y procesos (`snapshots.json`), y detección de cambios revertidos externamente (p. ej. por Windows Update) con reaplicado en un clic.
- **Red, Limpieza y Herramientas:**
  - **DNS sobre HTTPS (DoH):** soporte en Windows 11 (`netsh dns add encryption`) para Cloudflare, Quad9 y Google.
  - **Limpieza semanal programada:** tarea segura (> 24 h, sin Papelera) los domingos a las 03:00 (`--weekly-clean`).
  - **Diagnóstico e informe del sistema:** eventos de los últimos 30 días (Kernel-Power 41, BugCheck 1001), reporte de batería (`powercfg /batteryreport`) e informe exportable JSON/HTML sin PII ni números de serie.
  - **Verificador de Hash:** cálculo por flujo SHA-256 / SHA-512 y comparación con firma esperada.
- **Documentación:** diseño para migración de `core_text.rs` a traducciones por ID en `docs/I18N-CORE-TEXT.md`.

---

## [6.3.1] — 2026-12-02

### Correcciones
- **Archivador (`src/core/archive/staging.rs`, `src/core/security/acl.rs`):**
  - Corregido el fallo de extracción desde el menú contextual de Windows (error `0x8007051B`, `ERROR_INVALID_OWNER`): el proceso sin elevar no puede asignar «Administradores» como dueño de la carpeta temporal. Sin elevación el staging es ahora una carpeta normal del usuario; con elevación sigue siendo solo para administradores.
  - Si `create_admin_only_dir` falla por falta de elevación, el error se muestra como «se requieren privilegios de administrador» en lugar de «descarga o firma no confiable».
- **Calidad y CI:** formato (`cargo fmt`) corregido en `acl.rs`.

---

## [6.3.0] — 2026-12-02

### Novedades
- **Panel de Salud y Reparación del Sistema (`Herramientas` / `src/core/repair.rs`):**
  - **Puntos de restauración nativos Win32:** Creación directa con `srclient.dll` (`SRSetRestorePointW`) sin ventanas de PowerShell emergentes ni retrasos, alertando si la Protección del sistema está desactivada en Windows.
  - **Reparación de imagen y archivos del sistema:** Comprobación y restauración con `DISM /CheckHealth`, `DISM /RestoreHealth` y `SFC /scannow` con consola de salida integrada en tiempo real.
  - **Restablecimiento de red y diagnóstico:** Ejecución de `netsh winsock reset` + `ipconfig /flushdns` y diagnóstico de reposo con `powercfg /requests` para detectar qué programas o controladores impiden que el equipo se suspenda.
- **Ajustes Opcionales (*Opt-in*) en el Dashboard (`src/core/optimize`):**
  - Nueva sección interactiva en el Dashboard con lectura de estado en vivo desde el Registro de Windows.
  - Activación y reversión individualizada con respaldo automático en `backup.json`:
    - **Explorador y Windows 11:** Menú contextual clásico de Windows 11 sin pulsar «Mostrar más opciones», ver extensiones de archivo, ver archivos ocultos, abrir en «Este equipo», alinear barra de tareas a la izquierda y ocultar el botón de Chat.
    - **Rendimiento visual:** Desactivar animaciones de la barra de tareas en equipos modestos.
    - **Privacidad y Windows Update:** Desactivar Windows Recall / análisis de datos de IA, ocultar recomendaciones patrocinadas en Inicio y excluir drivers automáticos en actualizaciones de calidad de Windows Update (`ExcludeWUDriversInQualityUpdate`).
    - **Almacenamiento y Red:** Ampliar caché de tabla MFT en RAM (`NtfsMemoryUsage=2`), desactivar nombres cortos 8.3 heredados (`NtfsDisable8dot3NameCreation=1`), no cachear fallos temporales de DNS (`NegativeCacheTime=0`), limitar Delivery Optimization a red local (LAN) y desactivar estrangulamiento energético EcoQoS en equipos de escritorio (`PowerThrottlingOff=1`).
- **Limpieza de Interfaz y Catálogo:**
  - Ocultada la pestaña de compresión/descompresión de la barra de navegación principal: la funcionalidad de archivo se mantiene de forma limpia y exclusiva desde el menú contextual de Windows (`MiniArchiveView`).
  - Eliminado `TreeSize Free` del catálogo de la tienda de aplicaciones al estar completamente reemplazado por el módulo nativo de análisis de espacio en disco de OtterSwiss.

---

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
