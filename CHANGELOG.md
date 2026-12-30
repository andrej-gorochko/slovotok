# История изменений (Changelog)

## [1.2.0] - 2026-12-30

### Добавлено
- **Кликабельные кнопки управления на плавающем оверлее (`src/ui/windows/overlay.rs`, `src/ui/linux/overlay.rs`):** во время диктовки справа на оверлее отображаются кнопки **Завершить и вставить (`■`)** и **Отменить (`✕`)**. На Windows клики обрабатываются без перехвата фокуса (`WM_MOUSEACTIVATE -> MA_NOACTIVATE`, без `WS_EX_TRANSPARENT`), на Linux GTK4 — с `focus_on_click = false`.
- **Кнопки мыши в качестве хоткея (`Mouse3` / `Mouse4` / `Mouse5`):**
  - В `src/hotkey/binding.rs` добавлены `VK_MBUTTON`, `VK_XBUTTON1`, `VK_XBUTTON2` (при этом `VK_LBUTTON` и `VK_RBUTTON` запрещены для безопасности). Работают отдельно и с модификаторами во всех режимах (`Hybrid`, `Push-to-Talk`, `Toggle`) с подавлением штатных действий браузера (Назад/Вперёд/автоскролл).
  - Windows (`src/hotkey/win32_hook.rs`): глобальный перехват `WH_MOUSE_LL`.
  - Linux X11 (`src/hotkey/linux_hook.rs`, `x11rb` feature `xinput`): опрос кнопок через `XIQueryPointer` с fallback на `query_pointer`.
- **Локализация и тесты:** добавлены подсказки кнопок оверлея на всех 7 языках и обновлена строка захвата хоткея; добавлены модульные тесты для кнопок мыши (binding, state machine, X11 XI2 bitmask) и реальный Win32-тест кликов по оверлею без потери фокуса.

## [1.1.1] - 2026-12-28

### Улучшено
- **Полная локализация диалогов файлов (`src/ui/windows/import.rs`, `src/ui/linux/import.rs`):** фильтры выбора аудио/TXT/SRT, имена файлов по умолчанию и сообщения об ошибках сохранения/перетаскивания переведены на все 7 языков интерфейса (`ru`, `en`, `uk`, `de`, `fr`, `es`, `zh`).
- **Наглядный переключатель языка интерфейса (`src/ui/windows/settings.rs`):** над кнопкой в шапке окна настроек добавлена подпись «Язык интерфейса» (локализованная), а в режиме `Auto` кнопка отображает определённый язык ОС (например, `Авто (RU)` / `Auto (EN)`).
- **Локализация системного окна ошибки при запуске (`src/main.rs`):** заголовок использует `tr(UiLanguage::Auto).error_title`.

## [1.1.0] - 2026-12-28

### Добавлено
- **7 языков интерфейса (`src/i18n.rs`):** автоопределение языка ОС (`Auto`: `GetUserDefaultUILanguage` на Windows, `LC_ALL` / `LC_MESSAGES` / `LANG` на Unix) и мгновенное переключение без перезапуска между русским, английским, украинским, немецким, французским, испанским и упрощённым китайским в окнах настроек, импорта, оверлее и меню трея.
- **Документация на 7 языках:** английский корневой [README.md](README.md) и переводы в `docs/` (`README.ru.md`, `README.uk.md`, `README.de.md`, `README.fr.md`, `README.es.md`, `README.zh.md`) с общей панелью переключения языка.
- **Нативный порт для Linux x86_64:**
  - Графический интерфейс на **GTK 4** (`gtk4-rs`: оверлей диктовки, окно настроек с 4 вкладками и перетаскиванием файлов, окно импорта `.txt`/`.srt`) и системный трей через **`ksni`** (`StatusNotifierItem`).
  - Глобальный перехват горячих клавиш через **`x11rb`** (X11 / XWayland) с автоматическим переходом в режим IPC на чистом Wayland.
  - Поддержка буфера обмена и живой печати для Wayland (`wl-clipboard`, `wtype` / `ydotool`) и X11 (`xclip` / `xsel`, `xdotool`).
  - Одноэкземплярный IPC через Unix-сокет и флаги CLI: `--toggle`, `--cancel`, `--settings`, `--help` (`-h`), `--version` (`-V`).
  - Автозапуск через XDG (`~/.config/autostart/slovotok.desktop`), звуковые сигналы (`pw-play` / `paplay` / `aplay`), загрузка моделей и обновлений через `curl` и `sha256sum`, скрипт `scripts/fetch-models.sh`.
  - Сборка, тестирование и публикация `slovotok-linux-x86_64.tar.gz` (включая `slovotok.desktop`, `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md`) в GitHub Actions CI и Release.

### Изменено
- **Улучшена поддержка CJK/Unicode в рендерере Windows (`DirectWrite`):** используется нейтральная локаль `""` вместо `"ru-RU"` для корректного fallback-шрифта (включая китайский).
- **Обновлена версия пакета и атрибуция:** `1.1.0` в `Cargo.toml`, дополнены `NOTICE` и `CHANGELOG.md`.

## [1.0.1] - 2026-12-28

### Исправлено
- **Критическое падение при нажатии на вкладки «Словарь» / «Языки» и при повторном открытии настроек (`src/ui/windows/settings.rs`, `src/ui/windows/import.rs`):** устранена реентрантность `RefCell` (`BorrowMutError`, приводившая к `panic = "abort"`): все синхронные Win32-вызовы (`ShowWindow`, `SetWindowPos`, `SetWindowTextW`, `TrackPopupMenu`, `SendMessageW`) вынесены строго за пределы `borrow()` / `borrow_mut()`; обработчики `wnd_proc` защищены через `try_borrow` / `try_borrow_mut`.
- **Потеря изменений тумблера Context Biasing и силы буста:** переключение «Усиление терминов» и уровня усиления в словаре теперь сразу сохраняет актуальный текст полей и отправляет `SettingsAction::DictionaryUpdated`.
- **Ошибка живой печати (`LiveTyper`) на фразах длиннее 360 символов (`src/asr/worker.rs`):** `SessionState::current_text` теперь возвращает полный текст фразы (оверлей сам обрезает отображаемый хвост), чтобы `LiveTyper` не отправлял массовые `VK_BACK`.
- **Синхронизация языка и пакета (`src/app/coordinator.rs`):** переключение языка/режима из трея синхронизирует UI настроек и активный пакет; при выборе пакета без текущего фиксированного языка режим автоматически переводится в `Auto (tinylid)`.
- **Автоопределение языка при тишине в начале записи (`src/asr/lid.rs`):** `AutoLidTracker` отсчитывает чекпоинты по энергии речи (`voiced_samples`), не тратя ранние проверки на тишину.
- **Обновление шрифта дочерних полей при смене DPI (`src/ui/windows/settings.rs`):** при `WM_DPICHANGED` корректно пересоздаётся шрифт полей фильтра/словаря.
- **CI (Rust 1.101 Clippy):** исправлены `useless_conversion` (`settings.rs`) и `chunks_exact_to_as_chunks` (`paste/imp/tests.rs`).
- **Регрессионные Win32 UI-тесты:** добавлен автоматический тест переключения всех 4 вкладок, `WM_CTLCOLOREDIT`, `WM_PAINT`, `WM_SIZE`, `WM_SETTINGCHANGE`, `WM_MOUSEWHEEL` и сохранения словаря.

## [1.0.0] - 2026-12-28

Форк **Dictor (`sefga/dictor-tinyasr` v0.3.2, commit `38d9f6d`)** с ребрендингом в **«Словоток» (`slovotok`)** (автор модификаций: `andrej-gorochko`, лицензия `GPL-3.0-or-later`).

### Добавлено и изменено
- **Ядро `tinyasr` v10** (`dkaraush/tinyasr`, commit `39021c5372df3d311c9968583c60331e03ab097b`): добавлена поддержка Zapformer, `context.rs`, `tinypar` (автоматическая разбивка на абзацы) и `tinylid` (определение языка речи).
- **Автоопределение языка (`tinylid` + Silero VAD):** прогрессивное определение языка речи с калиброванными порогами уверенности, переключение языкового пакета на лету и бейдж активного языка (`RU`, `EN`, `UK`, …) в оверлее.
- **Каталог и менеджер 75 языков (38 пакетов Hugging Face):** загрузка по запросу через WinHTTP с прогрессом, отменой, проверкой gzip и валидацией `Models::load_file`; базовые модели (`en-ru-uk`, `Silero VAD`, `tinylid`, `tinypar`) вшиваются при сборке.
- **Режим живой печати (`LiveTyper`):** инкрементальный ввод текста прямо в активное окно (`SendInput` `KEYEVENTF_UNICODE` + `VK_BACK` diff) с защитой от смены фокуса и зажатых модификаторов Push-to-Talk.
- **Пользовательский словарь и постобработка:** нейросетевой Context Biasing (`set_context_phrases`, до 32 терминов с настройкой силы) + детерминированные автозамены (`откуда => куда`) с проверкой границ Unicode-слов.
- **Потоковая расшифровка аудиофайлов (`tinyasr::Transcription`) и экспорт `.txt` / `.srt`:** постоянный низкий расход памяти, автоопределение языка по первым 30 с, сохранение субтитров SubRip.
- **Расширенная история и обновлённый Windows UI:** 4 вкладки настроек (**Диктовка**, **Языки (75)**, **Словарь**, **История** до 50 записей), быстрый выбор способа ввода и языка в трее.
- **Гигиена и безопасность:** отключена автопроверка/самозамена бинарника из upstream (`auto_check_updates: false`), удалён `dist/dictor.exe` из git, настроены сборки Windows CI/Release в GitHub Actions.

## [0.3.2] - 2026-12-21

### Исправлено
- **Надёжная автовставка на Windows ([spec.md](specs/010-fix-windows-paste/spec.md), `src/clipboard/paste.rs`, `src/app/coordinator.rs`):**
  - Исключён вывод сырых системных ошибок Win32 (включая `Операция успешно завершена. (0x00000000)`) в оверлей: техническая диагностика (`operation`, `format`, `code`) пишется в `app.log`, пользователю показываются понятные сообщения.
  - Введена строгая проверка переносимых форматов буфера обмена (без копирования небезопасных OLE/GDI-хендлов).
  - Добавлен резервный Unicode-ввод (`KEYEVENTF_UNICODE`), если буфер обмена не удаётся безопасно сохранить или подготовить.
  - Снимок `GetClipboardSequenceNumber()` и проверка владельца буфера выполняются после `CloseClipboard()`; исходы отправки и восстановления разделены, чтобы сбой восстановления не скрывал результат вставки.
  - Добавлена безопасная обработка частично принятого `SendInput` без повторной отправки текста.
  - Добавлены 7 регрессионных тестов (`src/clipboard/paste/imp/tests.rs`) и обновлён `dist/dictor.exe` под версию `0.3.2`.

## [0.3.1] - 2026-12-11

### Добавлено и улучшено
- **Полный визуальный паритет интерфейса macOS с Windows (`src/ui/macos/`, [spec.md](specs/008-macos-ui-parity/spec.md)):**
  - Заменены стандартные кнопки и селекторы AppKit на кастомные векторные компоненты (`DictorButtonView`, `DictorSelectorView` + нативное меню `NSMenu`, `DictorBadgeView`, `DictorTextBoxBgView`, `DictorDropZoneView`) с единой мятно-изумрудной палитрой и пиктограммами из `src/ui/theme.rs`.
  - Добавлено живое переключение светлой и тёмной темы через `viewDidChangeEffectiveAppearance` и принудительный вывод окон Настроек и Импорта на передний план (`orderFrontRegardless` + `activate`).
- **Постоянная подпись `Dictor.app` в CI/релизах (`.github/workflows/ci.yml`, `release.yml`, `scripts/ci-macos-signing.sh`, `scripts/build-macos-app.sh`):**
  - Добавлен опциональный импорт сертификата `.p12` из секретов GitHub (`MACOS_CERT_P12`, `MACOS_CERT_PASSWORD`, `MACOS_SIGN_IDENTITY`) во временную связку ключей с безопасным откатом на `ad-hoc` при отсутствии секретов.
  - Автоматическая синхронизация `CFBundleShortVersionString` в `Info.plist` из `Cargo.toml` при сборке бандла и инструкция по настройке постоянной подписи в [README.md](README.md).

### Исправлено
- **Надёжное отображение капсулы диктовки поверх окон на Windows (`src/ui/windows/overlay.rs`, `src/app/coordinator.rs`):** при показе и периодически во время видимости восстанавливается z-order (`SetWindowPos` с `HWND_TOPMOST` и `SWP_NOACTIVATE`), чтобы браузеры (включая Chrome) не перекрывали капсулу без перехвата фокуса клавиатуры.
- Пересобран портативный Windows-бинарник `dist/dictor.exe` под версию `0.3.1`.

## [0.3.0] - 2026-12-08

### Добавлено
- **Обновление в один клик (Windows и macOS)** без установщика и без новых внешних Cargo-крейтов (`src/update/`, [spec.md](specs/006-one-click-updater/spec.md)):
  - Тихая read-only проверка последнего стабильного релиза `vX.Y.Z` через редирект GitHub Releases (при старте и раз в 24 часа, с тумблером отключения в Настройках и нулём фоновых запросов при отключении).
  - Индикатор и пункт быстрого обновления в трее Windows (`TrayController` + однократный `NIF_INFO`) и меню-баре macOS (`NSStatusItem`), а также блок версии, прогресса загрузки, кнопки «Обновить» и ссылки «Что нового» в Настройках.
  - Нативный транспорт (`WinHTTP` + `BCrypt` на Windows, `curl` + `shasum` + `ditto` на macOS) со строгой проверкой `SHA256SUMS.txt`.
  - Отложенный перезапуск до окончания активной диктовки или импорта аудио, замена на месте через self-trampoline (`--apply-update` / `--cleanup-update`) с сохранением пользовательского имени файла и `.bak`-откатом при сбое, fallback в UAC / «Загрузки» (Windows) и предложение установки в `/Applications` + сброс устаревшего Accessibility TCC на macOS.
- Динамические ссылки и бейдж последнего релиза в [README.md](README.md) (кнопки и версия всегда указывают на `releases/latest`).
- Пересобран портативный Windows-бинарник `dist/dictor.exe` под версию `0.3.0`.

## [0.2.0] - 2026-12-06

### Добавлено
- Нативный порт **Dictor** для **macOS (Apple Silicon / `aarch64-apple-darwin`)** на чистом Rust + AppKit (`objc2`), `CGEventTap`, `CoreAudio` (`cpal`) и `NSPasteboard` (PR #1 от `dumatel42`).
- Параллельное выполнение живой диктовки и офлайн-распознавания аудиофайлов на двух отдельных ASR-потоках (`tinyasr-dictation` и фоновый `tinyasr-import` поверх общей модели `Arc<Models>`) для **Windows** и **macOS**.
- Автоматическая сборка и публикация релизов для **Windows x64** (`dictor.exe`) и **macOS Apple Silicon** (`Dictor-macos-arm64.dmg`, `Dictor-macos-arm64.zip`) через GitHub Actions (`.github/workflows/ci.yml`, `.github/workflows/release.yml`) и опция `--package` в `scripts/build-macos-app.sh`.

### Исправлено
- Восстановлен строгий белый список переносимых форматов при снимке буфера обмена Windows (`src/clipboard/paste.rs`).
- Добавлена немедленная отправка ошибки `AsrUiEvent::FileFinished(Err(...))` и сброс `import_busy` при сбое отправки команды в поток импорта (`src/asr/worker.rs`).
- Расширен тест параллельности в `tests/asr_smoke.rs` для проверки обоих порядков запуска (диктовка во время импорта и импорт во время открытой диктовки).
- Пересобран и обновлён портативный Windows-бинарник `dist/dictor.exe` под версию `0.2.0`.

## [0.1.0] - 2026-12-03

### Добавлено
- Первый публичный релиз **Dictor** для Windows 10/11 x64 (`dictor.exe`, `tinyasr` Zipformer2 `en-ru-uk`, Silero VAD, WASAPI, оверлей Direct2D, восстановление черновиков и офлайн-импорт аудиофайлов).
