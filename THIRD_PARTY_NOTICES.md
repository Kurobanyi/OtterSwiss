# Third-Party Software Notices — OtterSwiss

OtterSwiss itself is licensed under the **MIT License** (`LICENSE`).
The installer (`OtterSwiss-Setup-*.exe`, `OtterSwiss-Store-Setup-*.exe`) and the Microsoft Store archive (`OtterSwiss-Store-*-x64.zip`) **include** the third-party multimedia binaries listed below at pinned versions verified by SHA-256, along with the full license texts in `licenses\`.

---

## 1. libmpv (`libmpv-2.dll`) — Included
- **Upstream Projects:** [mpv](https://mpv.io/) and [FFmpeg](https://ffmpeg.org/)
- **Pinned Build:** `mpv-dev-lgpl-x86_64-20261223-git-af4a2cd749.7z` ([zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild/releases/tag/2026-12-23-af4a2cd749))
- **SHA-256 (archive):** `832335f33d41f659cd246e0497b931c7ce3c315dd6cb76718ba999bedf9c7774`
- **License:** GNU Lesser General Public License v2.1 or later / v3 (`licenses\LGPL-2.1.txt`, `licenses\LGPL-3.0.txt`). Some upstream builds may also reference GPL v3 (`licenses\GPL-3.0.txt`).
- **Compliance Note:** `otterswiss-player.exe` and `otterswiss-audio.exe` load `libmpv-2.dll` dynamically from the application directory via `LoadLibraryExW` without statically linking copyleft code. End users may replace `libmpv-2.dll` in the installation folder with any ABI-compatible `libmpv` build.

---

## 2. FFmpeg (`rife\ffmpeg.exe`) — Included
- **Upstream Project:** [FFmpeg](https://ffmpeg.org/)
- **Pinned Build:** `ffmpeg-n8.1.4-43-gfc652537fd-win64-lgpl-8.1.zip` ([BtbN/FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds/releases/tag/autobuild-2026-12-23-12-40))
- **SHA-256 (archive):** `9669430b586a37f44e5f112645f287a01ce668e64b8c20daeb0b64fcbcad1bcb`
- **License:** GNU Lesser General Public License v2.1 or later / v3 (`licenses\LGPL-2.1.txt`, `licenses\LGPL-3.0.txt`).
- **Compliance Note:** Invoked strictly as an external local process (`rife\ffmpeg.exe`) for frame extraction and muxing during offline RIFE interpolation.

---

## 3. RIFE Neural Frame Interpolation (`rife\rife-ncnn-vulkan.exe`) — Included
- **rife-ncnn-vulkan:** [nihui/rife-ncnn-vulkan](https://github.com/nihui/rife-ncnn-vulkan/releases/tag/20221029) — **MIT License** (`licenses\RIFE-MIT.txt` and `rife\LICENSE`)
- **Pinned Build:** `rife-ncnn-vulkan-20221029-windows.zip`
- **SHA-256 (archive):** `d8e4d772d26cd8006ef0ad0bc82eb191b53c68677d1ae2f42506d74cbbbea606`
- **Bundled Subset:** Only `rife-ncnn-vulkan.exe`, its runtime `*.dll` files, `LICENSE`, `rife-v4.6\`, and `rife-anime\` are extracted and packaged.
- **Related Upstream Projects:**
  - [Tencent/ncnn](https://github.com/Tencent/ncnn) — **BSD 3-Clause License**
  - [hzwer/Practical-RIFE](https://github.com/hzwer/Practical-RIFE) — **MIT License**
- **Compliance Note:** Executed strictly as an external local Vulkan GPU process; no video frames or metadata leave the user's device.

---

## 4. Built-in GLSL Shaders (CAS / FSR-Style / Anime4K-Style)
- **AMD FidelityFX CAS (Contrast Adaptive Sharpening):** The adaptive sharpening formula used in `src/core/player/shaders.rs` is inspired by [AMD FidelityFX CAS](https://github.com/GPUOpen-Effects/FidelityFX-CAS), distributed under the **MIT License** (Copyright (c) 2019 Advanced Micro Devices, Inc.).
- The built-in presets labelled **"estilo FSR"** / **"FSR-style"** and **"estilo Anime4K"** / **"Anime4K-style"** are original lightweight GLSL shaders inspired by those techniques; OtterSwiss does not redistribute official third-party AMD FSR or Anime4K shader files. Users may optionally place official `.glsl` files in `<exe_dir>\shaders\` to override them.

---

## 5. Rust Dependencies
All open-source Rust crates compiled into OtterSwiss are tracked in `Cargo.lock` and verified by `cargo deny check` (`deny.toml`).
