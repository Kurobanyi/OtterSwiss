<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss</h1>
  <p><strong>Suite portable de optimización, diagnóstico y utilidades nativas para Windows 10 / 11 (x64)</strong></p>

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

**OtterSwiss** es una suite de mantenimiento y optimización para Windows desarrollada íntegramente en **Rust** con interfaz gráfica moderna sin bordes (*frameless*) en **Dioxus 0.7**.

A diferencia de las herramientas convencionales basadas en scripts opacos de PowerShell o utilidades que aplican ajustes contraproducentes ("placebos"), OtterSwiss opera mediante **llamadas nativas a la API Win32**, transacciones atómicas con reversión obligatoria (*Rollback*) y arquitecturas seguras contra condiciones de carrera (TOCTOU).

---

## 🚀 Módulos y Capacidades

### 1. 🛡️ Dashboard de Optimización Transaccional
* **Perfiles adaptativos:** Detección de hardware (`LowEnd`, `MidRange`, `HighEnd`) y discriminación automática entre PC de sobremesa y portátil.
* **Respaldo atómico obligatorio (`backup.json`):** Cada cambio en el Registro o servicios se almacena previamente con `sync_all()`. Permite reversión completa (*Rollback*) en cualquier momento o mediante el parámetro `--rollback`.
* **Detección de reinicio pendiente:** Notificación nativa si Windows requiere reinicio para consolidar cambios.

### 2. 🔍 Inspector de Hardware y Salud de Discos (S.M.A.R.T. / NVMe)
* **CPU:** Marca, modelo, familia, stepping, conjunto de instrucciones y distinción física de **P-Cores vs. E-Cores** mediante la instrucción intrínseca `__cpuid` y `GetLogicalProcessorInformationEx`.
* **Placa Base / BIOS / RAM:** Parseo directo de la tabla SMBIOS (`RSMB`) vía `GetSystemFirmwareTable` (lectura ranura por ranura: capacidad, fabricante, velocidad MT/s y voltaje).
* **GPU:** Enumeración de adaptadores físicos vía DXGI (`IDXGIFactory1`), descartando adaptadores virtuales o emulados.
* **Salud S.M.A.R.T. / NVMe nativa:** Consulta del registro de salud NVMe (`Log Page 0x02` — desgaste %, reserva disponible, errores de medio, horas, ciclos) y atributos S.M.A.R.T. ATA (sectores reasignados, pendientes, incorregibles y errores CRC UltraDMA). Veredicto simple (`Bien` / `Atención` / `Crítico` / `No disponible`) con regla médica explicada y tolerancia absoluta a USB, RAID y VMs.
* Exportación a formato JSON y copia rápida de ficha técnica al portapapeles.

### 3. 🌡️ Monitor Térmico en Tiempo Real
* Hilo dedicado con sesión persistente y cancelación cooperativa con `AtomicBool`.
* **NVMe / SSD:** Lectura de temperatura en disco físico vía `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`.
* **GPU NVIDIA:** Consulta en vivo vía `nvml.dll` (`nvmlInit_v2`).
* **GPU AMD:** Consulta vía `atiadlxx.dll` con `ADL2_New_QueryPMLogData_Get` (temperaturas de Edge, Hotspot y VRAM) con fallbacks dinámicos a OverdriveN/OD5.
* **Zonas ACPI:** Telemetría de plataforma mediante contadores de sistema y WMI.

### 4. 🧹 Limpiador de Sistema Seguro
* Mitigación de symlinks y condiciones de carrera (TOCTOU) eliminando exclusivamente a través de `HANDLE` con `FILE_FLAG_BACKUP_SEMANTICS`.
* Purga de temporales de usuario y Windows, caché de Internet, descargas de Windows Update (solo con el servicio detenido) y Papelera de reciclaje. Prefetch no se toca: Windows lo usa para arrancar más rápido.
* Selector de umbral de seguridad: modo seguro (> 24 horas) o limpieza total.

### 5. 🔲 Debloater Seguro de Windows
* Desinstalación y desaprovisionamiento de paquetes AppX/UWP (`Get-AppxProvisionedPackage -Online`) ejecutados sin consolas emergentes (`CREATE_NO_WINDOW`).
* Ajustes de privacidad (bloqueo de publicidad en Menú Inicio, sugerencias de Bing, Widgets y Copilot) con respaldo en `debloat_backup.json` y restauración en 1 clic.

### 6. 🌐 Optimizador DNS con Test de Latencia
* Medición de latencia en vivo por Ping ICMP/TCP:53 contra resolvers seguros (Cloudflare, Quad9, Google).
* Configuración de adaptadores físicos con la API tipada de Windows `SetInterfaceDnsSettings` (soporte completo IPv4 e IPv6) y purga de caché con `DnsFlushResolverCache`.

### 7. 📦 App Store y Runtimes Gamer
* Catálogo curado de software esencial y librerías de tiempo de ejecución (DirectX, Visual C++ x64/x86, .NET 8, WebView2).
* Descargas HTTPS exclusivas desde servidores oficiales de cada fabricante.
* Verificación criptográfica obligatoria (SHA-256 o validación de firma Authenticode vía `WinTrust`).
* **Token De-elevation:** Aplicaciones que rechazan ejecutarse como administrador (Spotify, Discord) clonan el token del proceso del shell (`explorer.exe`) mediante `DuplicateTokenEx` y `CreateProcessWithTokenW`.

### 8. 🗑️ Desinstalador Profundo
* Inventario de aplicaciones registradas en `HKLM` y `HKCU` ordenable por nombre o tamaño.
* Cálculo asíncrono de tamaño real en disco para instaladores que no reportan `EstimatedSize`.
* Escaneo y purga de restos tras la desinstalación oficial (carpetas en `ProgramData`/`AppData`, claves del Registro y accesos directos huérfanos).

### 9. 🗜️ Archivador 100% Código Abierto
* Compresión y extracción nativa de formatos **ZIP**, **7Z** y **TAR.GZ** (libre de librerías privativas).
* Telemetría en vivo: velocidad en MB/s, porcentaje, archivo actual y tiempo restante.
* Integrado en el menú contextual de Windows con ventana compacta de progreso.

### 10. 🔄 Auto-Actualizador de GitHub Releases
* Detección automática de nuevas versiones mediante la API de GitHub Releases con protocolos nativos WinInet.
* Indicador interactivo en la barra superior de la app y panel modal con el registro de cambios (*Changelog*).
* Descarga del instalador con barra de progreso y ejecución automatizada en un clic.

### 11. 🚀 Gestor de Programas de Inicio
* Enumeración nativa de claves `Run`/`RunOnce` (`HKCU`, `HKLM` 64 bits y vista de 32 bits `WOW6432Node`), carpetas Inicio (usuario y común) resolviendo accesos directos `.lnk` vía COM (`IShellLinkW`), tareas programadas con disparadores de arranque/sesión vía COM (`ITaskService`) y servicios automáticos vía SCM.
* Activación y desactivación sin borrar entradas (`StartupApproved` en Registro/Carpetas, `IRegisteredTask::SetEnabled`, `ChangeServiceConfigW` y respaldo íntegro para `RunOnce`).
* Inspección informativa de firma Authenticode del editor, aviso **"No recomendado tocar"** en servicios críticos del sistema, controladores o software de seguridad, vista previa (*dry run*) antes de aplicar y rollback por ámbito.

### 12. 📊 Analizador de Espacio y Duplicados
* **Escaneo cancelable sin symlinks:** Travesía de carpetas rápida mediante `FindFirstFileExW` / `FindNextFileW` omitiendo de forma estricta junctions y enlaces simbólicos de NTFS (`FILE_ATTRIBUTE_REPARSE_POINT`).
* **Visualización de espacio:** Vista jerárquica ordenable por tamaño descendente con navegación entre directorios y barras de proporción relativas.
* **Pipeline de duplicados en 3 etapas:** Filtro inmediato por tamaño exacto → hash parcial rápido (16 KB) → verificación completa SHA-256 (`sha2`).
* **Eliminación segura a la Papelera:** Envío exclusivo a la Papelera de reciclaje de Windows mediante `SHFileOperationW` (`FOF_ALLOWUNDO`) con vista previa (*dry run*) y confirmación modal (cero borrado directo en disco).

---

## 🛡️ Filosofía Anti-Placebo

OtterSwiss rechaza las prácticas engañosas comunes en herramientas de "optimización". **Por diseño de seguridad, este software NO:**
- Desactiva la compresión de memoria de Windows (`MemoryCompression`).
- Elimina ni desactiva el archivo de paginación (`pagefile.sys`).
- Manipula temporizadores de alta precisión (`HPET` / `useplatformclock`).
- Altera negativamente el algoritmo TCP Auto-Tuning (se mantiene en su estándar óptimo `normal`).
- Deshabilita Windows Defender ni rompe los canales de parches de seguridad de Windows Update.

---

## 🛠️ Compilación y Desarrollo

### Requisitos previos:
* [Rust](https://rustup.rs/) (versión 1.93 o superior, toolchain `stable-x86_64-pc-windows-msvc`).
* [Inno Setup 6+](https://jrsoftware.org/isdl.php) (opcional, solo para generar el instalador final).

### 1. Clonar el repositorio:
```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss
```

### 2. Compilar y probar:
```powershell
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
```

El ejecutable arranca con los permisos del usuario (manifiesto `asInvoker`); lo que cambia el sistema pide administrador y la
ventana ofrece reabrirse elevada. Para probar esas acciones con `cargo run`, abre la terminal como administrador. El CRT de MSVC va enlazado estático (`.cargo/config.toml`),
por eso el `.exe` no necesita el Visual C++ Redistributable.

Las acciones que cambian el sistema se prueban aparte, **solo en una máquina virtual desechable** y como administrador:

```powershell
cargo test --release --test vm_sistema -- --ignored --nocapture --test-threads=1
```

### 3. Generar el instalador (opcional):
```powershell
cargo build --release
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\otterswiss.iss
```

El instalador queda en `dist\` y toma la versión del ejecutable. Las releases se publican solas al subir un tag `vX.Y.Z`
que coincida con la versión de `Cargo.toml` (`.github/workflows/release.yml`).

---

## 📁 Estructura

```text
src/
  main.rs        despacho de la línea de comandos y arranque de la ventana
  startup.rs     diálogos nativos, comprobación de WebView2 y errores inesperados
  core/          lógica sin interfaz, por capas:
    platform/    primitivas de Windows (handles, archivos verificados, procesos, registro, servicios)
    security/    carpeta de datos solo-admin, ACL, descargas HTTPS verificadas y Authenticode
    hardware/    especificaciones, salud S.M.A.R.T./NVMe y sensores térmicos
    optimize/    perfil de optimización, respaldo y planes de energía
    analyzer/    analizador de espacio en disco y pipeline de duplicados
    debloat/ uninstall/ archive/ store/ startup/   funciones de la app
  ui/            interfaz Dioxus: app, componentes, vistas, temas e idiomas
assets/          main.css y logos
installer/       script de Inno Setup
docs/            registro de bugs (BUGS.md) y de buenas prácticas (PRACTICAS.md)