<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v8.2.0</h1>
  <p><strong>Suite portable d'optimisation, de diagnostic, de réparation, d'utilitaires natifs, de visionneuse 3D et de lecteurs multimédias (vidéo GPU et musique rétro) pour Windows 10 / 11 (x64)</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-8.2.0-informational" alt="Version 8.2.0" />
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>Langue :</strong> <a href="README.md">Español</a> | <a href="README.en.md">English</a> | <a href="README.pt.md">Português</a> | Français | <a href="README.de.md">Deutsch</a> | <a href="README.it.md">Italiano</a> | <a href="README.ja.md">日本語</a> | <a href="README.zh.md">中文</a></p>
</div>

---

## ⚡ Qu'est-ce que OtterSwiss ?

**OtterSwiss** est une suite de maintenance, de diagnostic et de multimédia pour Windows écrite entièrement en **Rust** (Édition 2024) avec une interface frameless moderne sous **Dioxus 0.7**.

Contrairement aux outils reposant sur des scripts PowerShell opaques ou des réglages « placebo », OtterSwiss s'appuie sur des **appels natifs à l'API Win32**, des transactions atomiques avec **Rollback** obligatoire et des architectures protégées contre les conditions de course (anti-TOCTOU).

Elle est distribuée en **deux éditions compilées séparément** : **GitHub** (installateur classique avec mise à jour automatique vérifiée) et **Microsoft Store** (`--features ms-store`, sans auto-mise à jour afin de déléguer au canal officiel du Store). Chaque release GitHub publie 3 fichiers :
- `OtterSwiss-Setup-vX.Y.Z.exe` : installateur Windows standard avec mise à jour automatique GitHub.
- `OtterSwiss-Store-Setup-vX.Y.Z.exe` : installateur silencieux compilé avec `--features ms-store` (sans auto-mise à jour, destiné au packaging MSIX).
- `OtterSwiss-Store-vX.Y.Z-x64.zip` : archive portable de l'édition Store (`exe` + `libmpv-2.dll` + mentions légales) pour le packaging MSIX ou l'inspection sans exécuter l'installateur.

Le projet est livré sous forme de **trois exécutables** indépendants :

| Exécutable | Rôle |
|---|---|
| `otter_swiss.exe` | Suite principale (optimisation, outils, diagnostic, visionneuse/éditeur 3D et utilitaires). |
| `otterswiss-player.exe` | Lecteur vidéo GPU avec shaders, égaliseur et extracteur FLAC. |
| `otterswiss-audio.exe` | Lecteur de musique rétro avec analyseur de spectre, égaliseur et liste de lecture. |

À l'ouverture d'un fichier vidéo, audio ou modèle 3D (`.stl`, `.obj`, `.glb`, `.gltf`), `otter_swiss.exe` le détecte et ouvre directement le lecteur satellite correspondant ou la fenêtre autonome de la visionneuse 3D sans charger la suite complète. L'interface propose **8 langues** (ES, EN, PT, FR, DE, IT, JA, ZH) et des thèmes visuels dont **Nuit étoilée** avec ciel animé.

---

## 🚀 Modules et Capacités

1. **🛡️ Tableau d'Optimisation Transactionnelle :** Profils adaptatifs (`LowEnd`, `MidRange`, `HighEnd`), sauvegarde atomique obligatoire (`backup.json`), détection de redémarrage en attente et réglages optionnels (*opt-in*) en direct.
2. **🔍 Inspecteur Matériel Natif & Santé des Disques (S.M.A.R.T. / NVMe) :** CPU (P-Cores vs E-Cores), SMBIOS (`RSMB`), GPU via DXGI et santé NVMe/ATA S.M.A.R.T.
3. **🌡️ Moniteur Thermique en Temps Réel :** Disques NVMe/SSD, GPU NVIDIA (`nvml.dll`), GPU AMD (`atiadlxx.dll`) et zones ACPI.
4. **🧹 Nettoyeur Système Sécurisé :** Protection anti-TOCTOU par `HANDLE`, nettoyage des temporaires, caches, Windows Update et Corbeille sans toucher au Prefetch.
5. **🔲 Debloater Windows Sécurisé :** Suppression AppX/UWP sans fenêtre de console et restauration en 1 clic.
6. **🌐 Optimiseur Réseau & DNS :** Mesure de latence ICMP/TCP:53 et application via `SetInterfaceDnsSettings`.
7. **📦 App Store & Runtimes :** Catalogue vérifié par SHA-256 / Authenticode et applications UWP via `winget msstore` avec dés-élévation de jeton.
8. **🗑️ Désinstallateur Profond :** Inventaire `HKLM`/`HKCU`, calcul réel de l'espace disque et nettoyage des résidus.
9. **🗜️ Archiveur Open-Source :** Compression et extraction natives **ZIP**, **7Z** et **TAR.GZ** depuis le menu contextuel Windows.
10. **🔄 Mise à Jour Automatique GitHub Releases :** Requête HTTPS native et téléchargement vérifié.
11. **🚀 Gestionnaire de Démarrage :** Clés `Run`/`RunOnce`, dossiers Startup, tâches planifiées, services et signature Authenticode.
12. **📊 Analyseur d'Espace & Doublons :** Parcours parallèle sans liens symboliques, **Treemap**, pipeline en 3 étapes (taille → 16 Ko → SHA-256) et suppression vers la Corbeille.
13. **📈 Moniteur de Processus & Connexions en Direct :** CPU %, RAM, débit E/S disque, protection anti-BSoD et sockets TCP/UDP.
14. **🎬 Lecteur Vidéo GPU Satellite (`otterswiss-player.exe`) :** `libmpv` GPU, SmoothMotion GPU (`Oversample` / `Mitchell`) et **RIFE en direct** via VapourSynth portable (`<exe>\vs\`, option `720p`, blocage HDR et retour automatique vers `Oversample` via watchdog temps réel) et interpolation hors ligne optionnelle RIFE NCNN (Vulkan, `.mkv`), shaders style FSR (inspirés d'AMD FidelityFX CAS, MIT) et style Anime4K, égaliseur 10 bandes et extracteur FLAC.
15. **🧰 Santé & Réparation Système (`Outils`) :** Points de restauration natifs (`srclient.dll`), `DISM`, `SFC /scannow`, réinitialisation réseau et `powercfg /requests`.
16. **🎵 Lecteur de Musique Rétro (`otterswiss-audio.exe`) :** Écran LCD ambre, analyseur de spectre 16 bandes, égaliseur 10 bandes et liste de lecture.
17. **🧊 Visionneuse & Éditeur 3D Hors Ligne (`--viewer3d`) :** Fenêtre autonome pour `.stl` (ASCII et binaire), `.obj`, `.glb` et `.gltf` avec WebGL2, modes d'ombrage, grille/axes, rotation/échelle/translation, inversion des normales et sauvegarde locale (**Enregistrer** / **Enregistrer sous…**), intégré au menu contextuel et « Ouvrir avec » de Windows 11.

---

## 🛡️ Philosophie Anti-Placebo

OtterSwiss ne désactive **PAS** la compression mémoire, ni le fichier d'échange (`pagefile.sys`), ni ne modifie `HPET`, ni ne dégrade le TCP Auto-Tuning, ni ne désactive Windows Defender.

---

## 🛠️ Compilation et Développement

Nécessite [Rust 1.93+](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`), `libmpv-2.dll` (LGPL x64) à côté de l'exécutable pour le multimédia et en option [Inno Setup 6+](https://jrsoftware.org/isdl.php).

```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

---

## 📄 Licence

Distribué sous licence [MIT](LICENSE).
