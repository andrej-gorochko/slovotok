[English](../README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [中文](README.zh.md)

# Slovotok（`Словоток`）

<p align="left">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=flat-square&color=0A815E&logo=github" alt="Latest release" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/andrej-gorochko/slovotok/ci.yml?branch=main&style=flat-square&logo=githubactions&label=CI" alt="CI status" /></a>
  <a href="../LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-0A815E?style=flat-square" alt="License GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/%E8%AF%AD%E9%9F%B3-75%20%E7%A7%8D%E8%AF%AD%E8%A8%80-10B981?style=flat-square" alt="75 speech languages" />
  <img src="https://img.shields.io/badge/%E7%95%8C%E9%9D%A2-7%20%E7%A7%8D%E8%AF%AD%E8%A8%80-3B82F6?style=flat-square" alt="7 UI languages" />
</p>

适用于 **Windows 10/11 x64** 与 **Linux x86_64** 的纯 **Rust** 离线语音听写与音频转录桌面应用（Windows：`Win32 / Direct2D / WASAPI / WinHTTP`；Linux：`GTK 4 / ksni / x11rb / ALSA / PulseAudio / PipeWire`），基于 **[tinyasr v10](https://github.com/dkaraush/tinyasr)**（`commit 39021c5372df3d311c9968583c60331e03ab097b`）。

本仓库复刻自 [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr)（`v0.3.2`，commit `38d9f6d`），采用 **GPL-3.0-or-later** 许可证发布。

- 仓库地址：https://github.com/andrej-gorochko/slovotok
- 最新版本（`slovotok.exe`、`slovotok-linux-x86_64.tar.gz`、`SHA256SUMS.txt`、许可证）：https://github.com/andrej-gorochko/slovotok/releases/latest
- 更新日志：[CHANGELOG.md](../CHANGELOG.md)

<p align="center">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe"><img src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD%20Windows%20x64-slovotok.exe-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0id2hpdGUiPjxwYXRoIGQ9Ik0wIDMuNDQ5TDkuNzUgMi4xdjkuNDUxSDBtMTAuOTQ5LTkuNjAyTDI0IDB2MTEuNEgxMC45NDlNMCAxMi42aDkuNzV2OS40NTFMMCAyMC42OTlNMTAuOTQ5IDEyLjZIMjRWMjRsLTEyLjktMS44MDEiLz48L3N2Zz4%3D" alt="下载 Slovotok Windows x64 版本" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz"><img src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD%20Linux%20x86__64-.tar.gz-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="下载 Slovotok Linux x86_64 版本" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=for-the-badge&label=%E6%89%80%E6%9C%89%E7%89%88%E6%9C%AC&color=0A815E&logo=github&logoColor=white" alt="GitHub 所有版本" height="36" /></a>
</p>

<p align="center">
  <img src="assets/screenshot-en.png" alt="Slovotok 设置 — 听写标签页" width="49%" />
  <img src="assets/screenshot-languages.png" alt="Slovotok 设置 — 语言标签页（75 种语言）" width="49%" />
</p>

## 功能特性

1. **任意窗口全局语音听写** — 支持**混合（Hybrid）**、**按住说话（Push-to-Talk）**和**切换（Toggle / 免提）**三种模式，悬浮条提供不抢占焦点的**完成（`■`）/ 取消（`✕`）**按钮，并支持绑定**鼠标中键/侧键（`Mouse3` / `Mouse4` / `Mouse5`）**作为热键。
2. **剪贴板粘贴与实时输入 + `tinypar`** — 支持安全剪贴板粘贴并自动恢复原内容，或使用增量**实时打字（`LiveTyper`）**直接输入到当前窗口（内置焦点变更与修饰键防冲突保护），并支持 `tinypar` 自动标点与分段。
3. **自动语种识别（`tinylid`）** — 内置神经语种识别模型（约 3.9 MB），配合 Silero VAD 与校准置信度阈值，在悬浮条中显示当前语言徽章（`RU`、`EN`、`UK` 等）。
4. **75 种语音语言（38 个 Hugging Face 语言包）** — 基础包 `en-ru-uk`、`Silero VAD`、`tinylid` 与 `tinypar` 在构建时嵌入程序。其余 37 个语言包按需下载，支持进度显示、取消、gzip 校验及 `Models::load_file` 流式加载。
5. **7 种界面语言** — 支持自动检测系统区域（`Auto`），并可在不重启的情况下即时切换：**俄语、英语、乌克兰语、德语、法语、西班牙语和简体中文**。
6. **自定义词典与后处理** — 支持神经 **Context Biasing**（`set_context_phrases`，最多 32 个启用词条，可调节增强强度）及带 Unicode 词边界检查的确定性替换规则（`原词 => 目标词`）。
7. **音频文件转录与历史记录** — 通过 `tinyasr::Transcription` 流式解码 WAV / MP3 / M4A / OGG / Opus / FLAC / AAC / MKV（音频内存仅约 2–3 MiB），可导出 `.txt` 与 `.srt` 字幕，并保存最多 **50 条**听写历史。

> 已禁用针对上游仓库 `sefga/dictor-tinyasr` 的自动更新检查与自替换逻辑（`auto_check_updates: false`），防止本分支被原版 `dictor.exe` 覆盖。

## 平台与下载

请前往 [GitHub Releases](https://github.com/andrej-gorochko/slovotok/releases/latest) 下载最新版本：

| 平台 | 文件 | 包含内容 |
| --- | --- | --- |
| **Windows 10/11 x64** | [`slovotok.exe`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe) | 便携单文件可执行程序（静态 CRT） |
| **Linux x86_64** | [`slovotok-linux-x86_64.tar.gz`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz) | `slovotok`、`slovotok.desktop`、`LICENSE`、`NOTICE`、`THIRD_PARTY_LICENSES.md` |
| **校验和** | [`SHA256SUMS.txt`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/SHA256SUMS.txt) | 所有发布文件的 SHA-256 校验值 |

## Linux 运行依赖与 Wayland / X11 说明

基础运行库：`libgtk-4-1` 与 `libasound2`（可选依赖：用于下载语言包的 `curl` 与 `sha256sum`、用于打开目录/链接的 `xdg-open`，以及用于提示音的 `pw-play` / `paplay` / `aplay`）。

- **Wayland：** 请安装 `wl-clipboard`（`wl-copy` / `wl-paste`）以及 `wtype`（或 `ydotool`）以启用自动粘贴和实时输入。由于 Wayland 限制全局键盘钩子，请在桌面合成器中绑定快捷键到：
  - `slovotok --toggle` — 开始/停止听写
  - `slovotok --cancel` — 取消当前听写
- **X11：** 请安装 `xclip`（或 `xsel`）和 `xdotool`。在 X11（及 XWayland 会话）下，`x11rb` 全局热键轮询可自动工作。

### 命令行参数（Linux / Unix）

| 参数 | 说明 |
| --- | --- |
| `--toggle` | 在已运行的实例中切换听写状态 |
| `--cancel` | 在已运行的实例中取消当前听写 |
| `--settings` | 打开已运行实例的设置窗口 |
| `--help`, `-h` | 显示帮助信息 |
| `--version`, `-V` | 显示版本信息 |

## 数据目录与开机自启

- **Windows：** `%APPDATA%\Slovotok\`（`config.json`、`dictionary.json`、`history.json`、`models\`、`recordings\`、`app.log`）
- **Linux：** `~/.local/share/Slovotok/`（或 `$XDG_DATA_HOME/Slovotok/`）
  - **Linux 自启动文件：** `~/.config/autostart/slovotok.desktop`（或 `$XDG_CONFIG_HOME/autostart/slovotok.desktop`）

## 从源码构建

压缩的模型权重（`.gz`）不会提交到 git 仓库；构建前请使用脚本下载并校验 gzip 文件头。

### Windows (MSVC)

依赖：Rust（MSVC 工具链）和 Visual Studio Build Tools。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1
cargo test --all-targets --locked
cargo build --release --locked
```

输出文件：`target\release\slovotok.exe`。

### Linux (`x86_64`)

先安装系统开发包：

- **Debian / Ubuntu：**
  ```bash
  sudo apt install pkg-config libasound2-dev libgtk-4-dev libglib2.0-dev
  ```
- **Fedora：**
  ```bash
  sudo dnf install pkg-config alsa-lib-devel gtk4-devel glib2-devel
  ```
- **Arch Linux：**
  ```bash
  sudo pacman -S pkgconf alsa-lib gtk4 glib2
  ```

然后下载模型、运行测试并构建：

```bash
bash scripts/fetch-models.sh
cargo test --all-targets --locked
cargo build --release --locked
```

输出文件：`target/release/slovotok`。

## 隐私与本地处理

- 语音识别、VAD、语种识别与自动分段均**100% 在本地 CPU 上运行**。
- 麦克风音频、听写历史与自定义词典**永远不会离开您的设备**，**零遥测**。
- **仅在用户显式操作时**才会发起网络请求，从 `huggingface.co`（`TelegramMessenger/TinyASR`）或备用镜像 `raw.githubusercontent.com`（`dkaraush/tinyasr`）下载额外语言包。
- 针对上游 `sefga/dictor-tinyasr` 的自动更新检查已禁用（`auto_check_updates: false`）。

## 许可证、致谢与商标声明

本项目采用 [GPL-3.0-or-later](../LICENSE) 许可证发布。完整的第三方组件说明与许可证全文请参阅 [NOTICE](../NOTICE) 和 [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md)。

- 引擎与模型：[dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) / [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)（`GPL-3.0-or-later`）。模型主要基于 [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) 数据集（`CC BY 3.0`）训练。
- 桌面应用基础：[sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr)（`GPL-3.0-or-later`）。
- 语音活动检测：[Silero VAD](https://github.com/snakers4/silero-vad)（`MIT`）。
- 音频解码器：`Symphonia` 与 `symphonia-opus`（`MPL-2.0`，依据 MPL-2.0 第 3.3 条合并分发）。
- Linux 桌面库：`gtk4-rs`（`MIT`），动态链接 `GTK 4`（`LGPL-2.1+`）、`ksni`（`Unlicense`）及 `x11rb`（`MIT` / `Apache-2.0`）。

**商标声明：** Slovotok（`Словоток`）是一个独立的开源项目，与 Telegram Messenger Inc. 或 OpenAI **无任何关联**，亦未获得其赞助或背书。所有商标均归其各自所有者所有。
