# Política de Privacidad de OtterSwiss / Privacy Policy

## Español

OtterSwiss es una utilidad de administración, mantenimiento y multimedia para Windows que opera de forma local en el equipo del usuario. **No recopila telemetría propia, no usa analíticas ni envía datos personales a servidores propios de OtterSwiss.**

### Conexiones de salida reales

OtterSwiss únicamente realiza conexiones de red salientes cuando el usuario ejecuta una función que las necesita (o al comprobar actualizaciones en la edición de GitHub):

1. **GitHub (`api.github.com`, `github.com`):**
   - **Auto-actualizador (solo edición GitHub):** consulta la última versión publicada en `Kurobanyi/OtterSwiss`. Esta función está **excluida en compilación** en la edición de Microsoft Store (`--features ms-store`).
   - **Runtime RIFE / FFmpeg (solo si faltan en local):** descarga únicamente las versiones fijadas y verificadas por SHA-256 de `nihui/rife-ncnn-vulkan` y `BtbN/FFmpeg-Builds`.
2. **Windows Update (API nativa `Microsoft.Update.Session`):** consulta e instala controladores y actualizaciones a través de los servicios oficiales de Windows.
3. **Catálogo de Microsoft Update (`www.catalog.update.microsoft.com`, `*.download.windowsupdate.com`):** al buscar controladores manualmente, **envía los identificadores de hardware (`HWID`)** del dispositivo para localizar paquetes `.cab` compatibles.
4. **NVIDIA (`gfwsl.geforce.com`, `*.download.nvidia.com`):** al comprobar controladores NVIDIA, consulta el servicio oficial de NVIDIA enviando los IDs de dispositivo PCI de la GPU.
5. **DNS / DoH:** pruebas de latencia ICMP/TCP:53 y, solo si el usuario lo activa, plantillas DNS sobre HTTPS (`cloudflare-dns.com`, `dns.quad9.net`, `dns.google`).
6. **`winget` (`msstore`):** cuando el usuario instala o restaura aplicaciones de la tienda desde la pestaña *App Store*.
7. **Descargas oficiales de fabricantes:** al instalar runtimes o apps desde *App Store* (`aka.ms`, `download.microsoft.com`, `go.microsoft.com` y sitios oficiales listados en `src/core/store/app_store.rs` y `dependencies.rs`).

Todas las descargas se realizan por HTTPS y se validan por SHA-256 o firma Authenticode cuando corresponde. El procesamiento de video, audio, modelos 3D, archivos y sensores térmicos ocurre 100 % en local.

---

## English

OtterSwiss is a Windows administration, maintenance, and multimedia utility that runs locally on the user's device. **It collects no telemetry, uses no analytics, and sends no personal data to OtterSwiss-owned servers.**

### Verified Outbound Network Connections

OtterSwiss only makes outbound network requests when the user explicitly triggers a feature that requires them (or when checking for updates in the GitHub edition):

1. **GitHub (`api.github.com`, `github.com`):**
   - **Auto-updater (GitHub edition only):** checks for the latest release of `Kurobanyi/OtterSwiss`. This code is **compiled out** in the Microsoft Store edition (`--features ms-store`).
   - **RIFE / FFmpeg runtime (only if missing locally):** downloads only the pinned, SHA-256-verified releases of `nihui/rife-ncnn-vulkan` and `BtbN/FFmpeg-Builds`.
2. **Windows Update (native `Microsoft.Update.Session` API):** queries and installs drivers and updates through official Windows services.
3. **Microsoft Update Catalog (`www.catalog.update.microsoft.com`, `*.download.windowsupdate.com`):** when searching for drivers manually, **sends device hardware IDs (`HWID`)** to locate matching `.cab` packages.
4. **NVIDIA (`gfwsl.geforce.com`, `*.download.nvidia.com`):** when checking NVIDIA drivers, queries NVIDIA's official service with GPU PCI device IDs.
5. **DNS / DoH:** ICMP/TCP:53 latency checks and, only when enabled by the user, DNS-over-HTTPS templates (`cloudflare-dns.com`, `dns.quad9.net`, `dns.google`).
6. **`winget` (`msstore`):** when the user installs or restores Store apps from the *App Store* tab.
7. **Official vendor downloads:** when installing runtimes or apps from *App Store* (`aka.ms`, `download.microsoft.com`, `go.microsoft.com`, and official vendor sites listed in `src/core/store/app_store.rs` and `dependencies.rs`).

All downloads use HTTPS and are verified with SHA-256 or Authenticode signatures where applicable. Video, audio, 3D model, archive, and thermal sensor processing runs 100% locally.
