<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v6.0</h1>
  <p><strong>Suite portable de optimización, diagnóstico, utilidades nativas y reproductor multimedia por GPU para Windows 10 / 11 (x64)</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>Idioma:</strong> Español | <a href="README.en.md">English</a></p>
</div>

---

## ⚡ ¿Qué es OtterSwiss?

**OtterSwiss** es una suite de mantenimiento, diagnóstico y multimedia para Windows escrita íntegramente en **Rust** (Edición 2024) con interfaz frameless moderna en **Dioxus 0.7**.

A diferencia de utilidades basadas en scripts opacos de PowerShell o ajustes «placebo», OtterSwiss opera mediante **llamadas nativas a la API Win32**, transacciones atómicas con **Rollback** obligatorio y arquitecturas seguras frente a condiciones de carrera (anti-TOCTOU).

---

## 🚀 Módulos y Capacidades

### 1. 🛡️ Panel de Optimización Transaccional
* **Perfiles adaptativos:** Detección de hardware (`LowEnd`, `MidRange`, `HighEnd`) y distinción automática entre PC de escritorio y portátil.
* **Respaldo atómico obligatorio (`backup.json`):** Todo cambio en el Registro o servicios se guarda antes con `sync_all()`. Permite reversión completa en cualquier momento o con `--rollback`.
* **Detección de reinicio pendiente:** Aviso nativo si Windows requiere reiniciar para consolidar cambios.

### 2. 🔍 Inspector Nativo de Hardware y Salud de Discos (S.M.A.R.T. / NVMe)
* **CPU:** Marca, modelo, familia, stepping, conjuntos de instrucciones y distinción física de **P-Cores vs. E-Cores** con `__cpuid` y `GetLogicalProcessorInformationEx`.
* **Placa / BIOS / RAM:** Lectura directa de la tabla SMBIOS (`RSMB`) con `GetSystemFirmwareTable` (capacidad, fabricante, velocidad MT/s y voltaje por ranura).
* **GPU:** Enumeración física vía DXGI (`IDXGIFactory1`), filtrando adaptadores virtuales o emulados.
* **Salud S.M.A.R.T. / NVMe nativa:** Lectura de NVMe Health Log (`Log Page 0x02`) y atributos ATA S.M.A.R.T. con veredicto transparente (`Bien` / `Atención` / `Crítico` / `No disponible`) y regla explicada.

### 3. 🌡️ Monitor Térmico en Tiempo Real
* Lectura de temperatura en discos NVMe/SSD (`STORAGE_TEMPERATURE_DATA_DESCRIPTOR`), GPUs NVIDIA (`nvml.dll`), GPUs AMD (`atiadlxx.dll`), zonas ACPI y puente WMI para LibreHardwareMonitor/OpenHardwareMonitor.

### 4. 🧹 Limpiador Seguro del Sistema
* Mitigación anti-TOCTOU operando exclusivamente por `HANDLE` (`FILE_FLAG_BACKUP_SEMANTICS`). Limpia temporales, cachés, descargas de Windows Update (con el servicio detenido) y papelera sin tocar Prefetch.

### 5. 🔲 Debloater Seguro de Windows
* Desaprovisionamiento AppX/UWP (`CREATE_NO_WINDOW`) y ajustes de privacidad con respaldo en `debloat_backup.json` y restauración en 1 clic.

### 6. 🌐 Optimizador de Red y DNS
* Medición de latencia en vivo (Ping ICMP/TCP:53) y aplicación tipada con `SetInterfaceDnsSettings` y purga `DnsFlushResolverCache`.

### 7. 📦 App Store y Runtimes
* Catálogo curado de 50 apps (35 de escritorio verificadas por SHA-256 / Authenticode + 15 UWP vía `winget msstore`) con des-elevación de token (`DuplicateTokenEx`).

### 8. 🗑️ Desinstalador Profundo
* Inventario `HKLM`/`HKCU`, cálculo de tamaño en disco y escaneo/limpieza de residuos con copia previa en `RegBackups`.

### 9. 🗜️ Archivador Open-Source
* Compresión y extracción nativa para **ZIP**, **7Z** y **TAR.GZ** integrada en el menú contextual con mini-ventana de progreso.

### 10. 🔄 Auto-Actualizador de GitHub Releases
* Consulta HTTPS nativa y descarga verificada con barra de progreso.

### 11. 🚀 Gestor de Programas de Inicio
* Claves `Run`/`RunOnce`, carpetas Startup (`.lnk` vía COM `IShellLinkW`), tareas programadas (`ITaskService`), servicios (`SCM`), activación no destructiva (`StartupApproved`), firma Authenticode y vista previa (*dry run*).

### 12. 📊 Analizador de Espacio y Duplicados
* Escaneo paralelo cancelable omitiendo reparse points (`FILE_ATTRIBUTE_REPARSE_POINT`), vista lista + **Treemap**, detección de duplicados en 3 etapas (tamaño → hash 16 KB → SHA-256) y borrado exclusivo a la Papelera (`FOF_ALLOWUNDO`).

### 13. 📈 Monitor de Procesos y Conexiones en Vivo
* Muestreo diferencial de CPU %, RAM (*Working Set*) y tasa I/O de disco, protección anti-BSoD de procesos críticos del sistema y tabla de sockets TCP/UDP IPv4/IPv6 cruzada con el proceso dueño.

### 14. 🎬 Reproductor Satélite GPU, Shaders, EQ y Extractor FLAC (`otterswiss-player.exe`)
* **Binario satélite desacoplado:** Se abre desde el menú contextual de Windows sobre archivos de video sin cargar la suite principal ni sus utilidades.
* **Ventana OtterSwiss + `libmpv` por GPU (`--wid`):** Carga dinámica de `libmpv-2.dll`, `vo=gpu-next,gpu` y `hwdec=auto-safe` con controles nativos, barra auto-ocultable en pantalla completa (`F` / `Esc`) y persistencia de volumen en `player_prefs.json`.
* **SmoothMotion 60–120 Hz (sin IA):** 5 niveles en vivo por GPU (`Off`, `GPU Linear`, `GPU Mitchell`, `GPU Bicubic` y `GPU Ultra Sphinx`).
* **Upscaler GPU y Shaders GLSL:** Escalado espacial (`Lanczos`, `Spline36`, `Catmull-Rom`) y presets integrados para **AMD FSR (EASU + CAS)** y **Anime4K (Fast / HQ / +FSR)**, con soporte automático para `.glsl` propios en `shaders\`.
* **Ecualizador de 10 bandas (`G`) y Extractor FLAC (`E`):** Ventanas flotantes aisladas comunicadas por Named Pipe seguro por PID (`SDDL` dueño+SYSTEM). Extracción directa con `symphonia` + `hound` (y respaldo PCM de `libmpv`) codificada con `flacx`.

---

## 🛡️ Filosofía Anti-Placebo

Por diseño, OtterSwiss **NO**:
- Desactiva la compresión de memoria (`MemoryCompression`) ni el archivo de paginación (`pagefile.sys`).
- Altera `HPET` / `useplatformclock` ni degrada el TCP Auto-Tuning.
- Deshabilita Windows Defender ni rompe Windows Update.

---

## 🛠️ Compilación y Desarrollo

### Requisitos:
* [Rust](https://rustup.rs/) (versión 1.93 o superior, toolchain `stable-x86_64-pc-windows-msvc`).
* `libmpv-2.dll` (build **LGPL x64** de [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake)) colocada junto al ejecutable (`target\debug\` o `target\release\`) para usar `otterswiss-player.exe`.
* [Inno Setup 6+](https://jrsoftware.org/isdl.php) (opcional, para generar el instalador).

```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked