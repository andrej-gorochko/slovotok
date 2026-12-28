# Словоток (`slovotok`)

Локальное офлайн-приложение голосового ввода и расшифровки аудио для **Windows 10/11 x64** на чистом **Rust (`Win32 / Direct2D / WASAPI / WinHTTP`)** на базе **[tinyasr v10](https://github.com/dkaraush/tinyasr)** (`commit 39021c5372df3d311c9968583c60331e03ab097b`).

Форк [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`v0.3.2`, commit `38d9f6d`), распространяется под лицензией **GPL-3.0-or-later**.

- Репозиторий: https://github.com/andrej-gorochko/slovotok
- Релизы (`slovotok.exe` + `SHA256SUMS.txt` + лицензии): https://github.com/andrej-gorochko/slovotok/releases/latest

## Возможности

1. **Глобальный голосовой ввод в любое окно** — режимы `Удержание` (Push-to-Talk), `Переключение` (Toggle / Hands-Free) и `Гибрид`.
2. **Два способа вывода + `tinypar`** — безопасная вставка через буфер обмена с восстановлением содержимого либо **живая печать на лету (`LiveTyper`)** прямо в активное окно (с защитой от смены фокуса и зажатых модификаторов), плюс автоматическая пунктуация и разбивка на абзацы (`tinypar`).
3. **Автоопределение языка (`tinylid`)** — встроенная нейросеть определения языка речи (~3,9 МБ) с Silero VAD и калиброванными порогами уверенности. Показывает текущий бейдж языка в плавающем оверлее (`RU`, `EN`, `UK`, …).
4. **75 языков (38 пакетов Hugging Face)** — базовый пакет `en-ru-uk`, `Silero VAD`, `tinylid` и `tinypar` вшиваются в портативный `slovotok.exe` при сборке. Остальные 37 пакетов скачиваются по запросу в `%APPDATA%\Slovotok\models\` через вкладку «Языки (75)» (WinHTTP с прогрессбаром, отменой, проверкой gzip и потоковой загрузкой `Models::load_file`).
5. **Пользовательский словарь и постобработка** — нейросетевой **Context Biasing** (`set_context_phrases`, до 32 активных терминов с настройкой силы) + детерминированные автозамены (`откуда => куда`) с проверкой границ Unicode-слов.
6. **Расшифровка аудиофайлов и история** — потоковая обработка WAV/MP3/M4A/OGG/Opus/FLAC/AAC/MKV через `tinyasr::Transcription` (~2–3 МиБ аудио-RAM), сохранение в `.txt` и субтитры `.srt`, а также история до **50 диктовок** на отдельной вкладке настроек.

> Автопроверка и самозамена бинарника из upstream-репозитория `sefga/dictor-tinyasr` отключены (`auto_check_updates: false`), чтобы форк не перезаписался оригинальным `dictor.exe`.

## Приватность и обработка данных

- Распознавание речи, VAD, определение языка и форматирование абзацев работают **полностью локально на CPU**.
- Звук с микрофона, история диктовок и словарь **никогда не отправляются на внешние серверы**; телеметрия отсутствует.
- Сетевые запросы выполняются **только по явному действию пользователя** при скачивании дополнительных языковых пакетов с `huggingface.co` (`TelegramMessenger/TinyASR`) или резервного зеркала `raw.githubusercontent.com` (`dkaraush/tinyasr`).
- Локальные данные хранятся в `%APPDATA%\Slovotok\` (`config.json`, `dictionary.json`, `history.json`, `models\`, `recordings\`, `app.log`).

## Сборка из исходников (Windows)

Требуются Rust (MSVC toolchain) и Visual Studio Build Tools.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1
cargo test --all-targets --locked
cargo build --release --locked
```

Готовый портативный файл (static CRT): `target\release\slovotok.exe`.

*(Сжатые веса моделей `.gz` не хранятся в git — они загружаются скриптом `scripts/fetch-models.ps1` и проверяются на валидный заголовок gzip перед сборкой.)*

## Лицензия, атрибуция и товарные знаки

Проект распространяется под лицензией [GPL-3.0-or-later](LICENSE). Подробная информация об использованных компонентах, моделях и текстах лицензий приведена в [NOTICE](NOTICE) и [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

- Движок и модели: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) / [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (`GPL-3.0-or-later`). Модели обучены преимущественно на датасете [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (`CC BY 3.0`).
- Базовый десктоп-каркас: [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`GPL-3.0-or-later`).
- VAD: [Silero VAD](https://github.com/snakers4/silero-vad) (`MIT`).
- Аудиодекодеры: `Symphonia` и `symphonia-opus` (`MPL-2.0`, объединены по разделу 3.3 MPL-2.0).

**Отказ от аффилированности:** «Словоток» (`slovotok`) — независимый open-source проект и **не связан** с Telegram Messenger Inc. или OpenAI, не спонсируется и не одобряется ими. Все товарные знаки принадлежат их законным владельцам.
