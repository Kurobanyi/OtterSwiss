# Third-Party Software Notices — OtterSwiss

OtterSwiss itself is licensed under the **MIT License** (`LICENSE`).
The satellite media player (`otterswiss-player.exe`) dynamically loads external multimedia components at runtime and includes open-source Rust crates listed in `Cargo.lock`.

## libmpv (`libmpv-2.dll`)
- **Upstream Projects:** [mpv](https://mpv.io/) and [FFmpeg](https://ffmpeg.org/)
- **Windows LGPL Builds:** [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild/releases) (`mpv-dev-lgpl-x86_64`, based on [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake))
- **License:** GNU Lesser General Public License (LGPL v2.1 or later / LGPL v3 for `mpv-dev-lgpl`), or GNU General Public License (GPL v2/v3 if a GPL `mpv-dev-x86_64` build is used).
- **Compliance Note:** `otterswiss-player.exe` loads `libmpv-2.dll` dynamically from the application directory via `LoadLibraryExW` without statically linking copyleft code. End users may replace `libmpv-2.dll` in the application folder with any ABI-compatible `libmpv` build.