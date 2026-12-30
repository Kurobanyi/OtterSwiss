<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v8.2.0</h1>
  <p><strong>Suite portatile di ottimizzazione, diagnostica, riparazione, utilità native, visualizzatore 3D e lettori multimediali (video GPU e musica retrò) per Windows 10 / 11 (x64)</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-8.2.0-informational" alt="Version 8.2.0" />
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>Lingua:</strong> <a href="README.md">Español</a> | <a href="README.en.md">English</a> | <a href="README.pt.md">Português</a> | <a href="README.fr.md">Français</a> | <a href="README.de.md">Deutsch</a> | Italiano | <a href="README.ja.md">日本語</a> | <a href="README.zh.md">中文</a></p>
</div>

---

## ⚡ Cos'è OtterSwiss?

**OtterSwiss** è una suite di manutenzione, diagnostica e multimedialità per Windows scritta interamente in **Rust** (Edizione 2024) con interfaccia frameless moderna in **Dioxus 0.7**.

A differenza di utilità basate su script PowerShell opachi o regolazioni «placebo», OtterSwiss opera tramite **chiamate native alle API Win32**, transazioni atomiche con **Rollback** obbligatorio e architetture protette da race condition (anti-TOCTOU).

Viene distribuita in **due edizioni compilate separatamente**: **GitHub** (installer classico con aggiornamento automatico verificato) e **Microsoft Store** (`--features ms-store`, senza auto-updater proprio). Ogni release su GitHub pubblica 3 file:
- `OtterSwiss-Setup-vX.Y.Z.exe`: installer standard per Windows con aggiornamento automatico GitHub.
- `OtterSwiss-Store-Setup-vX.Y.Z.exe`: installer silenzioso compilato con `--features ms-store` (senza auto-updater, destinato al pacchetto MSIX).
- `OtterSwiss-Store-vX.Y.Z-x64.zip`: archivio portatile dell'edizione Store (`exe` + `libmpv-2.dll` + note legali) per il packaging MSIX o ispezione senza eseguire l'installer.

Il progetto viene distribuito come **tre eseguibili** indipendenti:

| Eseguibile | Funzione |
|---|---|
| `otter_swiss.exe` | Suite principale (ottimizzazione, strumenti, diagnostica, visualizzatore/editor 3D e utilità). |
| `otterswiss-player.exe` | Lettore video GPU con shader, equalizzatore ed estrattore FLAC. |
| `otterswiss-audio.exe` | Lettore musicale retrò con analizzatore di spettro, equalizzatore e playlist. |

Aprendo un file video, audio o modello 3D (`.stl`, `.obj`, `.glb`, `.gltf`), `otter_swiss.exe` lo rileva e avvia direttamente il lettore satellite corrispondente o la finestra autonoma del visualizzatore 3D senza caricare l'intera suite. L'interfaccia include **8 lingue** (ES, EN, PT, FR, DE, IT, JA, ZH) e temi visivi tra cui **Notte stellata** con cielo animato.

---

## 🚀 Moduli e Funzionalità

1. **🛡️ Pannello di Ottimizzazione Transazionale:** Profili adattivi (`LowEnd`, `MidRange`, `HighEnd`), backup atomico (`backup.json`), rilevamento riavvio pendente e regolazioni opzionali (*opt-in*) in tempo reale.
2. **🔍 Ispettore Hardware Nativo e Salute Dischi (S.M.A.R.T. / NVMe):** CPU (P-Cores vs E-Cores), SMBIOS (`RSMB`), GPU tramite DXGI e salute NVMe/ATA S.M.A.R.T.
3. **🌡️ Monitor Termico in Tempo Reale:** Dischi NVMe/SSD, GPU NVIDIA (`nvml.dll`), GPU AMD (`atiadlxx.dll`) e zone ACPI.
4. **🧹 Pulitore Sicuro del Sistema:** Mitigazione anti-TOCTOU tramite `HANDLE`, pulizia file temporanei, cache, Windows Update e Cestino senza toccare il Prefetch.
5. **🔲 Debloater Sicuro di Windows:** Rimozione AppX/UWP senza finestre di console e ripristino in 1 clic.
6. **🌐 Ottimizzatore Rete e DNS:** Test di latenza ICMP/TCP:53 e applicazione con `SetInterfaceDnsSettings`.
7. **📦 App Store e Runtime:** Catalogo verificato con SHA-256 / Authenticode e app UWP via `winget msstore` con de-elevazione del token.
8. **🗑️ Disinstallatore Profondo:** Inventario `HKLM`/`HKCU`, calcolo reale dello spazio su disco e rimozione residui.
9. **🗜️ Archiviatore Open-Source:** Compressione ed estrazione nativa per **ZIP**, **7Z** e **TAR.GZ** dal menu contestuale di Windows.
10. **🔄 Auto-Aggiornamento GitHub Releases:** Verifica HTTPS nativa e download verificato.
11. **🚀 Gestore Avvio:** Chiavi `Run`/`RunOnce`, cartelle Startup, attività pianificate, servizi e firma Authenticode.
12. **📊 Analizzatore Spazio e Duplicati:** Scansione parallela ignorando i reparse point, **Treemap**, pipeline a 3 stadi (dimensione → 16 KB → SHA-256) ed eliminazione nel Cestino.
13. **📈 Monitor Processi e Connessioni Live:** CPU %, RAM, I/O disco, protezione anti-BSoD e socket TCP/UDP.
14. **🎬 Lettore Video GPU Satellite (`otterswiss-player.exe`):** `libmpv` GPU, SmoothMotion GPU (`Oversample` / `Mitchell`) e **RIFE dal vivo** tramite VapourSynth portatile (`<exe>\vs\`, opzione `720p`, blocco HDR e ritorno automatico a `Oversample` con watchdog in tempo reale) e interpolazione offline opzionale RIFE NCNN (Vulkan, `.mkv`), shader in stile FSR (ispirati ad AMD FidelityFX CAS, MIT) e stile Anime4K, equalizzatore a 10 bande ed estrattore FLAC.
15. **🧰 Salute e Riparazione Sistema (`Strumenti`):** Punti di ripristino nativi (`srclient.dll`), `DISM`, `SFC /scannow`, reset rete e `powercfg /requests`.
16. **🎵 Lettore Musicale Retrò (`otterswiss-audio.exe`):** Display LCD ambra, analizzatore di spettro a 16 bande, EQ a 10 bande e playlist.
17. **🧊 Visualizzatore ed Editor 3D Offline (`--viewer3d`):** Finestra indipendente per `.stl` (ASCII e binario), `.obj`, `.glb` e `.gltf` con WebGL2, modalità di ombreggiatura, griglia/assi, rotazione/scala/traslazione, inversione normali e salvataggio locale (**Salva** / **Salva con nome…**), integrato nel menu contestuale e «Apri con» di Windows 11.

---

## 🛡️ Filosofia Anti-Placebo

OtterSwiss **NON** disattiva la compressione della memoria, né il file di paging (`pagefile.sys`), né altera `HPET`, né degrada il TCP Auto-Tuning, né disabilita Windows Defender.

---

## 🛠️ Compilazione e Sviluppo

Richiede [Rust 1.93+](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`), `libmpv-2.dll` (LGPL x64) accanto all'eseguibile per la parte multimediale e opzionalmente [Inno Setup 6+](https://jrsoftware.org/isdl.php).

```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

---

## 📄 Licenza

Distribuito sotto licenza [MIT](LICENSE).
