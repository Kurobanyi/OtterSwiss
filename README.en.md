<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v6.0</h1>
  <p><strong>Portable optimization, diagnostics, native utilities, and GPU media player suite for Windows 10 / 11 (x64)</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>Language:</strong> <a href="README.md">Español</a> | English</p>
</div>

---

## ⚡ What is OtterSwiss?

**OtterSwiss** is a Windows maintenance, diagnostics, and multimedia suite built entirely in **Rust** (2024 Edition) with a modern frameless desktop UI in **Dioxus 0.7**.

Unlike conventional tools built on opaque PowerShell scripts or utilities that apply counterproductive tweaks ("placebos"), OtterSwiss operates through **native Win32 API calls**, atomic transactions with mandatory **Rollback**, and race-condition-safe architectures (anti-TOCTOU).

---

## 🚀 Modules & Capabilities

### 1. 🛡️ Transactional Optimization Dashboard
* **Adaptive profiles:** Hardware detection (`LowEnd`, `MidRange`, `HighEnd`) and automatic distinction between desktop PCs and laptops.
* **Mandatory atomic backup (`backup.json`):** Every change to the Registry or services is stored beforehand with `sync_all()`. Allows full rollback at any time or via the `--rollback` parameter.
* **Pending reboot detection:** Native notification if Windows requires a reboot to consolidate changes.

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
* Curated catalog of essential software and runtime libraries (DirectX, Visual C++ x64/x86, .NET 8, WebView2).
* HTTPS downloads exclusively from each vendor's official servers.
* Mandatory cryptographic verification (SHA-256 or Authenticode signature validation via `WinTrust`).
* **Token De-elevation:** Applications that refuse to run as administrator (Spotify, Discord) clone the shell process token (`explorer.exe`) via `DuplicateTokenEx` and `CreateProcessWithTokenW`.

### 8. 🗑️ Deep Uninstaller
* Inventory of applications registered in `HKLM` and `HKCU`, sortable by name or size.
* Asynchronous calculation of actual disk size for installers that do not report `EstimatedSize`.
* Scanning and purging of leftovers after official uninstallation (folders in `ProgramData`/`AppData`, Registry keys, and orphaned shortcuts).

### 9. 🗜️ 100% Open-Source Archiver
* Native compression and extraction for **ZIP**, **7Z**, and **TAR.GZ** formats (free of proprietary libraries).
* Live telemetry: speed in MB/s, percentage, current file, and remaining time.
* Integrated into the Windows context menu with a compact progress window.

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
* **Decoupled satellite binary:** Launches directly from the Windows video context menu without loading the main OtterSwiss utility suite.
* **Dioxus 0.7 frameless shell + Win32 GPU stage (`--wid`):** Dynamically loads `libmpv-2.dll` (`vo=gpu-next,gpu`, `hwdec=auto-safe`) with custom OtterSwiss controls, auto-hiding fullscreen dock (`F` / `Esc`), and persisted volume in `player_prefs.json`.
* **60–120 Hz SmoothMotion (No AI):** 5 live GPU temporal interpolation modes (`Off`, `GPU Linear`, `GPU Mitchell`, `GPU Bicubic`, and `GPU Ultra Sphinx` with `tscale-clamp=0.0` and `display-resample`).
* **GPU Upscaler & Built-in GLSL Shaders:** Spatial scaling (`Lanczos`, `Spline36`, `Catmull-Rom`) and live shader presets for **AMD FSR (EASU + CAS)** and **Anime4K (Fast / HQ / +FSR)**, with automatic override if external `.glsl` shaders exist in `<exe_dir>\shaders\`.
* **10-Band Vertical Equalizer (`G`) & FLAC Audio Extractor (`E`):** Isolated floating panels communicating over a PID-scoped Named Pipe secured with owner+SYSTEM SDDL. Range-accurate FLAC extraction powered by `symphonia` + `hound` (with `libmpv` PCM fallback) and `flacx` encoding.

---

## 🛡️ Anti-Placebo Philosophy

OtterSwiss rejects misleading practices common in "optimization" tools. **By security design, this software does NOT:**
- Disable Windows memory compression (`MemoryCompression`).
- Remove or disable the page file (`pagefile.sys`).
- Tamper with high-precision event timers (`HPET` / `useplatformclock`).
- Negatively alter the TCP Auto-Tuning algorithm (kept at its optimal `normal` standard).
- Disable Windows Defender or break Windows Update security patch channels.

---

## 🛠️ Build & Development

### Prerequisites:
* [Rust](https://rustup.rs/) (version 1.93 or higher, `stable-x86_64-pc-windows-msvc` toolchain).
* `libmpv-2.dll` (**LGPL x64** build from [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake)) placed beside the executable (`target\debug\` or `target\release\`) to run `otterswiss-player.exe`.
* [Inno Setup 6+](https://jrsoftware.org/isdl.php) (optional, only to generate the final installer).

### 1. Clone the repository:
```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss