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

## 4. Python Embeddable Runtime (`vs\python312.dll`) — Included
- **Upstream Project:** [Python](https://www.python.org/)
- **Pinned Build:** `python-3.12.10-embed-amd64.zip` ([python.org](https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip))
- **SHA-256 (archive):** `4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3`
- **License:** Python Software Foundation License v2.0 (`licenses\PYTHON-PSF-2.0.txt`).
- **Compliance Note:** Isolated portable runtime scoped strictly to `<exe_dir>\vs\` via `python312._pth` to host VapourSynth scripts for live RIFE interpolation.

---

## 5. VapourSynth & MiscFilters (`vs\Lib\site-packages\vapoursynth\`) — Included
- **VapourSynth Portable:** [vapoursynth/vapoursynth](https://github.com/vapoursynth/vapoursynth/releases/tag/R82) (`VapourSynth64-Portable-R82.zip`)
  - **SHA-256 (archive):** `f97ea50c4c9f778eeac4bc4e3e43f86fb3b71787371d06e584e0c47f396874ca`
  - **License:** GNU Lesser General Public License v2.1 or later (`licenses\LGPL-2.1.txt`).
- **MiscFilters (`MiscFilters.dll`):** [vapoursynth/vs-miscfilters-obsolete](https://github.com/vapoursynth/vs-miscfilters-obsolete/releases/tag/R2) (`miscfilters-r2.7z`)
  - **SHA-256 (archive):** `54cf54c4d66151c01c1c663ed0d47ca99c7f1b0a94927bd99b35362c02172bd2`
  - **License:** GNU Lesser General Public License v2.1 or later (`licenses\LGPL-2.1.txt`).
- **Compliance Note:** `otterswiss-player.exe` loads `vsscript.dll` dynamically from `<exe_dir>\vs\Lib\site-packages\vapoursynth\vsscript.dll` via `LoadLibraryExW` with canonical path verification, without statically linking LGPL code. End users may replace the VapourSynth runtime in `<exe_dir>\vs\` with any ABI-compatible build.

---

## 6. VapourSynth-RIFE-ncnn-Vulkan (`vs\Lib\site-packages\vapoursynth\plugins\librife_windows_x86-64.dll`) — Included
- **Upstream Project:** [styler00dollar/VapourSynth-RIFE-ncnn-Vulkan](https://github.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/releases/tag/r9_mod_v33) (based on [HomeOfVapourSynthEvolution/VapourSynth-RIFE-ncnn-Vulkan](https://github.com/HomeOfVapourSynthEvolution/VapourSynth-RIFE-ncnn-Vulkan))
- **Pinned Plugin Binary:** `librife_windows_x86-64.dll` (`r9_mod_v33`)
  - **SHA-256:** `36a25b471be88e6f915320c818022dc8657dd9beac22a8c3158bd7f4260cc410`
- **Pinned Model (`rife-v4.17_lite_ensembleFalse`, commit `c3ec6aabc07c8fa37a4f58d7fed9e2ad1fc1b13f`):**
  - `flownet.param` SHA-256: `9f1018d743a40d774b5b2276bf7fdcf99417df2ef1486563f61723ae15bc149d`
  - `flownet.bin` SHA-256: `3dfff8bc1bf8b95ea999baa44742d181936edca8b2dfda1231790dd64463c320`
- **License:** MIT License (`licenses\VAPOURSYNTH-RIFE-MIT.txt`).
- **Related Upstream Projects:** [Tencent/ncnn](https://github.com/Tencent/ncnn) (BSD 3-Clause), [hzwer/Practical-RIFE](https://github.com/hzwer/Practical-RIFE) (MIT).
- **Compliance Note:** Runs locally on the user's Vulkan GPU inside `mpv`'s `vapoursynth` filter pipeline without writing temporary video frames to disk.

---

## 7. Built-in GLSL Shaders (CAS / FSR-Style / Anime4K-Style)
- **AMD FidelityFX CAS (Contrast Adaptive Sharpening):** The adaptive sharpening formula used in `src/core/player/shaders.rs` is inspired by [AMD FidelityFX CAS](https://github.com/GPUOpen-Effects/FidelityFX-CAS), distributed under the **MIT License** (Copyright (c) 2019 Advanced Micro Devices, Inc.).
- The built-in presets labelled **"estilo FSR"** / **"FSR-style"** and **"estilo Anime4K"** / **"Anime4K-style"** remain original lightweight GLSL shaders inspired by those techniques. Users may optionally place official `.glsl` files in `<exe_dir>\shaders\` to override them.
- **AMD FidelityFX Super Resolution 1.0**: official EASU and RCAS shader routines from [GPUOpen-Effects/FidelityFX-FSR](https://github.com/GPUOpen-Effects/FidelityFX-FSR/tree/a21ffb8f6c13233ba336352bdff293894c706575), pinned commit `a21ffb8f6c13233ba336352bdff293894c706575`. The MIT-licensed headers are vendored under `src/core/player/fsr1/` (Copyright 2021 Advanced Micro Devices, Inc.); license in `licenses/FSR1-MIT.txt`. Compiled into the separate `vs/otter-fsr1.dll` bridge for reduced-resolution RIFE-generated frames only.

---

## 8. Rust Dependencies
The optional Vulkan RIFE + FSR extension (`vs/otter-rife-vulkan.dll`) is bundled from v8.1.0. It uses the pinned RIFE source and linked NCNN commit `305837fd4a722ebc47c5d72e72d8ec9ae970e932` (BSD 3-Clause) and its glslang submodule `a9ac7d5f307e5db5b8c4fbf904bdba8fca6283bc`. License files from the pinned checkouts are included in `vs/third-party`; the official AMD MIT headers remain unchanged.

All open-source Rust crates compiled into OtterSwiss are tracked in `Cargo.lock` and verified by `cargo deny check` (`deny.toml`).

---

## 9. OtterUnrar (`vendor\otter-unrar`) — Included
- **Source:** First-party pure-Rust port of UnRAR 7.2.4 (`Kurobanyi/unrar-rs`, v1.0.0), vendored in `vendor\otter-unrar` (`vendor\otter-unrar\LICENSE`) with the `accelerated` feature enabled.
- **BLAKE2sp SIMD:** [blake2s_simd](https://github.com/oconnor663/blake2_simd), MIT License (`licenses/BLAKE2-SIMD-MIT.txt`).
- **License Notice (UnRAR `license.txt`, paragraph 2):** UnRAR source code may be used in any software to handle RAR archives without limitations free of charge, but cannot be used to develop RAR (WinRAR) compatible archiver and to re-create RAR compression algorithm, which is proprietary.
- **Compliance Note:** Used exclusively for reading, verifying, and extracting `.rar` archives; no RAR compression code is included.

### Attribution: `rars-crypto` (Apache-2.0)
- **Usage:** RAR 3.x/4.x AES-128 key/IV derivation and reference test vector in `vendor\otter-unrar\src\crypt_old.rs` are adapted from the `rar30` module of the `rars-crypto` crate (`https://docs.rs/crate/rars-crypto`).
- **License:** Apache License, Version 2.0. Full license text included in `licenses\APACHE-2.0.txt`.

### New Accelerated Dependencies for `otter_unrar`
The `accelerated` feature of `otter_unrar` adds the following Rust crates (all tracked in `Cargo.lock` and checked by `deny.toml`):
- **`aes` 0.8.4** — MIT OR Apache-2.0 (Copyright (c) 2018 Artyom Pavlov / The RustCrypto Project Developers)
- **`cbc` 0.1.2** — MIT OR Apache-2.0 (Copyright (c) 2018-2022 Artyom Pavlov / The RustCrypto Project Developers)
- **`cipher` 0.4.4** — MIT OR Apache-2.0 (Copyright (c) 2018-2022 Artyom Pavlov / The RustCrypto Project Developers)
- **`block-padding` 0.3.3** — MIT OR Apache-2.0 (Copyright (c) 2018-2022 Artyom Pavlov / The RustCrypto Project Developers)
- **`inout` 0.1.4** — MIT OR Apache-2.0 (Copyright (c) 2022 Artyom Pavlov / The RustCrypto Project Developers)
- **`crc32fast` 1.5.6** — MIT OR Apache-2.0 (Copyright (c) 2018 Sam Rijs, 2014 Alex Crichton)
- **`sha2` 0.10.9** (`compress`) — MIT OR Apache-2.0 (Copyright (c) 2006-2009 Graydon Hoare, 2009-2013 Mozilla Foundation, 2016 Artyom Pavlov)
- **`blake2s_simd` 1.0.5** — MIT (Copyright (c) 2018 Jack O'Connor)
- **`constant_time_eq` 0.4.2** — CC0-1.0 OR MIT-0 OR Apache-2.0 (Copyright (c) 2016-2025 Cesar Eduardo Barros)


