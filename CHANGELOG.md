# Changelog — OtterSwiss

## [6.2.0] — 2026-12-01

### Novedades
- **Reproductor de Música Retro Clásico (`otterswiss-audio.exe`, `src/bin/audio.rs`, `src/core/audio`):**
  - **Ventana modular compacta ultra ligera (< 15 MB RAM):** Arranque instantáneo independiente de la suite principal y desacoplado del reproductor de video.
  - **Pantalla LCD / LED en Ámbar Cálido (`#ffb000`):** Marquesina de texto animada con desplazamiento continuo del título y artista, reloj digital retro de tiempo transcurrido, y badges técnicos en tiempo real (`KBPS`, `KHZ`, `STEREO/MONO` y formato).
  - **Analizador de Espectro Dinámico (16 Bandas SVG):** Visualizador de barras rítmicas con caída gravitacional suave y retención de picos (*Peak Hold*) sin estilos inline para máxima aceleración gráfica.
  - **Consola de Control Táctil:** Botones clásicos (Anterior, Play, Pausa, Stop, Siguiente, Abrir archivo/carpeta), deslizador de búsqueda milimétrico, potenciómetro de **Volumen** (0–130%) y **Balance Estéreo** (L / Centro / R).
  - **Ecualizador de 10 Bandas Acoplable (`EQ`):** Drawer expandible para moldear las frecuencias de `31 Hz` a `16 kHz` en tiempo real mediante filtros paramétricos de alta fidelidad.
  - **Lista de Reproducción Acoplable (`PL`):** Drawer con soporte para añadir canciones o carpetas completas, cambio instantáneo de pista con doble clic, botón de limpieza rápida y persistencia en `%APPDATA%\OtterSwiss\audio_prefs.json`.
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
- **Ecualizador Vertical de 10 Bandas (`--eq-panel`, `src/ui/views/eq_panel.rs`):**
  - Ventana flotante dedicada (`470×275`, WebView2 aislado) con 10 deslizadores verticales (`31 Hz`–`16 kHz`, `±12 dB`), guía de `0 dB`, 4 presets (`Plano`, `Bass`, `Cine`, `Voz`), persistencia en `%APPDATA%\OtterSwiss\eq_profile.json` y aplicación en vivo mediante filtros paramétricos calibrados (`width_type=q:width=1.41` + `alimiter=limit=0.95`).
- **Extractor de Audio a FLAC (`--extract-panel`, `src/core/player/extractor.rs` y `src/ui/views/extract_panel.rs`):**
  - Extracción por rango de tiempo con estimación de peso y salida `.flac` sin colisiones de nombre.
  - Motor principal puro en Rust con `symphonia` + `hound` (MP4/M4V/MOV/MKV/WEBM), respaldo automático PCM vía `libmpv` para códecs propietarios o contenedores AVI/FLV/WMV, codificación mediante `flacx` y limpieza garantizada del `.wav` temporal.