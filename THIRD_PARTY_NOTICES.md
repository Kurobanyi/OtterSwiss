# Third-Party Software Notices — OtterSwiss

OtterSwiss itself is licensed under the **MIT License** (`LICENSE`).
The satellite media player (`otterswiss-player.exe`) dynamically loads external multimedia components at runtime and includes open-source Rust crates listed in `Cargo.lock`.

## libmpv (`libmpv-2.dll`)
- **Upstream Projects:** [mpv](https://mpv.io/) and [FFmpeg](https://ffmpeg.org/)
- **Windows LGPL Builds:** [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild/releases) (`mpv-dev-lgpl-x86_64`, based on [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake))
- **License:** GNU Lesser General Public License (LGPL v2.1 or later / LGPL v3 for `mpv-dev-lgpl`), or GNU General Public License (GPL v2/v3 if a GPL `mpv-dev-x86_64` build is used).
- **Compliance Note:** `otterswiss-player.exe` loads `libmpv-2.dll` dynamically from the application directory via `LoadLibraryExW` without statically linking copyleft code. End users may replace `libmpv-2.dll` in the application folder with any ABI-compatible `libmpv` build.

## RIFE Neural Frame Interpolation (`rife-ncnn-vulkan`, `ncnn`, `Practical-RIFE`)
- **rife-ncnn-vulkan:** [nihui/rife-ncnn-vulkan](https://github.com/nihui/rife-ncnn-vulkan) — **MIT License**
- **ncnn:** [Tencent/ncnn](https://github.com/Tencent/ncnn) — **BSD 3-Clause License**
- **Practical-RIFE:** [hzwer/Practical-RIFE](https://github.com/hzwer/Practical-RIFE) — **MIT License**
- **Optional Auxiliary Tool (`ffmpeg.exe`):** [FFmpeg](https://ffmpeg.org/) — LGPL v2.1+ or GPL v2+ depending on the user-provided build.
- **Compliance Note:** OtterSwiss does not bundle proprietary cloud APIs. When the user places `rife-ncnn-vulkan.exe`, its RIFE model weights, and `ffmpeg.exe` in the application directory (`rife\`), `otterswiss-player.exe` invokes them strictly as external local processes over Vulkan GPU.