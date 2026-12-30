[English](README.md) | [Русский](docs/README.ru.md) | [Deutsch](docs/README.de.md) | [Français](docs/README.fr.md) | [Español](docs/README.es.md) | [中文](docs/README.zh.md)

# Slovotok (`Словоток`)

<p align="left">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=flat-square&color=0A815E&logo=github" alt="Latest release" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/andrej-gorochko/slovotok/ci.yml?branch=main&style=flat-square&logo=githubactions&label=CI" alt="CI status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-0A815E?style=flat-square" alt="License GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/Speech-75%20languages-10B981?style=flat-square" alt="75 speech languages" />
  <img src="https://img.shields.io/badge/UI-7%20languages-3B82F6?style=flat-square" alt="7 UI languages" />
</p>

Offline local voice dictation and audio transcription desktop app for **Windows 10/11 x64** and **Linux x86_64**, written in pure **Rust** (`Win32 / Direct2D / WASAPI / WinHTTP` on Windows; `GTK 4 / ksni / x11rb / ALSA / PulseAudio / PipeWire` on Linux) on top of **[tinyasr v10](https://github.com/dkaraush/tinyasr)** (`commit 39021c5372df3d311c9968583c60331e03ab097b`).

Fork of [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`v0.3.2`, commit `38d9f6d`), licensed under **GPL-3.0-or-later**.

- Repository: https://github.com/andrej-gorochko/slovotok
- Latest release (`slovotok.exe`, `slovotok-linux-x86_64.tar.gz`, `SHA256SUMS.txt`, licenses): https://github.com/andrej-gorochko/slovotok/releases/latest
- Changelog: [CHANGELOG.md](CHANGELOG.md)

<p align="center">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe"><img src="https://img.shields.io/badge/Download%20Windows%20x64-slovotok.exe-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0id2hpdGUiPjxwYXRoIGQ9Ik0wIDMuNDQ5TDkuNzUgMi4xdjkuNDUxSDBtMTAuOTQ5LTkuNjAyTDI0IDB2MTEuNEgxMC45NDlNMCAxMi42aDkuNzV2OS40NTFMMCAyMC42OTlNMTAuOTQ5IDEyLjZIMjRWMjRsLTEyLjktMS44MDEiLz48L3N2Zz4%3D" alt="Download Slovotok for Windows x64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz"><img src="https://img.shields.io/badge/Download%20Linux%20x86__64-.tar.gz-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Download Slovotok for Linux x86_64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=for-the-badge&label=All%20Releases&color=0A815E&logo=github&logoColor=white" alt="All GitHub Releases" height="36" /></a>
</p>

<p align="center">
  <img src="docs/assets/screenshot-en.png" alt="Slovotok settings — Dictation tab (English UI)" width="49%" />
  <img src="docs/assets/screenshot-languages.png" alt="Slovotok settings — Languages tab (75 languages)" width="49%" />
</p>

## Features

1. **Global voice dictation into any window** — **Hybrid**, **Push-to-Talk**, and **Toggle (Hands-Free)** modes, clickable **Finish (`■`) / Cancel (`✕`)** overlay buttons without stealing focus, and **mouse button hotkeys (`Mouse3` / `Mouse4` / `Mouse5`)**.
2. **Clipboard paste & live typing + `tinypar`** — safe clipboard paste with automatic restore or incremental **live typing (`LiveTyper`)** directly into the active window (with focus-change and held-modifier guards), plus automatic punctuation and paragraph breaks (`tinypar`).
3. **Automatic spoken language detection (`tinylid`)** — embedded neural language identification model (~3.9 MB) paired with Silero VAD and calibrated confidence thresholds. Displays the active language badge (`RU`, `EN`, `UK`, …) in the floating overlay.
4. **75 speech languages (38 Hugging Face packs)** — the base `en-ru-uk` pack, `Silero VAD`, `tinylid`, and `tinypar` are embedded into the binary at build time. The remaining 37 packs are downloaded on demand with progress, cancellation, gzip verification, and streamed `Models::load_file` loading.
5. **7 UI languages** — automatic OS locale detection (`Auto`) plus instant switching without restart between **Russian**, **English**, **Ukrainian**, **German**, **French**, **Spanish**, and **Simplified Chinese**.
6. **Custom dictionary & post-processing** — neural **Context Biasing** (`set_context_phrases`, up to 32 active terms with configurable boost strength) plus deterministic replacements (`from => to`) with Unicode word-boundary matching.
7. **Audio file transcription & history** — streamed decoding of WAV / MP3 / M4A / OGG / Opus / FLAC / AAC / MKV via `tinyasr::Transcription` (~2–3 MiB audio RAM), export to `.txt` and `.srt` subtitles, and dictation history (up to **50 entries**).

> Upstream auto-update checks and self-replacement from `sefga/dictor-tinyasr` are disabled (`auto_check_updates: false`) so this fork cannot overwrite itself with the original `dictor.exe`.

## Platforms & Downloads

Download the latest release from [GitHub Releases](https://github.com/andrej-gorochko/slovotok/releases/latest):

| Platform | Asset | Contents |
| --- | --- | --- |
| **Windows 10/11 x64** | [`slovotok.exe`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe) | Portable single-file executable (static CRT) |
| **Linux x86_64** | [`slovotok-linux-x86_64.tar.gz`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz) | `slovotok`, `slovotok.desktop`, `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md` |
| **Checksums** | [`SHA256SUMS.txt`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/SHA256SUMS.txt) | SHA-256 verification hashes for all release binaries |

## Linux Runtime Requirements & Wayland / X11 Notes

Core runtime libraries: `libgtk-4-1` and `libasound2` (plus `curl` and `sha256sum` for optional language pack downloads, `xdg-open` for opening folders/links, and `pw-play` / `paplay` / `aplay` for optional sound cues).

- **Wayland:** install `wl-clipboard` (`wl-copy` / `wl-paste`) and `wtype` (or `ydotool`) for clipboard paste and live typing. Because Wayland restricts global keyboard hooks, bind desktop compositor shortcuts to:
  - `slovotok --toggle` — start/stop dictation
  - `slovotok --cancel` — cancel the current dictation
- **X11:** install `xclip` (or `xsel`) and `xdotool`. Global hotkey polling via `x11rb` works automatically on X11 (and XWayland sessions).

### CLI Flags (Linux / Unix)

| Flag | Description |
| --- | --- |
| `--toggle` | Toggle dictation in the running instance |
| `--cancel` | Cancel active dictation in the running instance |
| `--settings` | Open or focus the Settings window of the running instance |
| `--help`, `-h` | Show usage help |
| `--version`, `-V` | Show version information |

## Data Directories & Autostart

- **Windows:** `%APPDATA%\Slovotok\` (`config.json`, `dictionary.json`, `history.json`, `models\`, `recordings\`, `app.log`)
- **Linux:** `~/.local/share/Slovotok/` (or `$XDG_DATA_HOME/Slovotok/`)
  - **Linux autostart entry:** `~/.config/autostart/slovotok.desktop` (or `$XDG_CONFIG_HOME/autostart/slovotok.desktop`)

## Build from Source

Compressed `.gz` model weights are not committed to git — the fetch scripts download them and verify valid gzip headers before building.

### Windows (MSVC)

Requirements: Rust (MSVC toolchain) and Visual Studio Build Tools.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1
cargo test --all-targets --locked
cargo build --release --locked
```

Output binary: `target\release\slovotok.exe`.

### Linux (`x86_64`)

Install development packages first:

- **Debian / Ubuntu:**
  ```bash
  sudo apt install pkg-config libasound2-dev libgtk-4-dev libglib2.0-dev
  ```
- **Fedora:**
  ```bash
  sudo dnf install pkg-config alsa-lib-devel gtk4-devel glib2-devel
  ```
- **Arch Linux:**
  ```bash
  sudo pacman -S pkgconf alsa-lib gtk4 glib2
  ```

Then fetch models, test, and build:

```bash
bash scripts/fetch-models.sh
cargo test --all-targets --locked
cargo build --release --locked
```

Output binary: `target/release/slovotok`.

## Privacy & Local Processing

- Speech recognition, VAD, language identification, and paragraph formatting run **100% locally on your CPU**.
- Microphone audio, dictation history, and custom dictionary entries **never leave your device**; there is **zero telemetry**.
- Network requests occur **only on explicit user action** when downloading additional language packs from `huggingface.co` (`TelegramMessenger/TinyASR`) or the fallback mirror `raw.githubusercontent.com` (`dkaraush/tinyasr`).
- Automatic update checks against upstream `sefga/dictor-tinyasr` are disabled (`auto_check_updates: false`).

## License, Attribution & Trademarks

This project is licensed under [GPL-3.0-or-later](LICENSE). Full component notices and verbatim license texts are provided in [NOTICE](NOTICE) and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

- Engine & models: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) / [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (`GPL-3.0-or-later`). Models are trained primarily on [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (`CC BY 3.0`).
- Desktop application base: [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`GPL-3.0-or-later`).
- Voice activity detection: [Silero VAD](https://github.com/snakers4/silero-vad) (`MIT`).
- Audio decoders: `Symphonia` and `symphonia-opus` (`MPL-2.0`, combined under MPL-2.0 Section 3.3).
- Linux desktop libraries: `gtk4-rs` (`MIT`) dynamically linked with `GTK 4` (`LGPL-2.1+`), `ksni` (`Unlicense`), and `x11rb` (`MIT` / `Apache-2.0`).

**Trademark Disclaimer:** Slovotok (`Словоток`) is an independent open-source project and is **NOT** affiliated with, endorsed by, or sponsored by Telegram Messenger Inc. or OpenAI. All trademarks belong to their respective owners.
