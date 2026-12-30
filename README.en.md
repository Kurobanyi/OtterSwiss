<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v8.2.0</h1>
  <p><strong>Portable optimization, diagnostics, repair, native utilities, 3D viewer, and multimedia player suite (GPU video + retro music) for Windows 10 / 11 (x64)</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-8.2.0-informational" alt="Version 8.2.0" />
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>Language:</strong> <a href="README.md">Español</a> | English | <a href="README.pt.md">Português</a> | <a href="README.fr.md">Français</a> | <a href="README.de.md">Deutsch</a> | <a href="README.it.md">Italiano</a> | <a href="README.ja.md">日本語</a> | <a href="README.zh.md">中文</a></p>
</div>

---

## ⚡ What is OtterSwiss?

**OtterSwiss** is a Windows maintenance, diagnostics, and multimedia suite built entirely in **Rust** (2024 Edition) with a modern frameless desktop UI in **Dioxus 0.7**.

Unlike conventional tools built on opaque PowerShell scripts or utilities that apply counterproductive tweaks ("placebos"), OtterSwiss operates through **native Win32 API calls**, atomic transactions with mandatory **Rollback**, and race-condition-safe architectures (anti-TOCTOU).

Distributed in **two separately compiled editions**: **GitHub** (classic installer with verified self-updater) and **Microsoft Store** (`--features ms-store`, with the self-updater stripped at compile time so updates come exclusively from the Store channel). Each GitHub Release publishes 3 artifacts:
- `OtterSwiss-Setup-vX.Y.Z.exe`: standard Windows installer with GitHub auto-updater.
- `OtterSwiss-Store-Setup-vX.Y.Z.exe`: silent installer built with `--features ms-store` (no self-updater, intended for MSIX packaging).
- `OtterSwiss-Store-vX.Y.Z-x64.zip`: portable/staged archive of the Store build (`exe` + `libmpv-2.dll` + legal notices) for MSIX packaging or inspection without running the installer.

The project ships as **three independent executables**:

| Executable | Purpose |
|---|---|
| `otter_swiss.exe` | Main suite (optimization, tools, diagnostics, 3D viewer/editor, and utilities). |
| `otterswiss-player.exe` | GPU video player with shaders, equalizer, and FLAC extractor. |
| `otterswiss-audio.exe` | Retro music player with spectrum analyzer, equalizer, and playlist. |

When you open a video, audio, or 3D model file (`.stl`, `.obj`, `.glb`, `.gltf`), `otter_swiss.exe` detects it and opens the matching satellite player or the standalone 3D viewer window directly without loading the full suite. The UI supports **8 languages** (ES, EN, PT, FR, DE, IT, JA, ZH) and visual themes including **Starry Night** with an animated night sky.

---

## 🚀 Modules & Capabilities

### 1. 🛡️ Transactional Optimization Dashboard
* **Adaptive profiles:** Hardware detection (`LowEnd`, `MidRange`, `HighEnd`) and automatic distinction between desktop PCs and laptops.
* **Mandatory atomic backup (`backup.json`):** Every change to the Registry or services is stored beforehand with `sync_all()`. Allows full rollback at any time or via the `--rollback` parameter.
* **Pending reboot detection:** Native notification if Windows requires a reboot to consolidate changes.
* **Optional (*opt-in*) tweaks with live state:** An interactive Dashboard section that reads the current state straight from the Windows Registry. Each tweak can be enabled and reverted individually, with automatic backup in `backup.json`:
  * **Explorer & Windows 11:** classic context menu without "Show more options", visible file extensions, visible hidden files, open Explorer at "This PC", taskbar aligned to the left, and the Chat button hidden.
  * **Visual performance:** disable taskbar animations on modest machines.
  * **Privacy & Windows Update:** disable Windows Recall / AI data analysis, hide sponsored recommendations in the Start menu, and exclude automatic drivers from quality updates (`ExcludeWUDriversInQualityUpdate`).
  * **Storage & network:** enlarge the MFT table cache in RAM (`NtfsMemoryUsage=2`), disable legacy 8.3 short names (`NtfsDisable8dot3NameCreation=1`), stop caching transient DNS failures (`NegativeCacheTime=0`), restrict Delivery Optimization to the local network, and disable EcoQoS power throttling on desktops (`PowerThrottlingOff=1`).

### 2. 🔍 Native Hardware Inspector & Drive Health (S.M.A.R.T. / NVMe)
* **CPU:** Brand, model, family, stepping, instruction sets, and physical distinction of **P-Cores vs. E-Cores** using the `__cpuid` intrinsic and `GetLogicalProcessorInformationEx`.
* **Motherboard / BIOS / RAM:** Direct parsing of the SMBIOS (`RSMB`) table via `GetSystemFirmwareTable` (slot-by-slot readout: capacity, manufacturer, speed in MT/s, and voltage).
* **GPU:** Physical adapter enumeration via DXGI (`IDXGIFactory1`), filtering out virtual or emulated adapters.
* **Native S.M.A.R.T. / NVMe Health:** Direct queries of NVMe Health Log (`Log Page 0x02` — wear %, available spare, media errors, power-on hours, cycles) and ATA S.M.A.R.T. attributes (reallocated, pending, uncorrectable, and UltraDMA CRC errors). Simple health verdict (`Good` / `Warning` / `Critical` / `Unavailable`) with clear rule explanation and full resilience against USB, RAID, and VMs.

### 3. 🌡️ Real-Time Thermal Monitor
* Dedicated thread with persistent session and cooperative cancellation via `AtomicBool`.
* **NVMe / SSD:** Physical drive temperature reading via `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`.
* **NVIDIA GPU:** Live query via `nvml.dll` (`nvmlInit_v2`).
* **AMD GPU:** Query via `atiadlxx.dll` with `ADL2_New_QueryPMLogData_Get` (Edge, Hotspot, and VRAM temperatures) with dynamic fallbacks to OverdriveN/OD5.
* **ACPI Zones:** Platform telemetry via system counters and WMI.

### 4. 🧹 Safe System Cleaner
* Mitigation of symlinks and race conditions (TOCTOU) by deleting exclusively through `HANDLE` with `FILE_FLAG_BACKUP_SEMANTICS`.
* Purges user and Windows temporary files, Internet caches, Windows Update downloads (only while the service is stopped), and the Recycle Bin. Prefetch is left untouched: Windows uses it to boot faster.
* Safety threshold selector: safe mode (> 24 hours) or full cleanup.

### 5. 🔲 Safe Windows Debloater
* Uninstallation and deprovisioning of AppX/UWP packages (`Get-AppxProvisionedPackage -Online`) executed without popup console windows (`CREATE_NO_WINDOW`).
* Privacy tweaks (disabling Start Menu ads, Bing suggestions, Widgets, and Copilot) with backup in `debloat_backup.json` and 1-click restoration.

### 6. 🌐 DNS Optimizer with Latency Test
* Live latency measurement via ICMP/TCP:53 ping against trusted resolvers (Cloudflare, Quad9, Google).
* Physical adapter configuration using the typed Windows API `SetInterfaceDnsSettings` (full IPv4 and IPv6 support) and cache flushing via `DnsFlushResolverCache`.

### 7. 📦 App Store & Gamer Runtimes
* Curated catalog of essential software and runtime libraries (DirectX, Visual C++ x64/x86, .NET 8, WebView2), plus built-in Windows UWP apps that can be restored via `winget msstore`.
* HTTPS downloads exclusively from each vendor's official servers.
* Mandatory cryptographic verification (SHA-256 or Authenticode signature validation via `WinTrust`).
* **Token De-elevation:** Applications that refuse to run as administrator (Spotify, Discord) clone the shell process token (`explorer.exe`) via `DuplicateTokenEx` and `CreateProcessWithTokenW`.
* The native disk space analyzer (module 12) fully replaces TreeSize Free, which is no longer part of the catalog.

### 8. 🗑️ Deep Uninstaller
* Inventory of applications registered in `HKLM` and `HKCU`, sortable by name or size.
* Asynchronous calculation of actual disk size for installers that do not report `EstimatedSize`.
* Scanning and purging of leftovers after official uninstallation (folders in `ProgramData`/`AppData`, Registry keys, and orphaned shortcuts).

### 9. 🗜️ 100% Open-Source Archiver
* **OtterUnrar v1.0.0** extracts and verifies independent RAR groups with up to eight workers, enables SIMD/crypto acceleration (`aes`, `cbc`, `crc32fast`, `sha2`, `blake2s_simd`) with `opt-level = 3`, removes per-file `sync_all()` while preserving atomic staging, and supports password-protected RAR archives (including encrypted `-hp` headers). [Reproducible benchmark](scripts/bench-rar.py).
* Native compression and extraction for **ZIP**, **7Z**, and **TAR.GZ** formats (free of proprietary libraries).
* Live telemetry: speed in MB/s, percentage, current file, and remaining time.
* Used exclusively from the **Windows context menu** with a compact progress window (`MiniArchiveView`); it no longer takes up a tab in the main navigation bar.

### 10. 🔄 GitHub Releases Auto-Updater
* Automatic detection of new versions via the GitHub Releases API using native WinInet protocols.
* Interactive indicator in the top bar of the app and modal panel with the *Changelog*.
* Installer download with progress bar and one-click automated execution.

### 11. 🚀 Startup Manager
* Native enumeration of `Run`/`RunOnce` keys (`HKCU`, `HKLM` 64-bit, and 32-bit `WOW6432Node` view), Startup folders (user and common) resolving `.lnk` shortcuts via COM (`IShellLinkW`), scheduled tasks with boot/logon triggers via COM (`ITaskService`), and auto-start services via SCM.
* Enabling and disabling without deleting entries (`StartupApproved` in Registry/Folders, `IRegisteredTask::SetEnabled`, `ChangeServiceConfigW`, and full backup for `RunOnce`).
* Informational Authenticode publisher signature inspection, *"Not recommended to touch"* warning on critical system services, drivers, or security software, dry-run preview before applying, and scoped rollback.

### 12. 📊 Disk Space Analyzer & Duplicate Finder
* **Cancelable scan without symlinks:** Fast directory traversal via `FindFirstFileExW` / `FindNextFileW` strictly ignoring NTFS junctions and reparse points (`FILE_ATTRIBUTE_REPARSE_POINT`).
* **Space visualization:** Hierarchical folder tree sorted by descending size with interactive drill-down navigation and relative proportion indicators.
* **3-Stage Duplicate Pipeline:** Instant exact size grouping → fast partial prefix hash (16 KB) → full SHA-256 verification (`sha2`).
* **Safe Recycle Bin Deletion:** Sends files exclusively to the Windows Recycle Bin via `SHFileOperationW` (`FOF_ALLOWUNDO`) with dry-run preview and modal confirmation (zero direct raw deletion on disk).

### 13. 📈 Live Process Monitor & Network Connections
* **Zero-Overhead Differential Sampling:** Real-time metrics for CPU %, RAM Working Set, and disk I/O transfer rates (`bytes/sec`) calculated via native system deltas (`GetProcessTimes`, `GetProcessIoCounters`, `GetSystemTimes`) without generating background load while idle.
* **Anti-BSoD Termination Protection:** Automatic recognition of critical Windows kernel and subsystem processes (`is_critical_system_process`). Protected processes display a distinct *Protected System* badge and have termination disabled to prevent accidental crashes.
* **Extended Network Connection Table:** Active IPv4 and IPv6 socket inspection for TCP and UDP via `GetExtendedTcpTable` and `GetExtendedUdpTable`, automatically resolving socket owners to their process name and PID with fast filters (`All`, `TCP`, `UDP`, `Listening`, `Established`).

### 14. 🎬 Satellite GPU Media Player, Shaders, EQ & FLAC Extractor (`otterswiss-player.exe`)
* **Decoupled satellite binary:** Launches directly from the Windows video context menu without loading the main OtterSwiss utility suite. It registers per-extension associations and `Applications\otterswiss-player.exe` with `OpenWithList`, so it shows up directly in the Windows 11 **"Open with"** menu without clicking "Show more options".
* **Dioxus 0.7 frameless shell + Win32 GPU stage (`--wid`):** Dynamically loads `libmpv-2.dll` (`vo=gpu-next,gpu`, `hwdec=auto-safe`) with custom OtterSwiss controls and persisted volume and mute state in `player_prefs.json`.
* **Interactive fullscreen:** Enter and exit with `F`, double-click, or `Esc`. The bottom dock hides after 2.5 s of inactivity and fades back in when the mouse moves, recalculating the Win32 child-window geometry without flicker.
* **GPU SmoothMotion & local RIFE (live and offline):** Live `libmpv` temporal smoothing (`Off`, `GPU Oversample` by default using `video-sync=display-vdrop`, and `GPU Mitchell`, cycled with `I`), **Live RIFE** inside `mpv` via portable VapourSynth (`<exe>\vs\`, zero disk writes, RIFE 4.17 Lite at 60 FPS for 23.976/24/25/29.97/30 FPS CFR sources, original output size and adaptive 810p, 768p and 720p inference for new frames. FSR 1.0 EASU + RCAS integrated into the Vulkan engine (optional FSR Vulkan toggle, bundled since v8.1.0, validated at 810p on RX 7600 over 20 s); falls back to bicubic under load or if the plugin is missing ([status](docs/rife-vulkan-fsr.md)). The 720p toggle caps the entire output. HDR and sustained overload fall back to Oversample), plus optional offline 2× neural interpolation via **RIFE NCNN (Vulkan)** from the selector with confirmation, full-pipeline cancellation, sample-based disk-space estimation, stale-temp/incomplete-MKV cleanup, MKV subtitle/attachment preservation, and automatic UHD (`-u`) mode for 1440p/4K.
* **GPU Upscaler & Built-in GLSL Shaders:** Spatial scaling (`Lanczos`, `Spline36`, `Catmull-Rom`) and live **FSR-style (EASU + CAS, inspired by AMD FidelityFX CAS, MIT)** and **Anime4K-style (Fast / HQ)** shader presets, with automatic override if external `.glsl` shaders exist in `<exe_dir>\shaders\`.
* **10-Band Vertical Equalizer (`G`) & FLAC Audio Extractor (`E`):** Isolated floating panels communicating over a PID-scoped Named Pipe secured with owner+SYSTEM SDDL. The equalizer is a vertical console (`31 Hz`–`16 kHz`, ±12 dB) with a 0 dB guide and `Flat`, `Bass`, `Cinema`, and `Voice` presets. Range-accurate FLAC extraction with size estimation is powered by `symphonia` + `hound` (with `libmpv` PCM fallback for proprietary codecs and AVI/FLV/WMV containers) and `flacx` encoding.

### 15. 🧰 System Health & Repair (`Tools` tab)
* **Native restore points:** Created directly through `srclient.dll` (`SRSetRestorePointW`), with no PowerShell windows or delays, and a warning when System Protection is turned off in Windows.
* **System image and file repair:** `DISM /CheckHealth`, `DISM /RestoreHealth`, and `SFC /scannow` with a built-in live output console.
* **Network & sleep:** `netsh winsock reset` + `ipconfig /flushdns`, and a `powercfg /requests` diagnostic that shows which programs or drivers keep the PC from sleeping.

### 16. 🎵 Retro Music Player (`otterswiss-audio.exe`)
* **Compact modular window** with instant startup, independent from both the main suite and the video player.
* **Warm amber LCD / LED display (`#ffb000`):** animated title and artist marquee, retro elapsed-time clock, and live technical badges (`KBPS`, `KHZ`, `STEREO/MONO`, and format).
* **16-band spectrum analyzer (SVG)** with smooth gravity fall-off and *Peak Hold*.
* **Control console:** Previous, Play, Pause, Stop, Next, open file or folder, seek slider, **Volume** (0–130 %), and **Stereo Balance** (L / Center / R).
* **Dockable 10-band equalizer (`EQ`)** from `31 Hz` to `16 kHz` with real-time parametric filters, and **dockable playlist (`PL`)** supporting files or whole folders, click-to-play, and quick clear.
* **Shuffle (`SHF`), Repeat (`RPT`), and `+ FOLDER`**, with automatic advance to the next track and window auto-resize when panels are opened.
* **Persistence** of preferences and playlist in `%APPDATA%\OtterSwiss\audio_prefs.json`.
* **Windows integration:** the Inno Setup installer (`otterswiss.iss`) offers *"Play with OtterSwiss Audio"* and "Open with" association for `.mp3`, `.flac`, `.wav`, `.aac`, `.m4a`, `.ogg`, `.opus`, and `.wma`.

### 17. 🧊 Offline 3D Viewer & Editor (`--viewer3d`)
* **Standalone offline window:** Opens from the `Tools` tab, via `--viewer3d`, or by opening `.stl` (ASCII & binary), `.obj`, `.glb`, and `.gltf` files directly from Windows ("Open with" or context menu).
* **Interactive WebGL2 engine:** Orbit camera (drag to rotate, right-click to pan, wheel to zoom), shading modes (`Solid`, `Wireframe`, `Mixed`, `X-Ray`, `Normals`), toggleable grid & XYZ axes, and mesh stats (vertices, triangles, bounding box dimensions).
* **Local editing & export:** Rotation (X/Y/Z), uniform scale, translation, center to origin, flip normals, and local saving (**Save** overwrites open `.stl`/`.obj` files; **Save As…** exports to binary `.stl` or `.obj`).

---

## 🛡️ Anti-Placebo Philosophy

OtterSwiss rejects misleading practices common in "optimization" tools. **By security design, this software does NOT:**
- Disable Windows memory compression (`MemoryCompression`).
- Remove or disable the page file (`pagefile.sys`).
- Tamper with high-precision event timers (`HPET` / `useplatformclock`).
- Negatively alter the TCP Auto-Tuning algorithm (kept at its optimal `normal` standard).
- Disable Windows Defender or break Windows Update security patch channels.

The automatic profile only includes tweaks with documented grounds. Everything else is **opt-in**, individual, and reversible.

---

## 🛠️ Build & Development

### Prerequisites:
* [Rust](https://rustup.rs/) (version 1.93 or higher, `stable-x86_64-pc-windows-msvc` toolchain).
* `libmpv-2.dll` (**LGPL x64** build from [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake)) placed beside the executable (`target\debug\` or `target\release\`) to run `otterswiss-player.exe` and `otterswiss-audio.exe`.
* [Inno Setup 6+](https://jrsoftware.org/isdl.php) (optional, only to generate the final installer).

### 1. Clone the repository:
```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss
```

### 2. Validate:
```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

### 3. Build:
```powershell
cargo build --release --locked
```

The build produces `otter_swiss.exe`, `otterswiss-player.exe`, and `otterswiss-audio.exe` in `target\release\`.

---

## 📄 License

Distributed under the [MIT](LICENSE) license.
