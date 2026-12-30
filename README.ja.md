<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v8.2.0</h1>
  <p><strong>Windows 10 / 11 (x64) 向けのポータブルな最適化・診断・修復・ネイティブユーティリティ・3Dビューアー・マルチメディアプレーヤー（GPU動画・レトロ音楽）スイート</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-8.2.0-informational" alt="Version 8.2.0" />
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>言語:</strong> <a href="README.md">Español</a> | <a href="README.en.md">English</a> | <a href="README.pt.md">Português</a> | <a href="README.fr.md">Français</a> | <a href="README.de.md">Deutsch</a> | <a href="README.it.md">Italiano</a> | 日本語 | <a href="README.zh.md">中文</a></p>
</div>

---

## ⚡ OtterSwiss とは？

**OtterSwiss** は、**Rust** (2024 Edition) と **Dioxus 0.7** のフレームレス UI で完全に構築された Windows 向けのシステム保守・診断・マルチメディアスイートです。

不透明な PowerShell スクリプトや「プラセボ」的な調整ではなく、**ネイティブ Win32 API 呼び出し**、必須の**ロールバック（Rollback）**を備えたアトミックトランザクション、および競合状態対策（anti-TOCTOU）によって動作します。

**2つの別ビルド版**で配布されています：**GitHub版**（検証済み自動アップデーター付きインストーラー）と **Microsoft Store版**（`--features ms-store`、自動アップデーター除外）。各 GitHub リリースでは3つのファイルが公開されます：
- `OtterSwiss-Setup-vX.Y.Z.exe`: GitHub 自動アップデーター付きの標準 Windows インストーラー。
- `OtterSwiss-Store-Setup-vX.Y.Z.exe`: `--features ms-store` でビルドされたサイレントインストーラー（MSIX パッケージング用）。
- `OtterSwiss-Store-vX.Y.Z-x64.zip`: Store 版のポータブル/ステージング用 ZIP（`exe` + `libmpv-2.dll` + 法的通知。インストーラーを実行せずに MSIX パッケージ化や確認を行うためのものです）。

プロジェクトは **3つの独立した実行ファイル** として提供されます：

| 実行ファイル | 役割 |
|---|---|
| `otter_swiss.exe` | メインスイート（最適化、ツール、診断、3D ビューアー/エディター、ユーティリティ）。 |
| `otterswiss-player.exe` | シェーダー・EQ・FLAC 抽出機能付き GPU 動画プレーヤー。 |
| `otterswiss-audio.exe` | スペクトラムアナライザー・EQ・プレイリスト付きレトロ音楽プレーヤー。 |

動画・音声・3D モデルファイル（`.stl`、`.obj`、`.glb`、`.gltf`）を開くと、`otter_swiss.exe` が自動的に判別し、スイート全体を読み込まずに対応するサテライトプレーヤーまたは独立した 3D ビューアーウィンドウを直接起動します。UI は **8言語**（ES, EN, PT, FR, DE, IT, JA, ZH）とアニメーション付きの **星空（Starry Night）** テーマに対応しています。

---

## 🚀 モジュールと機能

1. **🛡️ トランザクション最適化パネル:** ハードウェア別プロファイル（`LowEnd` / `MidRange` / `HighEnd`）、必須バックアップ（`backup.json`）、再起動検知、ライブ状態のオプトイン設定。
2. **🔍 ネイティブハードウェア検査 & ディスク健康状態 (S.M.A.R.T. / NVMe):** CPU（P-Core / E-Core）、SMBIOS（`RSMB`）、DXGI 経由の GPU、NVMe/ATA S.M.A.R.T.。
3. **🌡️ リアルタイム温度モニター:** NVMe/SSD、NVIDIA GPU（`nvml.dll`）、AMD GPU（`atiadlxx.dll`）、ACPI ゾーン。
4. **🧹 安全なシステムクリーナー:** `HANDLE` ベースの anti-TOCTOU 保護。Prefetch には触れずに一時ファイル・キャッシュ・Windows Update・ごみ箱を清掃。
5. **🔲 安全な Windows デブローター:** コンソールウィンドウを表示せずに AppX/UWP を削除し、ワンクリックで復元可能。
6. **🌐 ネットワーク & DNS 最適化:** ICMP/TCP:53 レイテンシ測定と `SetInterfaceDnsSettings` による設定。
7. **📦 App Store & ランタイム:** SHA-256 / Authenticode 検証済みカタログおよびトークン降格による `winget msstore` 連携。
8. **🗑️ ディープアンインストーラー:** `HKLM`/`HKCU` 一覧、正確なディスク容量計算、残留ファイル削除。
9. **🗜️ オープンソースアーカイバー:** Windows コンテキストメニューからの **ZIP** / **7Z** / **TAR.GZ** ネイティブ圧縮・展開。
10. **🔄 GitHub Releases 自動アップデーター:** ネイティブ HTTPS 確認と検証済みダウンロード。
11. **🚀 スタートアップマネージャー:** `Run`/`RunOnce`、Startup フォルダ、タスクスケジューラ、サービス、Authenticode 署名確認。
12. **📊 ディスク容量 & 重複ファイル分析:** シンボリックリンク除外の並列スキャン、**Treemap**、3段階重複検出、ごみ箱への安全な削除。
13. **📈 ライブプロセス & ネットワーク接続モニター:** CPU %、RAM、ディスク I/O、BSoD 防止保護、TCP/UDP ソケット一覧。
14. **🎬 GPU 動画プレーヤー (`otterswiss-player.exe`):** GPU 版 `libmpv`、GPU SmoothMotion（`Oversample` / `Mitchell`）とポータブル VapourSynth による **ライブ RIFE**（`<exe>\vs\`、`720p` オプション、HDR 保護、実時間監視による `Oversample` 自動復帰）および任意のオフライン RIFE NCNN 2× 補間（Vulkan、`.mkv`）、FSR風（AMD FidelityFX CAS 準拠・MIT）・Anime4K風シェーダー、10バンド EQ、FLAC 抽出。
15. **🧰 システムの健全性と修復 (`ツール`):** ネイティブ復元ポイント（`srclient.dll`）、`DISM`、`SFC /scannow`、ネットワークリセット、`powercfg /requests`。
16. **🎵 レトロ音楽プレーヤー (`otterswiss-audio.exe`):** アンバー液晶表示、16バンドスペクトラムアナライザー、10バンド EQ、プレイリスト。
17. **🧊 オフライン 3D ビューアー & エディター (`--viewer3d`):** `.stl`（ASCII/バイナリ）、`.obj`、`.glb`、`.gltf` 対応の独立ウィンドウ。WebGL2 描画、シェーディング切替、グリッド/軸表示、回転・拡大縮小・移動・法線反転・ローカル保存（**保存** / **名前を付けて保存…**）に対応し、Windows 11 のコンテキストメニューおよび「プログラムから開く」に統合されています。

---

## 🛡️ アンチプラセボ方針

OtterSwiss はメモリ圧縮の無効化、ページファイル（`pagefile.sys`）の削除、`HPET` の改変、TCP Auto-Tuning の劣化、Windows Defender の無効化を**一切行いません**。

---

## 🛠️ ビルドと開発

[Rust 1.93+](https://rustup.rs/)（`stable-x86_64-pc-windows-msvc`）、マルチメディア機能用に実行ファイル横の `libmpv-2.dll`（LGPL x64）、任意で [Inno Setup 6+](https://jrsoftware.org/isdl.php) が必要です。

```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

---

## 📄 ライセンス

[MIT](LICENSE) ライセンスの下で公開されています。
