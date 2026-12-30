<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v8.2.0</h1>
  <p><strong>Portable Suite für Optimierung, Diagnose, Reparatur, native Werkzeuge, 3D-Viewer und Mediaplayer (GPU-Video & Retro-Audio) für Windows 10 / 11 (x64)</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-8.2.0-informational" alt="Version 8.2.0" />
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>Sprache:</strong> <a href="README.md">Español</a> | <a href="README.en.md">English</a> | <a href="README.pt.md">Português</a> | <a href="README.fr.md">Français</a> | Deutsch | <a href="README.it.md">Italiano</a> | <a href="README.ja.md">日本語</a> | <a href="README.zh.md">中文</a></p>
</div>

---

## ⚡ Was ist OtterSwiss?

**OtterSwiss** ist eine Wartungs-, Diagnose- und Multimedia-Suite für Windows, vollständig in **Rust** (Edition 2024) mit einer modernen frameless **Dioxus 0.7**-Oberfläche entwickelt.

Im Gegensatz zu Tools, die auf undurchsichtigen PowerShell-Skripten oder „Placebo“-Tweaks basieren, nutzt OtterSwiss **native Win32-API-Aufrufe**, atomare Transaktionen mit verpflichtendem **Rollback** und Anti-TOCTOU-Schutz.

Es wird in **zwei getrennt kompilierten Editionen** verteilt: **GitHub** (klassischer Installer mit verifiziertem Auto-Updater) und **Microsoft Store** (`--features ms-store`, ohne eigenen Updater). Jedes GitHub-Release enthält 3 Dateien:
- `OtterSwiss-Setup-vX.Y.Z.exe`: Standard-Windows-Installer mit GitHub-Auto-Updater.
- `OtterSwiss-Store-Setup-vX.Y.Z.exe`: Stiller Installer mit `--features ms-store` (ohne Auto-Updater, für die MSIX-Paketierung).
- `OtterSwiss-Store-vX.Y.Z-x64.zip`: Portables Staging-Archiv der Store-Edition (`exe` + `libmpv-2.dll` + rechtliche Hinweise) für MSIX-Paketierung oder Inspektion ohne Installer.

Das Projekt besteht aus **drei unabhängigen ausführbaren Dateien**:

| Programm | Funktion |
|---|---|
| `otter_swiss.exe` | Haupt-Suite (Optimierung, Werkzeuge, Diagnose, 3D-Viewer/-Editor und Hilfsprogramme). |
| `otterswiss-player.exe` | GPU-Videoplayer mit Shadern, Equalizer und FLAC-Extraktor. |
| `otterswiss-audio.exe` | Retro-Musikplayer mit Spektrumanalyzer, Equalizer und Playlist. |

Beim Öffnen einer Video-, Audio- oder 3D-Modelldatei (`.stl`, `.obj`, `.glb`, `.gltf`) erkennt `otter_swiss.exe` diese automatisch und startet direkt den passenden Satellitenplayer oder das eigenständige 3D-Viewer-Fenster. Die Oberfläche bietet **8 Sprachen** (ES, EN, PT, FR, DE, IT, JA, ZH) sowie visuelle Themes inklusive **Sternennacht** mit animiertem Sternenhimmel.

---

## 🚀 Module & Funktionen

1. **🛡️ Transaktionales Optimierungs-Dashboard:** Adaptive Hardwareprofile (`LowEnd`, `MidRange`, `HighEnd`), atomares Backup (`backup.json`), Neustart-Erkennung und optionale *Opt-in*-Tweaks mit Live-Status.
2. **🔍 Nativer Hardware-Inspektor & Laufwerksgesundheit (S.M.A.R.T. / NVMe):** CPU (P-Cores vs. E-Cores), SMBIOS (`RSMB`), GPU via DXGI und NVMe/ATA S.M.A.R.T.
3. **🌡️ Echtzeit-Temperaturmonitor:** NVMe/SSD-Laufwerke, NVIDIA-GPUs (`nvml.dll`), AMD-GPUs (`atiadlxx.dll`) und ACPI-Zonen.
4. **🧹 Sicherer Systemreiniger:** Anti-TOCTOU-Schutz per `HANDLE`, bereinigt temporäre Dateien, Caches, Windows Update und Papierkorb ohne Prefetch anzutasten.
5. **🔲 Sicherer Windows-Debloater:** AppX/UWP-Entfernung ohne Konsolenfenster und 1-Klick-Wiederherstellung.
6. **🌐 Netzwerk- & DNS-Optimierer:** Live-Latenztest (ICMP/TCP:53) und Anwendung über `SetInterfaceDnsSettings`.
7. **📦 App Store & Runtimes:** Per SHA-256 / Authenticode geprüfter Katalog sowie UWP-Apps über `winget msstore` mit Token-De-Elevation.
8. **🗑️ Tiefen-Deinstallationsprogramm:** `HKLM`/`HKCU`-Inventar, echte Größenberechnung und Reste-Bereinigung.
9. **🗜️ Open-Source-Archivierer:** Native Komprimierung und Entpackung für **ZIP**, **7Z** und **TAR.GZ** über das Windows-Kontextmenü.
10. **🔄 GitHub-Releases Auto-Updater:** Native HTTPS-Abfrage und verifizierter Download.
11. **🚀 Autostart-Manager:** `Run`/`RunOnce`, Startup-Ordner, geplante Aufgaben, Dienste und Authenticode-Signaturprüfung.
12. **📊 Speicherplatz- & Duplikate-Analyzer:** Paralleler Scan ohne Symlinks, **Treemap**, 3-Stufen-Pipeline (Größe → 16 KB → SHA-256) und Löschen in den Papierkorb.
13. **📈 Live-Prozess- & Verbindungsmonitor:** CPU %, RAM, Datenträger-I/O, Anti-BSoD-Schutz und TCP/UDP-Sockets.
14. **🎬 GPU-Videoplayer (`otterswiss-player.exe`):** `libmpv` GPU, GPU-SmoothMotion (`Oversample` / `Mitchell`) und **Live-RIFE** über portables VapourSynth (`<exe>\vs\`, `720p`-Option, HDR-Schutz und automatischer Fallback auf `Oversample` per Echtzeit-Watchdog) sowie optionale Offline-2×-Interpolation mit RIFE NCNN (Vulkan, `.mkv`), Shader im FSR-Stil (inspiriert von AMD FidelityFX CAS, MIT) und Anime4K-Stil, 10-Band-EQ und FLAC-Extraktor.
15. **🧰 Systemgesundheit & Reparatur (`Werkzeuge`):** Native Wiederherstellungspunkte (`srclient.dll`), `DISM`, `SFC /scannow`, Netzwerk-Reset und `powercfg /requests`.
16. **🎵 Retro-Musikplayer (`otterswiss-audio.exe`):** Bernsteinfarbenes LCD-Display, 16-Band-Spektrumanalyzer, 10-Band-EQ und Playlist.
17. **🧊 Offline-3D-Viewer & -Editor (`--viewer3d`):** Eigenständiges Fenster für `.stl` (ASCII & binär), `.obj`, `.glb` und `.gltf` mit WebGL2, Shading-Modi, Raster/Achsen, Drehen/Skalieren/Verschieben, Normalen umkehren und lokalem Speichern (**Speichern** / **Speichern unter…**), integriert in das Kontextmenü und „Öffnen mit“ von Windows 11.

---

## 🛡️ Anti-Placebo-Philosophie

OtterSwiss deaktiviert **NICHT** die Speicherkomprimierung, entfernt keine Auslagerungsdatei (`pagefile.sys`), manipuliert kein `HPET`, verschlechtert kein TCP Auto-Tuning und deaktiviert nicht Windows Defender.

---

## 🛠️ Kompilierung & Entwicklung

Benötigt [Rust 1.93+](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`), `libmpv-2.dll` (LGPL x64) neben der `.exe` für Multimedia und optional [Inno Setup 6+](https://jrsoftware.org/isdl.php).

```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

---

## 📄 Lizenz

Veröffentlicht unter der [MIT](LICENSE)-Lizenz.
