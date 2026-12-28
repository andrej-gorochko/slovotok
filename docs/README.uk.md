[English](../README.md) | [Русский](README.ru.md) | [Українська](README.uk.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [中文](README.zh.md)

# Словоток (`Slovotok`)

<p align="left">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=flat-square&color=0A815E&logo=github" alt="Latest release" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/andrej-gorochko/slovotok/ci.yml?branch=main&style=flat-square&logo=githubactions&label=CI" alt="CI status" /></a>
  <a href="../LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-0A815E?style=flat-square" alt="License GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/%D0%9C%D0%BE%D0%B2%D0%BB%D0%B5%D0%BD%D0%BD%D1%8F-75%20%D0%BC%D0%BE%D0%B2-10B981?style=flat-square" alt="75 speech languages" />
  <img src="https://img.shields.io/badge/%D0%86%D0%BD%D1%82%D0%B5%D1%80%D1%84%D0%B5%D0%B9%D1%81-7%20%D0%BC%D0%BE%D0%B2-3B82F6?style=flat-square" alt="7 UI languages" />
</p>

Локальний офлайн-застосунок голосового введення та розшифрування аудіо для **Windows 10/11 x64** і **Linux x86_64** на чистому **Rust** (`Win32 / Direct2D / WASAPI / WinHTTP` на Windows; `GTK 4 / ksni / x11rb / ALSA / PulseAudio / PipeWire` на Linux) на базі **[tinyasr v10](https://github.com/dkaraush/tinyasr)** (`commit 39021c5372df3d311c9968583c60331e03ab097b`).

Форк [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`v0.3.2`, commit `38d9f6d`), поширюється за ліцензією **GPL-3.0-or-later**.

- Репозиторій: https://github.com/andrej-gorochko/slovotok
- Останній реліз (`slovotok.exe`, `slovotok-linux-x86_64.tar.gz`, `SHA256SUMS.txt`, ліцензії): https://github.com/andrej-gorochko/slovotok/releases/latest
- Історія змін: [CHANGELOG.md](../CHANGELOG.md)

<p align="center">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe"><img src="https://img.shields.io/badge/%D0%97%D0%B0%D0%B2%D0%B0%D0%BD%D1%82%D0%B0%D0%B6%D0%B8%D1%82%D0%B8%20%D0%B4%D0%BB%D1%8F%20Windows%20x64-slovotok.exe-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0id2hpdGUiPjxwYXRoIGQ9Ik0wIDMuNDQ5TDkuNzUgMi4xdjkuNDUxSDBtMTAuOTQ5LTkuNjAyTDI0IDB2MTEuNEgxMC45NDlNMCAxMi42aDkuNzV2OS40NTFMMCAyMC42OTlNMTAuOTQ5IDEyLjZIMjRWMjRsLTEyLjktMS44MDEiLz48L3N2Zz4%3D" alt="Завантажити Словоток для Windows x64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz"><img src="https://img.shields.io/badge/%D0%97%D0%B0%D0%B2%D0%B0%D0%BD%D1%82%D0%B0%D0%B6%D0%B8%D1%82%D0%B8%20%D0%B4%D0%BB%D1%8F%20Linux%20x86__64-.tar.gz-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Завантажити Словоток для Linux x86_64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=for-the-badge&label=%D0%A3%D1%81%D1%96%20%D1%80%D0%B5%D0%BB%D1%96%D0%B7%D0%B8&color=0A815E&logo=github&logoColor=white" alt="Усі релізи на GitHub" height="36" /></a>
</p>

<p align="center">
  <img src="assets/screenshot-ru.png" alt="Налаштування Словоток — вкладка Диктування" width="49%" />
  <img src="assets/screenshot-languages.png" alt="Налаштування Словоток — вкладка Мови (75 мов)" width="49%" />
</p>

## Можливості

1. **Глобальне голосове введення в будь-яке вікно** — режими **Гібрид**, **Утримання (Push-to-Talk)** і **Перемикання (Toggle / Hands-Free)**.
2. **Вставка через буфер обміну та живе друкування + `tinypar`** — безпечна вставка через буфер обміну з відновленням вмісту або інкрементальне **живе друкування (`LiveTyper`)** просто в активне вікно (із захистом від зміни фокусу та затиснутих модифікаторів), плюс автоматична пунктуація та розбиття на абзаци (`tinypar`).
3. **Автовизначення мови мовлення (`tinylid`)** — вбудована нейромережа визначення мови (~3,9 МБ) разом із Silero VAD та каліброваними порогами впевненості. Показує поточний бейдж мови (`RU`, `EN`, `UK`, …) у плаваючому оверлеї.
4. **75 мов мовлення (38 пакетів Hugging Face)** — базовий пакет `en-ru-uk`, `Silero VAD`, `tinylid` і `tinypar` вшиваються в бінарний файл під час збірки. Решта 37 пакетів завантажуються за запитом із прогрес-баром, скасуванням, перевіркою gzip і потоковим завантаженням `Models::load_file`.
5. **7 мов інтерфейсу** — автоматичне визначення мови ОС (`Auto`) та миттєве перемикання без перезапуску між **російською**, **англійською**, **українською**, **німецькою**, **французькою**, **іспанською** та **спрощеною китайською**.
6. **Користувацький словник і постобробка** — нейромережевий **Context Biasing** (`set_context_phrases`, до 32 активних термінів із налаштуванням сили) та детерміновані автозаміни (`звідки => куди`) з перевіркою меж Unicode-слів.
7. **Розшифрування аудіофайлів та історія** — потокова обробка WAV / MP3 / M4A / OGG / Opus / FLAC / AAC / MKV через `tinyasr::Transcription` (~2–3 МіБ аудіо-RAM), експорт у `.txt` і субтитри `.srt`, а також історія до **50 диктовок**.

> Автоперевірка та самозаміна бінарного файлу з upstream-репозиторію `sefga/dictor-tinyasr` вимкнені (`auto_check_updates: false`), щоб форк не перезаписався оригінальним `dictor.exe`.

## Платформи та завантаження

Актуальні збірки доступні на [GitHub Releases](https://github.com/andrej-gorochko/slovotok/releases/latest):

| Платформа | Файл | Вміст |
| --- | --- | --- |
| **Windows 10/11 x64** | [`slovotok.exe`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe) | Портативний виконуваний файл (static CRT) |
| **Linux x86_64** | [`slovotok-linux-x86_64.tar.gz`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz) | `slovotok`, `slovotok.desktop`, `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md` |
| **Контрольні суми** | [`SHA256SUMS.txt`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/SHA256SUMS.txt) | Геші SHA-256 для перевірки цілісності релізних файлів |

## Системні вимоги Linux та особливості Wayland / X11

Базові бібліотеки середовища виконання: `libgtk-4-1` і `libasound2` (додатково: `curl` і `sha256sum` для завантаження мовних пакетів, `xdg-open` для відкриття папок/посилань, `pw-play` / `paplay` / `aplay` для звукових сигналів).

- **Wayland:** встановіть `wl-clipboard` (`wl-copy` / `wl-paste`) і `wtype` (або `ydotool`) для вставки та живого друкування. Оскільки Wayland обмежує глобальні перехоплення клавіш, призначте гарячі клавіші композитора на команди:
  - `slovotok --toggle` — почати/зупинити диктування
  - `slovotok --cancel` — скасувати поточне диктування
- **X11:** встановіть `xclip` (або `xsel`) і `xdotool`. Глобальне відстеження гарячих клавіш через `x11rb` працює автоматично в X11 (і в сесіях з XWayland).

### Прапорці CLI (Linux / Unix)

| Прапорець | Призначення |
| --- | --- |
| `--toggle` | Перемкнути диктування у запущеному екземплярі |
| `--cancel` | Скасувати активне диктування у запущеному екземплярі |
| `--settings` | Відкрити вікно налаштувань запущеного екземпляра |
| `--help`, `-h` | Показати довідку щодо параметрів |
| `--version`, `-V` | Показати версію застосунку |

## Каталоги даних і автозапуск

- **Windows:** `%APPDATA%\Slovotok\` (`config.json`, `dictionary.json`, `history.json`, `models\`, `recordings\`, `app.log`)
- **Linux:** `~/.local/share/Slovotok/` (або `$XDG_DATA_HOME/Slovotok/`)
  - **Файл автозапуску Linux:** `~/.config/autostart/slovotok.desktop` (або `$XDG_CONFIG_HOME/autostart/slovotok.desktop`)

## Збірка з вихідного коду

Стиснуті ваги моделей `.gz` не зберігаються в git — скрипти завантаження отримують їх і перевіряють заголовок gzip перед збіркою.

### Windows (MSVC)

Потрібні Rust (MSVC toolchain) і Visual Studio Build Tools.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1
cargo test --all-targets --locked
cargo build --release --locked
```

Готовий файл: `target\release\slovotok.exe`.

### Linux (`x86_64`)

Встановіть пакети розробника:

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

Потім завантажте моделі, запустіть тести та зберіть проєкт:

```bash
bash scripts/fetch-models.sh
cargo test --all-targets --locked
cargo build --release --locked
```

Готовий файл: `target/release/slovotok`.

## Приватність та обробка даних

- Розпізнавання мовлення, VAD, визначення мови та форматування абзаців працюють **повністю локально на CPU**.
- Звук із мікрофона, історія диктовок і словник **ніколи не надсилаються на зовнішні сервери**; телеметрія відсутня.
- Мережеві запити виконуються **лише за явною дією користувача** під час завантаження додаткових мовних пакетів із `huggingface.co` (`TelegramMessenger/TinyASR`) або резервного дзеркала `raw.githubusercontent.com` (`dkaraush/tinyasr`).
- Автоперевірку оновлень upstream-репозиторію `sefga/dictor-tinyasr` вимкнено (`auto_check_updates: false`).

## Ліцензія, атрибуція та торговельні марки

Проєкт поширюється за ліцензією [GPL-3.0-or-later](../LICENSE). Детальну інформацію про використані компоненти, моделі та тексти ліцензій наведено в [NOTICE](../NOTICE) і [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md).

- Рушій і моделі: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) / [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (`GPL-3.0-or-later`). Моделі навчені переважно на датасеті [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (`CC BY 3.0`).
- Базовий десктоп-каркас: [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`GPL-3.0-or-later`).
- Детектор мовлення: [Silero VAD](https://github.com/snakers4/silero-vad) (`MIT`).
- Аудіодекодери: `Symphonia` та `symphonia-opus` (`MPL-2.0`, об'єднані за розділом 3.3 MPL-2.0).
- Бібліотеки Linux: `gtk4-rs` (`MIT`) із динамічним лінкуванням `GTK 4` (`LGPL-2.1+`), `ksni` (`Unlicense`), `x11rb` (`MIT` / `Apache-2.0`).

**Відмова від афілійованості:** «Словоток» (`Slovotok`) — незалежний open-source проєкт і **не пов'язаний** із Telegram Messenger Inc. чи OpenAI, не спонсорується та не схвалюється ними. Усі торговельні марки належать їхнім законним власникам.
