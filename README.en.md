<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss</h1>
  <p><strong>Portable optimization, diagnostics, and native utilities suite for Windows 10 / 11 (x64)</strong></p>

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

**OtterSwiss** is a Windows maintenance and optimization suite built entirely in **Rust** with a modern frameless desktop UI in **Dioxus 0.7**.

Unlike conventional tools built on opaque PowerShell scripts or utilities that apply counterproductive tweaks ("placebos"), OtterSwiss operates through **native Win32 API calls**, atomic transactions with mandatory **Rollback**, and race-condition-safe architectures (anti-TOCTOU).

---

## 🚀 Modules & Capabilities

### 1. 🛡️ Transactional Optimization Dashboard
* **Adaptive profiles:** Hardware detection (`LowEnd`, `MidRange`, `HighEnd`) and automatic distinction between desktop PCs and laptops.
* **Mandatory atomic backup (`backup.json`):** Every change to the Registry or services is stored beforehand with `sync_all()`. Allows full rollback at any time or via the `--rollback` parameter.
* **Pending reboot detection:** Native notification if Windows requires a reboot to consolidate changes.

### 2. 🔍 Native Hardware Inspector
* **CPU:** Brand, model, family, stepping, instruction sets, and physical distinction of **P-Cores vs. E-Cores** using the `__cpuid` intrinsic and `GetLogicalProcessorInformationEx`.
* **Motherboard / BIOS / RAM:** Direct parsing of the SMBIOS (`RSMB`) table via `GetSystemFirmwareTable` (slot-by-slot readout: capacity, manufacturer, speed in MT/s, and voltage).
* **GPU:** Physical adapter enumeration via DXGI (`IDXGIFactory1`), filtering out virtual or emulated adapters.
* **Storage:** Physical drive queries via `IOCTL_STORAGE_QUERY_PROPERTY`.
* JSON export and quick copy of the spec sheet to the clipboard.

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
* [Inno Setup 6+](https://jrsoftware.org/isdl.php) (optional, only to generate the final installer).

### 1. Clone the repository:
```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss