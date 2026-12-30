<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v8.2.0</h1>
  <p><strong>Suite portable de optimización, diagnóstico, reparación, utilidades nativas, visor 3D y reproductores multimedia (video por GPU y música retro) para Windows 10 / 11 (x64)</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-8.2.0-informational" alt="Version 8.2.0" />
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>Idioma:</strong> Español | <a href="README.en.md">English</a> | <a href="README.pt.md">Português</a> | <a href="README.fr.md">Français</a> | <a href="README.de.md">Deutsch</a> | <a href="README.it.md">Italiano</a> | <a href="README.ja.md">日本語</a> | <a href="README.zh.md">中文</a></p>
</div>

---

## ⚡ ¿Qué es OtterSwiss?

**OtterSwiss** es una suite de mantenimiento, diagnóstico y multimedia para Windows escrita íntegramente en **Rust** (Edición 2024) con interfaz frameless moderna en **Dioxus 0.7**.

A diferencia de utilidades basadas en scripts opacos de PowerShell o ajustes «placebo», OtterSwiss opera mediante **llamadas nativas a la API Win32**, transacciones atómicas con **Rollback** obligatorio y arquitecturas seguras frente a condiciones de carrera (anti-TOCTOU).

Se distribuye en **dos ediciones compiladas por separado**: **GitHub** (instalador tradicional con auto-actualizador verificado) y **Microsoft Store** (`--features ms-store`, sin auto-actualizador propio para delegar las actualizaciones al canal oficial de la Store). En cada release de GitHub se publican 3 archivos:
- `OtterSwiss-Setup-vX.Y.Z.exe`: instalador estándar de Windows con auto-actualizador de GitHub.
- `OtterSwiss-Store-Setup-vX.Y.Z.exe`: instalador silencioso compilado con `--features ms-store` (sin auto-actualizador, pensado para generar el paquete MSIX).
- `OtterSwiss-Store-vX.Y.Z-x64.zip`: archivo portable/empaquetado de la edición Store (`exe` + `libmpv-2.dll` + avisos legales) para empaquetado MSIX o distribución sin ejecutar el instalador.

El proyecto se distribuye como **tres ejecutables** independientes:

| Ejecutable | Función |
|---|---|
| `otter_swiss.exe` | Suite principal (optimización, herramientas, diagnóstico, visor/editor 3D y utilidades). |
| `otterswiss-player.exe` | Reproductor de video por GPU con shaders, ecualizador y extractor FLAC. |
| `otterswiss-audio.exe` | Reproductor de música retro con analizador de espectro, ecualizador y lista de reproducción. |

Al abrir un archivo de video, audio o modelo 3D (`.stl`, `.obj`, `.glb`, `.gltf`), `otter_swiss.exe` lo detecta y abre directamente el reproductor satélite o la ventana independiente del visor 3D sin cargar la suite completa. La interfaz incluye buscador global con **`Ctrl+K`**, **10 idiomas** (ES, EN, PT, FR, DE, IT, JA, ZH, LT, HI) y temas visuales incluyendo **Noche estrellada** con cielo animado.

---

## 🚀 Módulos y Capacidades

### 1. 🛡️ Panel de Optimización Transaccional
* **Perfiles adaptativos:** Detección de hardware (`LowEnd`, `MidRange`, `HighEnd`) y distinción automática entre PC de escritorio y portátil.
* **Respaldo atómico obligatorio (`backup.json`):** Todo cambio en el Registro o servicios se guarda antes con `sync_all()`. Permite reversión completa en cualquier momento o con `--rollback`.
* **Detección de reinicio pendiente:** Aviso nativo si Windows requiere reiniciar para consolidar cambios.
* **Ajustes opcionales (*opt-in*) con estado en vivo:** Sección interactiva del Dashboard que lee el estado actual desde el Registro de Windows. Cada ajuste se activa y se revierte de forma individual, con respaldo automático en `backup.json`:
  * **Explorador y Windows 11:** menú contextual clásico sin «Mostrar más opciones», extensiones de archivo visibles, archivos ocultos visibles, abrir el Explorador en «Este equipo», barra de tareas alineada a la izquierda y botón de Chat oculto.
  * **Rendimiento visual:** desactivar las animaciones de la barra de tareas en equipos modestos.
  * **Privacidad y Windows Update:** desactivar Windows Recall / análisis de datos de IA, ocultar recomendaciones patrocinadas del menú Inicio y excluir drivers automáticos de las actualizaciones de calidad (`ExcludeWUDriversInQualityUpdate`).
  * **Almacenamiento y red:** ampliar la caché de la tabla MFT en RAM (`NtfsMemoryUsage=2`), desactivar los nombres cortos 8.3 heredados (`NtfsDisable8dot3NameCreation=1`), no cachear fallos temporales de DNS (`NegativeCacheTime=0`), limitar Delivery Optimization a la red local y desactivar el estrangulamiento energético EcoQoS en equipos de escritorio (`PowerThrottlingOff=1`).

### 2. 🔍 Inspector Nativo de Hardware y Salud de Discos (S.M.A.R.T. / NVMe)
* **CPU:** Marca, modelo, familia, stepping, conjuntos de instrucciones y distinción física de **P-Cores vs. E-Cores** con `__cpuid` y `GetLogicalProcessorInformationEx`.
* **Placa / BIOS / RAM:** Lectura directa de la tabla SMBIOS (`RSMB`) con `GetSystemFirmwareTable` (capacidad, fabricante, velocidad MT/s y voltaje por ranura).
* **GPU:** Enumeración física vía DXGI (`IDXGIFactory1`), filtrando adaptadores virtuales o emulados.
* **Salud S.M.A.R.T. / NVMe nativa:** Lectura de NVMe Health Log (`Log Page 0x02`) y atributos ATA S.M.A.R.T. con veredicto (`Bien` / `Atención` / `Crítico` / `No disponible`) y regla explicada.

### 3. 🌡️ Monitor Térmico en Tiempo Real
* Lectura de temperatura en discos NVMe/SSD (`STORAGE_TEMPERATURE_DATA_DESCRIPTOR`), GPUs NVIDIA (`nvml.dll`), GPUs AMD (`atiadlxx.dll`), zonas ACPI y puente WMI para LibreHardwareMonitor/OpenHardwareMonitor.

### 4. 🧹 Limpiador Seguro del Sistema
* Mitigación anti-TOCTOU operando exclusivamente por `HANDLE` (`FILE_FLAG_BACKUP_SEMANTICS`). Limpia temporales, cachés, descargas de Windows Update (con el servicio detenido) y papelera sin tocar Prefetch.

### 5. 🔲 Debloater Seguro de Windows
* Desaprovisionamiento AppX/UWP (`CREATE_NO_WINDOW`) y ajustes de privacidad con respaldo en `debloat_backup.json` y restauración en 1 clic.

### 6. 🌐 Optimizador de Red y DNS
* Medición de latencia en vivo (Ping ICMP/TCP:53) y aplicación tipada con `SetInterfaceDnsSettings` y purga `DnsFlushResolverCache`.

### 7. 📦 App Store y Runtimes
* Catálogo curado de apps de escritorio verificadas por SHA-256 / Authenticode, más apps UWP de Windows restauradas vía `winget msstore`, con des-elevación de token (`DuplicateTokenEx`).
* El analizador de espacio nativo (módulo 12) reemplaza a TreeSize Free, que ya no forma parte del catálogo.

### 8. 🗑️ Desinstalador Profundo
* Inventario `HKLM`/`HKCU`, cálculo de tamaño en disco y escaneo/limpieza de residuos con copia previa en `RegBackups`.

### 9. 🗜️ Archivador Open-Source
* **OtterUnrar v1.0.0** extrae y verifica grupos RAR independientes con hasta ocho trabajadores, activa aceleración SIMD/criptográfica (`aes`, `cbc`, `crc32fast`, `sha2`, `blake2s_simd`) con `opt-level = 3`, elimina `sync_all()` por archivo manteniendo *staging* atómico y soporta archivos RAR con contraseña (incluyendo cabeceras cifradas `-hp`). [Prueba reproducible](scripts/bench-rar.py).
* Compresión y extracción nativa para **ZIP**, **7Z** y **TAR.GZ**.
* Se usa de forma exclusiva desde el **menú contextual de Windows**, con mini-ventana de progreso (`MiniArchiveView`); ya no ocupa una pestaña en la barra de navegación principal.

### 10. 🔄 Auto-Actualizador de GitHub Releases
* Consulta HTTPS nativa y descarga verificada con barra de progreso.

### 11. 🚀 Gestor de Programas de Inicio
* Claves `Run`/`RunOnce`, carpetas Startup (`.lnk` vía COM `IShellLinkW`), tareas programadas (`ITaskService`), servicios (`SCM`), activación no destructiva (`StartupApproved`), firma Authenticode y vista previa (*dry run*).

### 12. 📊 Analizador de Espacio y Duplicados
* Escaneo paralelo cancelable omitiendo reparse points (`FILE_ATTRIBUTE_REPARSE_POINT`), vista lista + **Treemap**, detección de duplicados en 3 etapas (tamaño → hash 16 KB → SHA-256) y borrado exclusivo a la Papelera (`FOF_ALLOWUNDO`).

### 13. 📈 Monitor de Procesos y Conexiones en Vivo
* Muestreo diferencial de CPU %, RAM (*Working Set*) y tasa I/O de disco, protección anti-BSoD de procesos críticos del sistema y tabla de sockets TCP/UDP IPv4/IPv6 cruzada con el proceso dueño.

### 14. 🎬 Reproductor Satélite GPU, Shaders, EQ y Extractor FLAC (`otterswiss-player.exe`)
* **Binario satélite desacoplado:** Se abre desde el menú contextual de Windows sobre archivos de video sin cargar la suite principal. Registra asociaciones por extensión y `Applications\otterswiss-player.exe` con `OpenWithList`, de modo que aparece directamente en **«Abrir con»** de Windows 11 sin pulsar «Mostrar más opciones».
* **Ventana OtterSwiss + `libmpv` por GPU (`--wid`):** Carga dinámica de `libmpv-2.dll`, `vo=gpu-next,gpu` y `hwdec=auto-safe` con controles nativos y persistencia de volumen y silencio en `player_prefs.json`.
* **Pantalla completa interactiva:** Se entra y se sale con `F`, doble clic o `Esc`. La barra inferior se oculta tras 2,5 s de inactividad y reaparece al mover el ratón, recalculando la geometría de la subventana Win32 sin parpadeos.
* **SmoothMotion por GPU y RIFE local (en vivo y offline):** Suavizado temporal en vivo con `libmpv` (`Off`, `GPU Oversample` por defecto con `video-sync=display-vdrop`, y `GPU Mitchell`, ciclando con `I`), modo **RIFE en vivo** dentro de `mpv` mediante VapourSynth portable (`<exe>\vs\`, sin escribir en disco, RIFE 4.17 Lite a 60 FPS para fuentes CFR de 23,976/24/25/29,97/30 FPS, salida del tamaño original e inferencia adaptativa de 810p, 768p y 720p para los cuadros nuevos. FSR 1.0 EASU + RCAS integrado en el motor Vulkan (botón FSR Vulkan opcional, incluido desde v8.1.0, validado a 810p en RX 7600 durante 20 s); vuelve a bicúbico ante sobrecarga o ausencia del complemento ([estado](docs/rife-vulkan-fsr.md)). El botón 720p limita toda la salida. En HDR o ante sobrecarga persistente se usa Oversample) e interpolación neuronal offline 2× opcional con **RIFE NCNN (Vulkan)** desde el selector, con confirmación, cancelación en todas las fases, estimación real de espacio por muestra, limpieza de temporales/MKV incompletos, preservación de subtítulos/adjuntos en `.mkv` y modo UHD automático (`-u`) en 1440p/4K.
* **Upscaler GPU y Shaders GLSL:** Escalado espacial (`Lanczos`, `Spline36`, `Catmull-Rom`) y presets integrados **estilo FSR (EASU + CAS, fórmula inspirada en AMD FidelityFX CAS, MIT)** y **estilo Anime4K (Fast / HQ)**, con soporte automático para `.glsl` propios en `shaders\`.
* **Ecualizador de 10 bandas (`G`) y Extractor FLAC (`E`):** Ventanas flotantes aisladas comunicadas por Named Pipe seguro por PID (`SDDL` dueño+SYSTEM). El ecualizador es una consola vertical (`31 Hz`–`16 kHz`, ±12 dB) con guía de 0 dB y presets `Plano`, `Bass`, `Cine` y `Voz`. La extracción usa `symphonia` + `hound` (con respaldo PCM de `libmpv` para códecs propietarios y contenedores AVI/FLV/WMV), por rango de tiempo con estimación de peso, codificada con `flacx`.

### 15. 🧰 Salud y Reparación del Sistema (pestaña `Herramientas`)
* **Puntos de restauración nativos:** Creación directa con `srclient.dll` (`SRSetRestorePointW`), sin ventanas de PowerShell ni retrasos, con aviso si la Protección del sistema está desactivada en Windows.
* **Reparación de imagen y archivos del sistema:** `DISM /CheckHealth`, `DISM /RestoreHealth` y `SFC /scannow` con consola de salida integrada en tiempo real.
* **Red y reposo:** `netsh winsock reset` + `ipconfig /flushdns`, y diagnóstico con `powercfg /requests` para detectar qué programas o controladores impiden que el equipo se suspenda.

### 16. 🎵 Reproductor de Música Retro (`otterswiss-audio.exe`)
* **Ventana modular compacta**, independiente de la suite principal y del reproductor de video.
* **Pantalla LCD / LED en ámbar cálido (`#ffb000`):** marquesina animada de título y artista, reloj digital de tiempo transcurrido y *badges* técnicos en tiempo real (`KBPS`, `KHZ`, `STEREO/MONO` y formato).
* **Analizador de espectro de 16 bandas (SVG)** con caída gravitacional suave y retención de picos (*Peak Hold*).
* **Consola de control:** Anterior, Play, Pausa, Stop, Siguiente, abrir archivo o carpeta, deslizador de búsqueda, **Volumen** (0–130 %) y **Balance estéreo** (L / Centro / R).
* **Ecualizador de 10 bandas acoplable (`EQ`)** de `31 Hz` a `16 kHz` con filtros paramétricos en tiempo real, y **lista de reproducción acoplable (`PL`)** con archivos o carpetas completas, cambio de pista con clic y limpieza rápida.
* **Aleatorio (`SHF`), Repetir (`RPT`) y `+ CARPETA`**, con avance automático a la siguiente pista y redimensionado de la ventana al desplegar los paneles.
* **Persistencia** de preferencias y lista en `%APPDATA%\OtterSwiss\audio_prefs.json`.
* **Integración en Windows:** el instalador (Inno Setup, `otterswiss.iss`) ofrece *«Reproducir con OtterSwiss Audio»* y la asociación en «Abrir con» para `.mp3`, `.flac`, `.wav`, `.aac`, `.m4a`, `.ogg`, `.opus` y `.wma`.

### 17. 🧊 Visor y Editor 3D Offline (`--viewer3d`)
* **Ventana independiente y sin conexión:** Se abre desde la pestaña `Herramientas`, mediante `--viewer3d` o al abrir directamente archivos `.stl` (ASCII y binario), `.obj`, `.glb` y `.gltf` desde Windows («Abrir con» o menú contextual).
* **Motor WebGL2 interactivo:** Cámara orbital (arrastrar para rotar, clic derecho para desplazar, rueda para zoom), modos de sombreado (`Sólido`, `Alambre`, `Mixto`, `Rayos X`, `Normales`), grilla y ejes XYZ configurables, y panel de estadísticas (vértices, triángulos, dimensiones).
* **Edición y exportación local:** Rotación (X/Y/Z), escala uniforme, traslación, centrado en el origen, inversión de normales y guardado directo (**Guardar** sobrescribe `.stl`/`.obj` abierto; **Guardar como…** exporta a `.stl` binario o `.obj`).

---

## 🛡️ Filosofía Anti-Placebo

Por diseño, OtterSwiss **NO**:
- Desactiva la compresión de memoria (`MemoryCompression`) ni el archivo de paginación (`pagefile.sys`).
- Altera `HPET` / `useplatformclock` ni degrada el TCP Auto-Tuning.
- Deshabilita Windows Defender ni rompe Windows Update.

El perfil automático solo incluye ajustes con base documentada. Todo lo demás es **opcional (*opt-in*)**, individual y reversible.

---

## 🛠️ Compilación y Desarrollo

### Requisitos:
* [Rust](https://rustup.rs/) (versión 1.93 o superior, toolchain `stable-x86_64-pc-windows-msvc`).
* `libmpv-2.dll` (build **LGPL x64** de [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake)) colocada junto al ejecutable (`target\debug\` o `target\release\`) para usar `otterswiss-player.exe` y `otterswiss-audio.exe`.
* [Inno Setup 6+](https://jrsoftware.org/isdl.php) (opcional, para generar el instalador).

```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

La compilación genera `otter_swiss.exe`, `otterswiss-player.exe` y `otterswiss-audio.exe` en `target\release\`.

---

## 📄 Licencia

Distribuido bajo licencia [MIT](LICENSE).
