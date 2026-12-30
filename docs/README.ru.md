[English](../README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [中文](README.zh.md)

# Словоток (`Slovotok`)

<p align="left">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=flat-square&color=0A815E&logo=github" alt="Latest release" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/andrej-gorochko/slovotok/ci.yml?branch=main&style=flat-square&logo=githubactions&label=CI" alt="CI status" /></a>
  <a href="../LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-0A815E?style=flat-square" alt="License GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/%D0%A0%D0%B5%D1%87%D1%8C-75%20%D1%8F%D0%B7%D1%8B%D0%BA%D0%BE%D0%B2-10B981?style=flat-square" alt="75 speech languages" />
  <img src="https://img.shields.io/badge/%D0%98%D0%BD%D1%82%D0%B5%D1%80%D1%84%D0%B5%D0%B9%D1%81-7%20%D1%8F%D0%B7%D1%8B%D0%BA%D0%BE%D0%B2-3B82F6?style=flat-square" alt="7 UI languages" />
</p>

Локальное офлайн-приложение голосового ввода и расшифровки аудио для **Windows 10/11 x64** и **Linux x86_64** на чистом **Rust** (`Win32 / Direct2D / WASAPI / WinHTTP` на Windows; `GTK 4 / ksni / x11rb / ALSA / PulseAudio / PipeWire` на Linux) на базе **[tinyasr v10](https://github.com/dkaraush/tinyasr)** (`commit 39021c5372df3d311c9968583c60331e03ab097b`).

Форк [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`v0.3.2`, commit `38d9f6d`), распространяется под лицензией **GPL-3.0-or-later**.

- Репозиторий: https://github.com/andrej-gorochko/slovotok
- Последний релиз (`slovotok.exe`, `slovotok-linux-x86_64.tar.gz`, `SHA256SUMS.txt`, лицензии): https://github.com/andrej-gorochko/slovotok/releases/latest
- История изменений: [CHANGELOG.md](../CHANGELOG.md)

<p align="center">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe"><img src="https://img.shields.io/badge/%D0%A1%D0%BA%D0%B0%D1%87%D0%B0%D1%82%D1%8C%20%D0%B4%D0%BB%D1%8F%20Windows%20x64-slovotok.exe-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0id2hpdGUiPjxwYXRoIGQ9Ik0wIDMuNDQ5TDkuNzUgMi4xdjkuNDUxSDBtMTAuOTQ5LTkuNjAyTDI0IDB2MTEuNEgxMC45NDlNMCAxMi42aDkuNzV2OS40NTFMMCAyMC42OTlNMTAuOTQ5IDEyLjZIMjRWMjRsLTEyLjktMS44MDEiLz48L3N2Zz4%3D" alt="Скачать Словоток для Windows x64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz"><img src="https://img.shields.io/badge/%D0%A1%D0%BA%D0%B0%D1%87%D0%B0%D1%82%D1%8C%20%D0%B4%D0%BB%D1%8F%20Linux%20x86__64-.tar.gz-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Скачать Словоток для Linux x86_64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=for-the-badge&label=%D0%92%D1%81%D0%B5%20%D1%80%D0%B5%D0%BB%D0%B8%D0%B7%D1%8B&color=0A815E&logo=github&logoColor=white" alt="Все релизы на GitHub" height="36" /></a>
</p>

<p align="center">
  <img src="assets/screenshot-ru.png" alt="Настройки Словоток — вкладка Диктовка (русский интерфейс)" width="49%" />
  <img src="assets/screenshot-languages.png" alt="Настройки Словоток — вкладка Языки (75 языков)" width="49%" />
</p>

## Возможности

1. **Глобальный голосовой ввод в любое окно** — режимы **Гибрид**, **Удержание (Push-to-Talk)** и **Переключение (Toggle / Hands-Free)**, кликабельные кнопки **Завершить (`■`) / Отмена (`✕`)** на оверлее без потери фокуса и назначение **кнопок мыши (`Mouse3` / `Mouse4` / `Mouse5`)** как хоткея.
2. **Вставка через буфер обмена и живая печать + `tinypar`** — безопасная вставка через буфер обмена с восстановлением содержимого либо инкрементальная **живая печать (`LiveTyper`)** прямо в активное окно (с защитой от смены фокуса и зажатых модификаторов), плюс автоматическая пунктуация и разбивка на абзацы (`tinypar`).
3. **Автоопределение языка речи (`tinylid`)** — встроенная нейросеть определения языка (~3,9 МБ) вместе с Silero VAD и калиброванными порогами уверенности. Показывает текущий бейдж языка (`RU`, `EN`, `UK`, …) в плавающем оверлее.
4. **75 языков речи (38 пакетов Hugging Face)** — базовый пакет `en-ru-uk`, `Silero VAD`, `tinylid` и `tinypar` вшиваются в бинарник при сборке. Остальные 37 пакетов скачиваются по запросу с прогрессбаром, отменой, проверкой gzip и потоковой загрузкой `Models::load_file`.
5. **7 языков интерфейса** — автоматическое определение языка ОС (`Auto`) и мгновенное переключение без перезапуска между **русским**, **английским**, **украинским**, **немецким**, **французским**, **испанским** и **упрощённым китайским**.
6. **Пользовательский словарь и постобработка** — нейросетевой **Context Biasing** (`set_context_phrases`, до 32 активных терминов с настройкой силы) и детерминированные автозамены (`откуда => куда`) с проверкой границ Unicode-слов.
7. **Расшифровка аудиофайлов и история** — потоковая обработка WAV / MP3 / M4A / OGG / Opus / FLAC / AAC / MKV через `tinyasr::Transcription` (~2–3 МиБ аудио-RAM), сохранение в `.txt` и субтитры `.srt`, а также история до **50 диктовок**.

> Автопроверка и самозамена бинарника из upstream-репозитория `sefga/dictor-tinyasr` отключены (`auto_check_updates: false`), чтобы форк не перезаписался оригинальным `dictor.exe`.

## Платформы и загрузки

Актуальные сборки доступны в разделе [GitHub Releases](https://github.com/andrej-gorochko/slovotok/releases/latest):

| Платформа | Файл | Содержимое |
| --- | --- | --- |
| **Windows 10/11 x64** | [`slovotok.exe`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe) | Портативный исполняемый файл (static CRT) |
| **Linux x86_64** | [`slovotok-linux-x86_64.tar.gz`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz) | `slovotok`, `slovotok.desktop`, `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md` |
| **Контрольные суммы** | [`SHA256SUMS.txt`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/SHA256SUMS.txt) | Хэши SHA-256 для проверки целостности релизных файлов |

## Требования к окружению Linux и особенности Wayland / X11

Базовые библиотеки среды выполнения: `libgtk-4-1` и `libasound2` (дополнительно: `curl` и `sha256sum` для загрузки языковых пакетов, `xdg-open` для открытия папок/ссылок, `pw-play` / `paplay` / `aplay` для звуковых сигналов).

- **Wayland:** установите `wl-clipboard` (`wl-copy` / `wl-paste`) и `wtype` (или `ydotool`) для вставки и живой печати. Поскольку Wayland ограничивает глобальные перехваты клавиш, назначьте горячие клавиши композитора на команды:
  - `slovotok --toggle` — начать/остановить диктовку
  - `slovotok --cancel` — отменить текущую диктовку
- **X11:** установите `xclip` (или `xsel`) и `xdotool`. Глобальное отслеживание горячих клавиш через `x11rb` работает автоматически на X11 (и в сессиях с XWayland).

### Флаги CLI (Linux / Unix)

| Флаг | Назначение |
| --- | --- |
| `--toggle` | Переключить диктовку в запущенном экземпляре |
| `--cancel` | Отменить активную диктовку в запущенном экземпляре |
| `--settings` | Открыть окно настроек запущенного экземпляра |
| `--help`, `-h` | Показать справку по параметрам |
| `--version`, `-V` | Показать версию приложения |

## Каталоги данных и автозапуск

- **Windows:** `%APPDATA%\Slovotok\` (`config.json`, `dictionary.json`, `history.json`, `models\`, `recordings\`, `app.log`)
- **Linux:** `~/.local/share/Slovotok/` (или `$XDG_DATA_HOME/Slovotok/`)
  - **Файл автозапуска Linux:** `~/.config/autostart/slovotok.desktop` (или `$XDG_CONFIG_HOME/autostart/slovotok.desktop`)

## Сборка из исходников

Сжатые веса моделей `.gz` не хранятся в git — скрипты загрузки скачивают их и проверяют заголовок gzip перед сборкой.

### Windows (MSVC)

Требуются Rust (MSVC toolchain) и Visual Studio Build Tools.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1
cargo test --all-targets --locked
cargo build --release --locked
```

Готовый файл: `target\release\slovotok.exe`.

### Linux (`x86_64`)

Установите пакеты разработчика:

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

Затем скачайте модели, запустите тесты и соберите проект:

```bash
bash scripts/fetch-models.sh
cargo test --all-targets --locked
cargo build --release --locked
```

Готовый файл: `target/release/slovotok`.

## Приватность и обработка данных

- Распознавание речи, VAD, определение языка и форматирование абзацев работают **полностью локально на CPU**.
- Звук с микрофона, история диктовок и словарь **никогда не отправляются на внешние серверы**; телеметрия отсутствует.
- Сетевые запросы выполняются **только по явному действию пользователя** при скачивании дополнительных языковых пакетов с `huggingface.co` (`TelegramMessenger/TinyASR`) или резервного зеркала `raw.githubusercontent.com` (`dkaraush/tinyasr`).
- Автопроверка обновлений upstream-репозитория `sefga/dictor-tinyasr` отключена (`auto_check_updates: false`).

## Лицензия, атрибуция и товарные знаки

Проект распространяется под лицензией [GPL-3.0-or-later](../LICENSE). Подробная информация об использованных компонентах, моделях и текстах лицензий приведена в [NOTICE](../NOTICE) и [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md).

- Движок и модели: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) / [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (`GPL-3.0-or-later`). Модели обучены преимущественно на датасете [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (`CC BY 3.0`).
- Базовый десктоп-каркас: [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`GPL-3.0-or-later`).
- Детектор речи: [Silero VAD](https://github.com/snakers4/silero-vad) (`MIT`).
- Аудиодекодеры: `Symphonia` и `symphonia-opus` (`MPL-2.0`, объединены по разделу 3.3 MPL-2.0).
- Библиотеки Linux: `gtk4-rs` (`MIT`) с динамической линковкой `GTK 4` (`LGPL-2.1+`), `ksni` (`Unlicense`), `x11rb` (`MIT` / `Apache-2.0`).

**Отказ от аффилированности:** «Словоток» (`Slovotok`) — независимый open-source проект и **не связан** с Telegram Messenger Inc. или OpenAI, не спонсируется и не одобряется ими. Все товарные знаки принадлежат их законным владельцам.
