<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v8.2.0</h1>
  <p><strong>适用于 Windows 10 / 11 (x64) 的便携式系统优化、硬件诊断、系统修复、原生实用工具、3D 查看器及多媒体播放器套件（GPU 视频 + 复古音乐）</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-8.2.0-informational" alt="Version 8.2.0" />
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>语言：</strong> <a href="README.md">Español</a> | <a href="README.en.md">English</a> | <a href="README.pt.md">Português</a> | <a href="README.fr.md">Français</a> | <a href="README.de.md">Deutsch</a> | <a href="README.it.md">Italiano</a> | <a href="README.ja.md">日本語</a> | 中文</p>
</div>

---

## ⚡ 什么是 OtterSwiss？

**OtterSwiss** 是一款完全使用 **Rust**（2024 Edition）编写、采用 **Dioxus 0.7** 无边框桌面界面的 Windows 系统维护、诊断与多媒体套件。

与依赖不透明 PowerShell 脚本或“安慰剂”式优化的工具不同，OtterSwiss 通过**原生 Win32 API 调用**、带有强制**回滚（Rollback）**的原子事务以及防竞态条件架构（anti-TOCTOU）运行。

本项目以**两个独立编译版本**发布：**GitHub 版**（带已验证自动更新器的经典安装程序）和 **Microsoft Store 版**（`--features ms-store`，移除自带更新器）。每次 GitHub Release 会发布 3 个文件：
- `OtterSwiss-Setup-vX.Y.Z.exe`：标准 Windows 安装程序，包含 GitHub 自动更新器。
- `OtterSwiss-Store-Setup-vX.Y.Z.exe`：使用 `--features ms-store` 编译的静默安装程序（无自动更新器，用于打包 MSIX）。
- `OtterSwiss-Store-vX.Y.Z-x64.zip`：Store 版的便携打包归档（`exe` + `libmpv-2.dll` + 法律声明），用于 MSIX 打包或免安装直接查看。

套件包含 **3 个独立的可执行文件**：

| 可执行文件 | 用途 |
|---|---|
| `otter_swiss.exe` | 主套件（系统优化、工具、诊断、3D 查看/编辑器与实用工具）。 |
| `otterswiss-player.exe` | 带着色器、均衡器与 FLAC 音频提取的 GPU 视频播放器。 |
| `otterswiss-audio.exe` | 带频谱分析仪、均衡器与播放列表的复古音乐播放器。 |

当打开视频、音频或 3D 模型文件（`.stl`、`.obj`、`.glb`、`.gltf`）时，`otter_swiss.exe` 会自动识别并直接启动对应的独立播放器或 3D 查看器窗口，无需加载完整主套件。界面支持 **8 种语言**（ES、EN、PT、FR、DE、IT、JA、ZH）以及包含动态星空的 **星夜（Starry Night）** 主题。

---

## 🚀 模块与功能

1. **🛡️ 事务型优化面板：** 自适应硬件配置（`LowEnd`、`MidRange`、`HighEnd`）、强制原子备份（`backup.json`）、待重启检测以及实时状态的 *opt-in* 可选优化项。
2. **🔍 原生硬件检测与磁盘健康（S.M.A.R.T. / NVMe）：** CPU（P-Core 与 E-Core）、SMBIOS（`RSMB`）、DXGI 物理 GPU 枚举以及 NVMe/ATA S.M.A.R.T. 健康状态。
3. **🌡️ 实时温度监控：** NVMe/SSD 磁盘、NVIDIA GPU（`nvml.dll`）、AMD GPU（`atiadlxx.dll`）与 ACPI 温区。
4. **🧹 安全系统清理：** 基于 `HANDLE` 的防 TOCTOU 保护，清理临时文件、缓存、Windows Update 下载与回收站，不触碰 Prefetch。
5. **🔲 安全 Windows 精简器：** 无弹窗静默卸载 AppX/UWP 应用，支持一键还原。
6. **🌐 网络与 DNS 优化器：** ICMP/TCP:53 实时延迟测试并通过 `SetInterfaceDnsSettings` 应用设置。
7. **📦 应用商店与运行库：** 经 SHA-256 / Authenticode 校验的软件目录，以及通过降权令牌调用 `winget msstore` 恢复内置 UWP 应用。
8. **🗑️ 深度卸载器：** `HKLM`/`HKCU` 清单、真实磁盘占用计算与残留清理。
9. **🗜️ 开源压缩工具：** 通过 Windows 右键菜单原生压缩和解压 **ZIP**、**7Z** 与 **TAR.GZ**。
10. **🔄 GitHub Releases 自动更新：** 原生 HTTPS 检测与校验下载。
11. **🚀 启动项管理器：** `Run`/`RunOnce`、Startup 文件夹、计划任务、系统服务与 Authenticode 数字签名检查。
12. **📊 磁盘空间与重复文件分析：** 跳过重解析点的并行扫描、**Treemap** 视图、三阶段查重（大小 → 16 KB → SHA-256）以及安全移至回收站。
13. **📈 实时进程与网络连接监控：** CPU %、内存、磁盘 I/O、防蓝屏系统进程保护以及 TCP/UDP 套接字列表。
14. **🎬 GPU 视频播放器（`otterswiss-player.exe`）：** GPU 版 `libmpv`、GPU SmoothMotion（`Oversample` / `Mitchell`）与基于便携式 VapourSynth 的 **实时 RIFE**（`<exe>\vs\`，支持 `720p` 选项、HDR 保护与基于真实进度的 `Oversample` 自动回退）及可选离线 RIFE NCNN 2× 补帧（Vulkan，`.mkv`）、仿 FSR（参考 AMD FidelityFX CAS，MIT）/ 仿 Anime4K 着色器、10 段均衡器与 FLAC 提取。
15. **🧰 系统健康与修复（`工具`）：** 原生还原点（`srclient.dll`）、`DISM`、`SFC /scannow`、网络重置与 `powercfg /requests`。
16. **🎵 复古音乐播放器（`otterswiss-audio.exe`）：** 琥珀色 LCD 显示屏、16 段频谱分析仪、10 段均衡器与播放列表。
17. **🧊 离线 3D 查看器与编辑器（`--viewer3d`）：** 支持 `.stl`（ASCII 与二进制）、`.obj`、`.glb` 和 `.gltf` 的独立窗口，基于 WebGL2，提供着色模式切换、网格/坐标轴、旋转/缩放/平移、法线翻转及本地保存（**保存** / **另存为…**），并集成到 Windows 11 右键菜单和“打开方式”中。

---

## 🛡️ 反安慰剂原则

OtterSwiss **不会**禁用内存压缩、删除分页文件（`pagefile.sys`）、篡改 `HPET`、降低 TCP Auto-Tuning 性能或关闭 Windows Defender。

---

## 🛠️ 编译与开发

需要 [Rust 1.93+](https://rustup.rs/)（`stable-x86_64-pc-windows-msvc`）、多媒体功能需在可执行文件同目录放置 `libmpv-2.dll`（LGPL x64），可选 [Inno Setup 6+](https://jrsoftware.org/isdl.php) 用于制作安装包。

```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

---

## 📄 许可证

基于 [MIT](LICENSE) 许可证开源发布。
