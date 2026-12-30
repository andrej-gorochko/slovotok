use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiLanguage {
    #[default]
    Auto,
    Ru,
    En,
    Uk,
    De,
    Fr,
    Es,
    Zh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedUiLanguage {
    Ru,
    En,
    Uk,
    De,
    Fr,
    Es,
    Zh,
}

impl UiLanguage {
    pub fn all() -> [UiLanguage; 8] {
        [
            Self::Auto,
            Self::Ru,
            Self::En,
            Self::Uk,
            Self::De,
            Self::Fr,
            Self::Es,
            Self::Zh,
        ]
    }

    pub fn resolve(self) -> ResolvedUiLanguage {
        match self {
            Self::Auto => detect_os_language(),
            Self::Ru => ResolvedUiLanguage::Ru,
            Self::En => ResolvedUiLanguage::En,
            Self::Uk => ResolvedUiLanguage::Uk,
            Self::De => ResolvedUiLanguage::De,
            Self::Fr => ResolvedUiLanguage::Fr,
            Self::Es => ResolvedUiLanguage::Es,
            Self::Zh => ResolvedUiLanguage::Zh,
        }
    }

    pub fn parse_locale_tag(tag: &str) -> Option<ResolvedUiLanguage> {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            return None;
        }
        let cleaned = trimmed
            .split(['.', '@'])
            .next()
            .unwrap_or(trimmed)
            .trim();
        if cleaned.is_empty()
            || cleaned.eq_ignore_ascii_case("c")
            || cleaned.eq_ignore_ascii_case("posix")
        {
            return None;
        }
        let primary = cleaned
            .split(['-', '_'])
            .next()
            .unwrap_or(cleaned)
            .to_ascii_lowercase();
        match primary.as_str() {
            "ru" => Some(ResolvedUiLanguage::Ru),
            "en" => Some(ResolvedUiLanguage::En),
            "uk" | "ua" => Some(ResolvedUiLanguage::Uk),
            "de" => Some(ResolvedUiLanguage::De),
            "fr" => Some(ResolvedUiLanguage::Fr),
            "es" => Some(ResolvedUiLanguage::Es),
            "zh" => Some(ResolvedUiLanguage::Zh),
            _ => None,
        }
    }

    pub fn menu_label(self) -> String {
        match self {
            Self::Auto => {
                let resolved = detect_os_language();
                let s = strings(resolved);
                format!("{} ({})", s.lang_auto_word, resolved.native_name())
            }
            Self::Ru => ResolvedUiLanguage::Ru.native_name().to_string(),
            Self::En => ResolvedUiLanguage::En.native_name().to_string(),
            Self::Uk => ResolvedUiLanguage::Uk.native_name().to_string(),
            Self::De => ResolvedUiLanguage::De.native_name().to_string(),
            Self::Fr => ResolvedUiLanguage::Fr.native_name().to_string(),
            Self::Es => ResolvedUiLanguage::Es.native_name().to_string(),
            Self::Zh => ResolvedUiLanguage::Zh.native_name().to_string(),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Ru => "Русский",
            Self::En => "English",
            Self::Uk => "Українська",
            Self::De => "Deutsch",
            Self::Fr => "Français",
            Self::Es => "Español",
            Self::Zh => "中文",
        }
    }

    pub fn pill_label(self) -> String {
        match self {
            Self::Auto => {
                let resolved = detect_os_language();
                let s = strings(resolved);
                format!("{} ({})", s.lang_auto_word, resolved.short_code())
            }
            other => other.short_label().to_string(),
        }
    }
}

impl ResolvedUiLanguage {
    pub fn short_code(self) -> &'static str {
        match self {
            Self::Ru => "RU",
            Self::En => "EN",
            Self::Uk => "UK",
            Self::De => "DE",
            Self::Fr => "FR",
            Self::Es => "ES",
            Self::Zh => "ZH",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Self::Ru => "Русский",
            Self::En => "English",
            Self::Uk => "Українська",
            Self::De => "Deutsch",
            Self::Fr => "Français",
            Self::Es => "Español",
            Self::Zh => "中文 (简体)",
        }
    }
}

#[cfg(target_os = "windows")]
fn detect_os_language() -> ResolvedUiLanguage {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    let primary = lang_id & 0x03FF;
    match primary {
        0x19 => ResolvedUiLanguage::Ru,
        0x09 => ResolvedUiLanguage::En,
        0x22 => ResolvedUiLanguage::Uk,
        0x07 => ResolvedUiLanguage::De,
        0x0C => ResolvedUiLanguage::Fr,
        0x0A => ResolvedUiLanguage::Es,
        0x04 => ResolvedUiLanguage::Zh,
        _ => ResolvedUiLanguage::En,
    }
}

#[cfg(not(target_os = "windows"))]
fn detect_os_language() -> ResolvedUiLanguage {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var)
            && let Some(lang) = UiLanguage::parse_locale_tag(&val)
        {
            return lang;
        }
    }
    ResolvedUiLanguage::En
}

pub struct UiStrings {
    // App & Windows
    pub app_name: &'static str,
    pub settings_title: &'static str,
    pub settings_subtitle: &'static str,
    pub import_title: &'static str,
    pub error_title: &'static str,

    // Tabs
    pub tab_dictation: &'static str,
    pub tab_languages: &'static str,
    pub tab_dictionary: &'static str,
    pub tab_history: &'static str,

    // Dictation tab
    pub sec_dictation: &'static str,
    pub lbl_hotkey: &'static str,
    pub btn_change: &'static str,
    pub btn_press_keys: &'static str,
    pub lbl_mode: &'static str,
    pub mode_hybrid: &'static str,
    pub mode_ptt: &'static str,
    pub mode_toggle: &'static str,
    pub mode_hybrid_full: &'static str,
    pub mode_ptt_full: &'static str,
    pub mode_toggle_full: &'static str,
    pub lbl_insert: &'static str,
    pub insert_paste: &'static str,
    pub insert_live: &'static str,
    pub insert_paste_full: &'static str,
    pub insert_live_full: &'static str,
    pub lbl_rec_lang: &'static str,
    pub lbl_ui_lang: &'static str,
    pub lang_auto: &'static str,
    pub lang_auto_word: &'static str,
    pub sec_mic: &'static str,
    pub mic_default: &'static str,
    pub lbl_level: &'static str,
    pub btn_mic_test: &'static str,
    pub btn_mic_stop: &'static str,
    pub sec_system: &'static str,
    pub sw_live_text: &'static str,
    pub sw_paragraphing: &'static str,
    pub sw_sound_cues: &'static str,
    pub sw_autostart: &'static str,
    pub wayland_hotkey_hint: &'static str,
    pub hotkey_unset: &'static str,

    // Languages tab
    pub sw_auto_all_packs: &'static str,
    pub search_langs_placeholder: &'static str,
    pub badge_embedded: &'static str,
    pub badge_active: &'static str,
    pub badge_installed: &'static str,
    pub badge_downloading: &'static str,
    pub unit_mb: &'static str,
    pub btn_select: &'static str,
    pub btn_download: &'static str,
    pub btn_cancel: &'static str,
    pub btn_delete: &'static str,

    // Dictionary tab
    pub sw_context_biasing: &'static str,
    pub lbl_boost: &'static str,
    pub boost_low: &'static str,
    pub boost_med: &'static str,
    pub boost_high: &'static str,
    pub sec_hotwords: &'static str,
    pub sec_replacements: &'static str,
    pub btn_open_json: &'static str,
    pub btn_save_dict: &'static str,
    pub dict_saved: &'static str,

    // History tab
    pub history_empty: &'static str,
    pub btn_copy: &'static str,
    pub btn_delete_item: &'static str,
    pub btn_clear_history: &'static str,

    // Footer
    pub btn_import_audio: &'static str,
    pub btn_exit: &'static str,
    pub btn_hide_to_tray: &'static str,

    // Tray
    pub tray_ready: &'static str,
    pub tray_listening: &'static str,
    pub tray_paused: &'static str,
    pub tray_toggle_dictation: &'static str,
    pub tray_settings: &'static str,
    pub tray_input_mode: &'static str,
    pub tray_rec_lang: &'static str,
    pub tray_ui_lang: &'static str,
    pub tray_languages: &'static str,
    pub tray_dictionary: &'static str,
    pub tray_import_audio: &'static str,
    pub tray_history: &'static str,
    pub tray_history_empty: &'static str,
    pub tray_all_history: &'static str,
    pub tray_open_recordings: &'static str,
    pub tray_recover_recording: &'static str,
    pub tray_pause: &'static str,
    pub tray_exit: &'static str,

    // Overlay
    pub ov_opening_mic: &'static str,
    pub ov_recognizing: &'static str,
    pub ov_dictating: &'static str,
    pub ov_listening_hint: &'static str,
    pub ov_btn_stop_tooltip: &'static str,
    pub ov_btn_cancel_tooltip: &'static str,

    // Import window
    pub imp_drop_hint: &'static str,
    pub imp_choose_file: &'static str,
    pub imp_lang: &'static str,
    pub imp_cancel: &'static str,
    pub imp_waiting: &'static str,
    pub imp_cancelling: &'static str,
    pub imp_no_speech: &'static str,
    pub imp_cancelled: &'static str,
    pub imp_result_header: &'static str,
    pub imp_copy: &'static str,
    pub imp_save_srt: &'static str,
    pub imp_save_txt: &'static str,
    pub imp_copied: &'static str,
    pub imp_saved_txt: &'static str,
    pub imp_saved_srt: &'static str,
    pub imp_busy: &'static str,
    pub imp_filter_audio: &'static str,
    pub imp_filter_all: &'static str,
    pub imp_filter_txt: &'static str,
    pub imp_filter_srt: &'static str,
    pub imp_default_txt_name: &'static str,
    pub imp_default_srt_name: &'static str,
    pub imp_drop_single_error: &'static str,

    // Notices / Errors
    pub notice_draft_recovered: &'static str,
    pub notice_hands_free_limit: &'static str,
    pub notice_recording_recovered: &'static str,
    pub notice_no_unfinished: &'static str,
    pub notice_recording_empty: &'static str,
    pub notice_copied: &'static str,
    pub notice_paste_restore_failed: &'static str,
    pub err_open_recordings: &'static str,
    pub err_open_dict: &'static str,
    pub err_autostart: &'static str,
    pub err_paste_spawn: &'static str,
    pub err_save_txt_wav: &'static str,
    pub err_audio_saved_suffix: &'static str,
    pub err_audio_in_recordings_suffix: &'static str,
    pub err_open_saved_recording: &'static str,
}

static RU: UiStrings = UiStrings {
    app_name: "Словоток",
    settings_title: "Словоток — Настройки",
    settings_subtitle: "Локальный голосовой ввод · TinyASR v10 · 75 языков · tinylid + tinypar",
    import_title: "Словоток — Распознавание файла",
    error_title: "Словоток — Ошибка",

    tab_dictation: "Диктовка",
    tab_languages: "Языки (75)",
    tab_dictionary: "Словарь",
    tab_history: "История",

    sec_dictation: "ДИКТОВКА",
    lbl_hotkey: "Хоткей",
    btn_change: "Изменить",
    btn_press_keys: "Нажмите клавишу или кнопку мыши…",
    lbl_mode: "Активация",
    mode_hybrid: "Гибрид",
    mode_ptt: "Удержание",
    mode_toggle: "Переключение",
    mode_hybrid_full: "Гибрид (как в Wispr Flow)",
    mode_ptt_full: "Удержание (Push-to-Talk)",
    mode_toggle_full: "Переключение (Toggle)",
    lbl_insert: "Способ ввода",
    insert_paste: "Вставка по завершении",
    insert_live: "Печать на лету (Toggle)",
    insert_paste_full: "Вставка по завершении",
    insert_live_full: "Печать на лету",
    lbl_rec_lang: "Язык",
    lbl_ui_lang: "Язык интерфейса",
    lang_auto: "Автоопределение (tinylid)",
    lang_auto_word: "Авто",
    sec_mic: "МИКРОФОН",
    mic_default: "Системный микрофон по умолчанию",
    lbl_level: "Уровень",
    btn_mic_test: "Проверить",
    btn_mic_stop: "Стоп",
    sec_system: "ПАРАМЕТРЫ",
    sw_live_text: "Показывать живой текст в оверлее",
    sw_paragraphing: "Абзацы и перенос строк (tinypar)",
    sw_sound_cues: "Звуковые сигналы начала / окончания",
    sw_autostart: "Запускать вместе с системой",
    wayland_hotkey_hint: "На Wayland настройте глобальный хоткей в системе",
    hotkey_unset: "Не задано",

    sw_auto_all_packs: "Авто для всех скачанных",
    search_langs_placeholder: "Поиск языка или кода (fr, ja, ar)…",
    badge_embedded: "Встроен",
    badge_active: "Активен",
    badge_installed: "Установлен",
    badge_downloading: "Загрузка…",
    unit_mb: "МБ",
    btn_select: "Выбрать",
    btn_download: "Скачать",
    btn_cancel: "Отмена",
    btn_delete: "Удалить",

    sw_context_biasing: "Усиление терминов в нейросети (Context Biasing)",
    lbl_boost: "Сила усиления",
    boost_low: "Низкая (0.9)",
    boost_med: "Обычная (1.3)",
    boost_high: "Сильная (1.8)",
    sec_hotwords: "ПОДСКАЗКИ ТЕРМИНОВ (по одному слову или фразе на строку, до 32 активных)",
    sec_replacements: "АВТОЗАМЕНЫ (формат: откуда => куда, префикс [=] — с учётом регистра)",
    btn_open_json: "Открыть JSON…",
    btn_save_dict: "Сохранить словарь",
    dict_saved: "Словарь сохранён.",

    history_empty: "История диктовок пока пуста. Нажмите хоткей и скажите фразу.",
    btn_copy: "Копировать",
    btn_delete_item: "Удалить",
    btn_clear_history: "Очистить историю",

    btn_import_audio: "Распознать файл…",
    btn_exit: "Выйти",
    btn_hide_to_tray: "Свернуть в трей",

    tray_ready: "Словоток — Готов к диктовке",
    tray_listening: "Словоток — Идёт запись...",
    tray_paused: "Словоток — Перехват на паузе",
    tray_toggle_dictation: "Начать / остановить диктовку",
    tray_settings: "Настройки…",
    tray_input_mode: "Способ ввода",
    tray_rec_lang: "Язык распознавания",
    tray_ui_lang: "Язык интерфейса",
    tray_languages: "Языки (75)…",
    tray_dictionary: "Словарь и замены…",
    tray_import_audio: "Распознать аудиофайл…",
    tray_history: "История диктовок",
    tray_history_empty: "(Пока пусто)",
    tray_all_history: "Вся история…",
    tray_open_recordings: "Открыть папку записей",
    tray_recover_recording: "Распознать незавершённую запись",
    tray_pause: "Пауза перехвата",
    tray_exit: "Выход",

    ov_opening_mic: "Открываю микрофон...",
    ov_recognizing: "Распознавание...",
    ov_dictating: "Идёт диктовка...",
    ov_listening_hint: "Слушаю... (Esc — отмена)",
    ov_btn_stop_tooltip: "Завершить и вставить",
    ov_btn_cancel_tooltip: "Отменить (Esc)",

    imp_drop_hint: "Перетащите аудиофайл сюда или выберите на диске",
    imp_choose_file: "Выбрать файл…",
    imp_lang: "Язык",
    imp_cancel: "Отменить",
    imp_waiting: "Ожидает аудиофайл",
    imp_cancelling: "Отмена распознавания…",
    imp_no_speech: "Речь в файле не найдена.",
    imp_cancelled: "Распознавание отменено.",
    imp_result_header: "РАСПОЗНАННЫЙ ТЕКСТ",
    imp_copy: "Копировать",
    imp_save_srt: "Сохранить SRT",
    imp_save_txt: "Сохранить TXT",
    imp_copied: "Текст скопирован.",
    imp_saved_txt: "Текст сохранён в TXT.",
    imp_saved_srt: "Субтитры сохранены в SRT.",
    imp_busy: "Файл уже обрабатывается. Дождитесь результата или отмените распознавание.",
    imp_filter_audio: "Аудиофайлы",
    imp_filter_all: "Все файлы",
    imp_filter_txt: "Текст (*.txt)",
    imp_filter_srt: "Субтитры (*.srt)",
    imp_default_txt_name: "Расшифровка.txt",
    imp_default_srt_name: "Субтитры.srt",
    imp_drop_single_error: "Перетащите один аудиофайл.",

    notice_draft_recovered: "Черновик восстановлен в истории.",
    notice_hands_free_limit: "15 минут записи сохранены.",
    notice_recording_recovered: "Запись распознана. Текст доступен в истории и папке записей.",
    notice_no_unfinished: "Нет незавершённых записей",
    notice_recording_empty: "В записи нет распознанной речи",
    notice_copied: "Скопировано в буфер обмена.",
    notice_paste_restore_failed: "Ввод отправлен. Не удалось восстановить буфер обмена.",
    err_open_recordings: "Не удалось открыть папку записей",
    err_open_dict: "Не удалось открыть dictionary.json",
    err_autostart: "Не удалось настроить автозапуск.",
    err_paste_spawn: "Не удалось запустить вставку. Фраза доступна в истории.",
    err_save_txt_wav: "Не удалось записать TXT. WAV можно распознать повторно.",
    err_audio_saved_suffix: " Принятый звук сохранён в папке записей.",
    err_audio_in_recordings_suffix: ". Звук доступен в папке записей.",
    err_open_saved_recording: "Не удалось открыть сохранённую запись",
};

static EN: UiStrings = UiStrings {
    app_name: "Slovotok",
    settings_title: "Slovotok — Settings",
    settings_subtitle: "Local voice dictation · TinyASR v10 · 75 languages · tinylid + tinypar",
    import_title: "Slovotok — File Transcription",
    error_title: "Slovotok — Error",

    tab_dictation: "Dictation",
    tab_languages: "Languages (75)",
    tab_dictionary: "Dictionary",
    tab_history: "History",

    sec_dictation: "DICTATION",
    lbl_hotkey: "Hotkey",
    btn_change: "Change",
    btn_press_keys: "Press key or mouse button…",
    lbl_mode: "Trigger",
    mode_hybrid: "Hybrid",
    mode_ptt: "Hold",
    mode_toggle: "Toggle",
    mode_hybrid_full: "Hybrid (Wispr Flow style)",
    mode_ptt_full: "Hold (Push-to-Talk)",
    mode_toggle_full: "Toggle",
    lbl_insert: "Input mode",
    insert_paste: "Paste on finish",
    insert_live: "Live typing (Toggle)",
    insert_paste_full: "Paste on finish",
    insert_live_full: "Live typing",
    lbl_rec_lang: "Language",
    lbl_ui_lang: "UI language",
    lang_auto: "Auto-detect (tinylid)",
    lang_auto_word: "Auto",
    sec_mic: "MICROPHONE",
    mic_default: "System default microphone",
    lbl_level: "Level",
    btn_mic_test: "Test",
    btn_mic_stop: "Stop",
    sec_system: "PREFERENCES",
    sw_live_text: "Show live text in overlay",
    sw_paragraphing: "Paragraphs & line breaks (tinypar)",
    sw_sound_cues: "Start / stop sound cues",
    sw_autostart: "Launch at system startup",
    wayland_hotkey_hint: "On Wayland, bind the global hotkey in system settings",
    hotkey_unset: "Not set",

    sw_auto_all_packs: "Auto across downloaded",
    search_langs_placeholder: "Search language or code (fr, ja, ar)…",
    badge_embedded: "Built-in",
    badge_active: "Active",
    badge_installed: "Installed",
    badge_downloading: "Downloading…",
    unit_mb: "MB",
    btn_select: "Select",
    btn_download: "Download",
    btn_cancel: "Cancel",
    btn_delete: "Delete",

    sw_context_biasing: "Boost custom terms (Context Biasing)",
    lbl_boost: "Boost strength",
    boost_low: "Low (0.9)",
    boost_med: "Medium (1.3)",
    boost_high: "High (1.8)",
    sec_hotwords: "HOTWORDS (one word or phrase per line, up to 32 active)",
    sec_replacements: "REPLACEMENTS (format: from => to, prefix [=] for case-sensitive)",
    btn_open_json: "Open JSON…",
    btn_save_dict: "Save dictionary",
    dict_saved: "Dictionary saved.",

    history_empty: "Dictation history is empty. Press the hotkey and speak.",
    btn_copy: "Copy",
    btn_delete_item: "Delete",
    btn_clear_history: "Clear history",

    btn_import_audio: "Transcribe file…",
    btn_exit: "Quit",
    btn_hide_to_tray: "Hide to tray",

    tray_ready: "Slovotok — Ready for dictation",
    tray_listening: "Slovotok — Recording...",
    tray_paused: "Slovotok — Hotkey paused",
    tray_toggle_dictation: "Start / stop dictation",
    tray_settings: "Settings…",
    tray_input_mode: "Input mode",
    tray_rec_lang: "Recognition language",
    tray_ui_lang: "UI language",
    tray_languages: "Languages (75)…",
    tray_dictionary: "Dictionary & replacements…",
    tray_import_audio: "Transcribe audio file…",
    tray_history: "Dictation history",
    tray_history_empty: "(Empty)",
    tray_all_history: "Full history…",
    tray_open_recordings: "Open recordings folder",
    tray_recover_recording: "Recover unfinished recording",
    tray_pause: "Pause hotkey",
    tray_exit: "Quit",

    ov_opening_mic: "Opening microphone...",
    ov_recognizing: "Recognizing...",
    ov_dictating: "Dictating...",
    ov_listening_hint: "Listening... (Esc to cancel)",
    ov_btn_stop_tooltip: "Finish & insert",
    ov_btn_cancel_tooltip: "Cancel (Esc)",

    imp_drop_hint: "Drop an audio file here or choose from disk",
    imp_choose_file: "Choose file…",
    imp_lang: "Language",
    imp_cancel: "Cancel",
    imp_waiting: "Waiting for an audio file",
    imp_cancelling: "Cancelling transcription…",
    imp_no_speech: "No speech detected in the file.",
    imp_cancelled: "Transcription cancelled.",
    imp_result_header: "TRANSCRIBED TEXT",
    imp_copy: "Copy",
    imp_save_srt: "Save SRT",
    imp_save_txt: "Save TXT",
    imp_copied: "Text copied.",
    imp_saved_txt: "Text saved to TXT.",
    imp_saved_srt: "Subtitles saved to SRT.",
    imp_busy: "A file is already being processed. Wait for completion or cancel.",
    imp_filter_audio: "Audio files",
    imp_filter_all: "All files",
    imp_filter_txt: "Text (*.txt)",
    imp_filter_srt: "Subtitles (*.srt)",
    imp_default_txt_name: "transcript.txt",
    imp_default_srt_name: "subtitles.srt",
    imp_drop_single_error: "Drop a single audio file.",

    notice_draft_recovered: "Draft recovered into history.",
    notice_hands_free_limit: "15-minute recording limit reached and saved.",
    notice_recording_recovered: "Recording transcribed. Available in history and recordings folder.",
    notice_no_unfinished: "No unfinished recordings",
    notice_recording_empty: "No speech recognized in recording",
    notice_copied: "Copied to clipboard.",
    notice_paste_restore_failed: "Text inserted. Could not restore clipboard.",
    err_open_recordings: "Could not open recordings folder",
    err_open_dict: "Could not open dictionary.json",
    err_autostart: "Could not configure autostart.",
    err_paste_spawn: "Could not start paste worker. Phrase is saved in history.",
    err_save_txt_wav: "Could not write TXT. WAV can be re-transcribed.",
    err_audio_saved_suffix: " Captured audio was saved in the recordings folder.",
    err_audio_in_recordings_suffix: ". Audio is available in the recordings folder.",
    err_open_saved_recording: "Could not open saved recording",
};

static UK: UiStrings = UiStrings {
    app_name: "Словоток",
    settings_title: "Словоток — Налаштування",
    settings_subtitle: "Локальне голосове введення · TinyASR v10 · 75 мов · tinylid + tinypar",
    import_title: "Словоток — Розпізнавання файлу",
    error_title: "Словоток — Помилка",

    tab_dictation: "Диктування",
    tab_languages: "Мови (75)",
    tab_dictionary: "Словник",
    tab_history: "Історія",

    sec_dictation: "ДИКТУВАННЯ",
    lbl_hotkey: "Хоткей",
    btn_change: "Змінити",
    btn_press_keys: "Натисніть клавішу або кнопку миші…",
    lbl_mode: "Активація",
    mode_hybrid: "Гібрид",
    mode_ptt: "Утримання",
    mode_toggle: "Перемикання",
    mode_hybrid_full: "Гібрид (як у Wispr Flow)",
    mode_ptt_full: "Утримання (Push-to-Talk)",
    mode_toggle_full: "Перемикання (Toggle)",
    lbl_insert: "Спосіб введення",
    insert_paste: "Вставка після завершення",
    insert_live: "Друк на льоту (Toggle)",
    insert_paste_full: "Вставка після завершення",
    insert_live_full: "Друк на льоту",
    lbl_rec_lang: "Мова",
    lbl_ui_lang: "Мова інтерфейсу",
    lang_auto: "Автовизначення (tinylid)",
    lang_auto_word: "Авто",
    sec_mic: "МІКРОФОН",
    mic_default: "Системний мікрофон за замовчуванням",
    lbl_level: "Рівень",
    btn_mic_test: "Перевірити",
    btn_mic_stop: "Стоп",
    sec_system: "ПАРАМЕТРИ",
    sw_live_text: "Показувати живий текст в оверлеї",
    sw_paragraphing: "Абзаци та переноси рядків (tinypar)",
    sw_sound_cues: "Звукові сигнали початку / завершення",
    sw_autostart: "Запускати разом із системою",
    wayland_hotkey_hint: "На Wayland налаштуйте глобальний хоткей у системі",
    hotkey_unset: "Не задано",

    sw_auto_all_packs: "Авто для всіх завантажених",
    search_langs_placeholder: "Пошук мови або коду (fr, ja, ar)…",
    badge_embedded: "Вбудований",
    badge_active: "Активний",
    badge_installed: "Встановлено",
    badge_downloading: "Завантаження…",
    unit_mb: "МБ",
    btn_select: "Вибрати",
    btn_download: "Завантажити",
    btn_cancel: "Скасувати",
    btn_delete: "Видалити",

    sw_context_biasing: "Підсилення термінів у нейромережі (Context Biasing)",
    lbl_boost: "Сила підсилення",
    boost_low: "Низька (0.9)",
    boost_med: "Звичайна (1.3)",
    boost_high: "Сильна (1.8)",
    sec_hotwords: "ПІДКАЗКИ ТЕРМІНІВ (по одному слову або фразі на рядок, до 32 активних)",
    sec_replacements: "АВТОЗАМІНИ (формат: звідки => куди, префікс [=] — з урахуванням регістру)",
    btn_open_json: "Відкрити JSON…",
    btn_save_dict: "Зберегти словник",
    dict_saved: "Словник збережено.",

    history_empty: "Історія диктувань поки порожня. Натисніть хоткей і скажіть фразу.",
    btn_copy: "Копіювати",
    btn_delete_item: "Видалити",
    btn_clear_history: "Очистити історію",

    btn_import_audio: "Розпізнати файл…",
    btn_exit: "Вийти",
    btn_hide_to_tray: "Згорнути в трей",

    tray_ready: "Словоток — Готовий до диктування",
    tray_listening: "Словоток — Йде запис...",
    tray_paused: "Словоток — Перехоплення на паузі",
    tray_toggle_dictation: "Почати / зупинити диктування",
    tray_settings: "Налаштування…",
    tray_input_mode: "Спосіб введення",
    tray_rec_lang: "Мова розпізнавання",
    tray_ui_lang: "Мова інтерфейсу",
    tray_languages: "Мови (75)…",
    tray_dictionary: "Словник і заміни…",
    tray_import_audio: "Розпізнати аудіофайл…",
    tray_history: "Історія диктувань",
    tray_history_empty: "(Поки порожньо)",
    tray_all_history: "Уся історія…",
    tray_open_recordings: "Відкрити папку записів",
    tray_recover_recording: "Розпізнати незавершений запис",
    tray_pause: "Пауза перехоплення",
    tray_exit: "Вихід",

    ov_opening_mic: "Відкриваю мікрофон...",
    ov_recognizing: "Розпізнавання...",
    ov_dictating: "Йде диктування...",
    ov_listening_hint: "Слухаю... (Esc — скасувати)",
    ov_btn_stop_tooltip: "Завершити і вставити",
    ov_btn_cancel_tooltip: "Скасувати (Esc)",

    imp_drop_hint: "Перетягніть аудіофайл сюди або виберіть на диску",
    imp_choose_file: "Вибрати файл…",
    imp_lang: "Мова",
    imp_cancel: "Скасувати",
    imp_waiting: "Очікує на аудіофайл",
    imp_cancelling: "Скасування розпізнавання…",
    imp_no_speech: "Мовлення у файлі не знайдено.",
    imp_cancelled: "Розпізнавання скасовано.",
    imp_result_header: "РОЗПІЗНАНИЙ ТЕКСТ",
    imp_copy: "Копіювати",
    imp_save_srt: "Зберегти SRT",
    imp_save_txt: "Зберегти TXT",
    imp_copied: "Текст скопійовано.",
    imp_saved_txt: "Текст збережено у TXT.",
    imp_saved_srt: "Субтитри збережено в SRT.",
    imp_busy: "Файл уже обробляється. Дочекайтеся результату або скасуйте розпізнавання.",
    imp_filter_audio: "Аудіофайли",
    imp_filter_all: "Усі файли",
    imp_filter_txt: "Текст (*.txt)",
    imp_filter_srt: "Субтитри (*.srt)",
    imp_default_txt_name: "Розшифровка.txt",
    imp_default_srt_name: "Субтитри.srt",
    imp_drop_single_error: "Перетягніть один аудіофайл.",

    notice_draft_recovered: "Чернетку відновлено в історії.",
    notice_hands_free_limit: "15 хвилин запису збережено.",
    notice_recording_recovered: "Запис розпізнано. Текст доступний в історії та папці записів.",
    notice_no_unfinished: "Немає незавершених записів",
    notice_recording_empty: "У записі немає розпізнаного мовлення",
    notice_copied: "Скопійовано до буфера обміну.",
    notice_paste_restore_failed: "Введення надіслано. Не вдалося відновити буфер обміну.",
    err_open_recordings: "Не вдалося відкрити папку записів",
    err_open_dict: "Не вдалося відкрити dictionary.json",
    err_autostart: "Не вдалося налаштувати автозапуск.",
    err_paste_spawn: "Не вдалося запустити вставку. Фраза доступна в історії.",
    err_save_txt_wav: "Не вдалося записати TXT. WAV можна розпізнати повторно.",
    err_audio_saved_suffix: " Отриманий звук збережено в папці записів.",
    err_audio_in_recordings_suffix: ". Звук доступний у папці записів.",
    err_open_saved_recording: "Не вдалося відкрити збережений запис",
};

static DE: UiStrings = UiStrings {
    app_name: "Slovotok",
    settings_title: "Slovotok — Einstellungen",
    settings_subtitle: "Lokales Diktieren · TinyASR v10 · 75 Sprachen · tinylid + tinypar",
    import_title: "Slovotok — Dateitranskription",
    error_title: "Slovotok — Fehler",

    tab_dictation: "Diktat",
    tab_languages: "Sprachen (75)",
    tab_dictionary: "Wörterbuch",
    tab_history: "Verlauf",

    sec_dictation: "DIKTAT",
    lbl_hotkey: "Tastenkürzel",
    btn_change: "Ändern",
    btn_press_keys: "Taste oder Maustaste drücken…",
    lbl_mode: "Auslösung",
    mode_hybrid: "Hybrid",
    mode_ptt: "Halten",
    mode_toggle: "Umschalten",
    mode_hybrid_full: "Hybrid (wie Wispr Flow)",
    mode_ptt_full: "Halten (Push-to-Talk)",
    mode_toggle_full: "Umschalten (Toggle)",
    lbl_insert: "Eingabemodus",
    insert_paste: "Am Ende einfügen",
    insert_live: "Live-Tippen (Toggle)",
    insert_paste_full: "Am Ende einfügen",
    insert_live_full: "Live-Tippen",
    lbl_rec_lang: "Sprache",
    lbl_ui_lang: "Oberflächensprache",
    lang_auto: "Automatisch (tinylid)",
    lang_auto_word: "Auto",
    sec_mic: "MIKROFON",
    mic_default: "Standard-Systemmikrofon",
    lbl_level: "Pegel",
    btn_mic_test: "Testen",
    btn_mic_stop: "Stopp",
    sec_system: "EINSTELLUNGEN",
    sw_live_text: "Live-Text im Overlay anzeigen",
    sw_paragraphing: "Absätze & Zeilenumbrüche (tinypar)",
    sw_sound_cues: "Signaltöne bei Start / Stopp",
    sw_autostart: "Beim Systemstart ausführen",
    wayland_hotkey_hint: "Unter Wayland globales Kürzel im System festlegen",
    hotkey_unset: "Nicht belegt",

    sw_auto_all_packs: "Auto für alle geladenen",
    search_langs_placeholder: "Sprache oder Code suchen (fr, ja, ar)…",
    badge_embedded: "Integriert",
    badge_active: "Aktiv",
    badge_installed: "Installiert",
    badge_downloading: "Lädt…",
    unit_mb: "MB",
    btn_select: "Auswählen",
    btn_download: "Laden",
    btn_cancel: "Abbrechen",
    btn_delete: "Löschen",

    sw_context_biasing: "Fachbegriffe verstärken (Context Biasing)",
    lbl_boost: "Verstärkung",
    boost_low: "Niedrig (0.9)",
    boost_med: "Mittel (1.3)",
    boost_high: "Stark (1.8)",
    sec_hotwords: "BEGRIFFE (ein Wort oder eine Phrase pro Zeile, max. 32 aktiv)",
    sec_replacements: "ERSETZUNGEN (Format: von => nach, Präfix [=] für Groß-/Kleinschreibung)",
    btn_open_json: "JSON öffnen…",
    btn_save_dict: "Speichern",
    dict_saved: "Wörterbuch gespeichert.",

    history_empty: "Der Verlauf ist leer. Tastenkürzel drücken und sprechen.",
    btn_copy: "Kopieren",
    btn_delete_item: "Löschen",
    btn_clear_history: "Verlauf leeren",

    btn_import_audio: "Datei erkennen…",
    btn_exit: "Beenden",
    btn_hide_to_tray: "In Tray minimieren",

    tray_ready: "Slovotok — Bereit zum Diktieren",
    tray_listening: "Slovotok — Aufnahme läuft...",
    tray_paused: "Slovotok — Pausiert",
    tray_toggle_dictation: "Diktat starten / stoppen",
    tray_settings: "Einstellungen…",
    tray_input_mode: "Eingabemodus",
    tray_rec_lang: "Erkennungssprache",
    tray_ui_lang: "Oberflächensprache",
    tray_languages: "Sprachen (75)…",
    tray_dictionary: "Wörterbuch & Ersetzungen…",
    tray_import_audio: "Audiodatei transkribieren…",
    tray_history: "Diktatverlauf",
    tray_history_empty: "(Leer)",
    tray_all_history: "Gesamter Verlauf…",
    tray_open_recordings: "Aufnahmeordner öffnen",
    tray_recover_recording: "Offene Aufnahme wiederherstellen",
    tray_pause: "Pausieren",
    tray_exit: "Beenden",

    ov_opening_mic: "Mikrofon wird geöffnet...",
    ov_recognizing: "Erkennung läuft...",
    ov_dictating: "Diktat läuft...",
    ov_listening_hint: "Höre zu... (Esc — Abbruch)",
    ov_btn_stop_tooltip: "Beenden & einfügen",
    ov_btn_cancel_tooltip: "Abbrechen (Esc)",

    imp_drop_hint: "Audiodatei hierher ziehen oder auswählen",
    imp_choose_file: "Datei wählen…",
    imp_lang: "Sprache",
    imp_cancel: "Abbrechen",
    imp_waiting: "Wartet auf eine Audiodatei",
    imp_cancelling: "Transkription wird abgebrochen…",
    imp_no_speech: "Keine Sprache in der Datei gefunden.",
    imp_cancelled: "Transkription abgebrochen.",
    imp_result_header: "ERKANNTER TEXT",
    imp_copy: "Kopieren",
    imp_save_srt: "SRT speichern",
    imp_save_txt: "TXT speichern",
    imp_copied: "Text kopiert.",
    imp_saved_txt: "Text als TXT gespeichert.",
    imp_saved_srt: "Untertitel als SRT gespeichert.",
    imp_busy: "Eine Datei wird bereits verarbeitet. Bitte warten oder abbrechen.",
    imp_filter_audio: "Audiodateien",
    imp_filter_all: "Alle Dateien",
    imp_filter_txt: "Text (*.txt)",
    imp_filter_srt: "Untertitel (*.srt)",
    imp_default_txt_name: "Transkript.txt",
    imp_default_srt_name: "Untertitel.srt",
    imp_drop_single_error: "Bitte eine einzelne Audiodatei ablegen.",

    notice_draft_recovered: "Entwurf im Verlauf wiederhergestellt.",
    notice_hands_free_limit: "15-Minuten-Limit erreicht und gespeichert.",
    notice_recording_recovered: "Aufnahme erkannt. Im Verlauf und Aufnahmeordner verfügbar.",
    notice_no_unfinished: "Keine unvollständigen Aufnahmen",
    notice_recording_empty: "Keine Sprache in der Aufnahme erkannt",
    notice_copied: "In die Zwischenablage kopiert.",
    notice_paste_restore_failed: "Text eingefügt. Zwischenablage nicht wiederhergestellt.",
    err_open_recordings: "Aufnahmeordner konnte nicht geöffnet werden",
    err_open_dict: "dictionary.json konnte nicht geöffnet werden",
    err_autostart: "Autostart konnte nicht konfiguriert werden.",
    err_paste_spawn: "Einfügen fehlgeschlagen. Text ist im Verlauf.",
    err_save_txt_wav: "TXT konnte nicht gespeichert werden. WAV erneut erkennbar.",
    err_audio_saved_suffix: " Aufgenommenes Audio wurde im Aufnahmeordner gespeichert.",
    err_audio_in_recordings_suffix: ". Audio ist im Aufnahmeordner verfügbar.",
    err_open_saved_recording: "Gespeicherte Aufnahme konnte nicht geöffnet werden",
};

static FR: UiStrings = UiStrings {
    app_name: "Slovotok",
    settings_title: "Slovotok — Paramètres",
    settings_subtitle: "Dictée locale · TinyASR v10 · 75 langues · tinylid + tinypar",
    import_title: "Slovotok — Transcription de fichier",
    error_title: "Slovotok — Erreur",

    tab_dictation: "Dictée",
    tab_languages: "Langues (75)",
    tab_dictionary: "Dictionnaire",
    tab_history: "Historique",

    sec_dictation: "DICTÉE",
    lbl_hotkey: "Raccourci",
    btn_change: "Modifier",
    btn_press_keys: "Appuyez sur une touche ou un bouton…",
    lbl_mode: "Activation",
    mode_hybrid: "Hybride",
    mode_ptt: "Maintien",
    mode_toggle: "Basculer",
    mode_hybrid_full: "Hybride (style Wispr Flow)",
    mode_ptt_full: "Maintien (Push-to-Talk)",
    mode_toggle_full: "Basculer (Toggle)",
    lbl_insert: "Mode de saisie",
    insert_paste: "Coller à la fin",
    insert_live: "Frappe en direct (Toggle)",
    insert_paste_full: "Coller à la fin",
    insert_live_full: "Frappe en direct",
    lbl_rec_lang: "Langue",
    lbl_ui_lang: "Langue de l'interface",
    lang_auto: "Auto-détection (tinylid)",
    lang_auto_word: "Auto",
    sec_mic: "MICROPHONE",
    mic_default: "Microphone système par défaut",
    lbl_level: "Niveau",
    btn_mic_test: "Tester",
    btn_mic_stop: "Arrêter",
    sec_system: "PRÉFÉRENCES",
    sw_live_text: "Afficher le texte en direct",
    sw_paragraphing: "Paragraphes et retours à la ligne (tinypar)",
    sw_sound_cues: "Sons de début / fin de dictée",
    sw_autostart: "Lancer au démarrage du système",
    wayland_hotkey_hint: "Sur Wayland, configurez le raccourci dans le système",
    hotkey_unset: "Non défini",

    sw_auto_all_packs: "Auto sur les packs installés",
    search_langs_placeholder: "Rechercher langue ou code (fr, ja, ar)…",
    badge_embedded: "Intégré",
    badge_active: "Actif",
    badge_installed: "Installé",
    badge_downloading: "Téléchargement…",
    unit_mb: "Mo",
    btn_select: "Choisir",
    btn_download: "Télécharger",
    btn_cancel: "Annuler",
    btn_delete: "Supprimer",

    sw_context_biasing: "Renforcer les termes (Context Biasing)",
    lbl_boost: "Intensité",
    boost_low: "Faible (0.9)",
    boost_med: "Moyenne (1.3)",
    boost_high: "Forte (1.8)",
    sec_hotwords: "MOTS-CLÉS (un mot ou une phrase par ligne, max. 32 actifs)",
    sec_replacements: "REMPLACEMENTS (format : source => cible, préfixe [=] sensible à la casse)",
    btn_open_json: "Ouvrir JSON…",
    btn_save_dict: "Enregistrer",
    dict_saved: "Dictionnaire enregistré.",

    history_empty: "L'historique est vide. Appuyez sur le raccourci et parlez.",
    btn_copy: "Copier",
    btn_delete_item: "Supprimer",
    btn_clear_history: "Effacer l'historique",

    btn_import_audio: "Transcrire un fichier…",
    btn_exit: "Quitter",
    btn_hide_to_tray: "Réduire",

    tray_ready: "Slovotok — Prêt à dicter",
    tray_listening: "Slovotok — Enregistrement...",
    tray_paused: "Slovotok — En pause",
    tray_toggle_dictation: "Démarrer / arrêter la dictée",
    tray_settings: "Paramètres…",
    tray_input_mode: "Mode de saisie",
    tray_rec_lang: "Langue de reconnaissance",
    tray_ui_lang: "Langue de l'interface",
    tray_languages: "Langues (75)…",
    tray_dictionary: "Dictionnaire et remplacements…",
    tray_import_audio: "Transcrire un fichier audio…",
    tray_history: "Historique des dictées",
    tray_history_empty: "(Vide)",
    tray_all_history: "Tout l'historique…",
    tray_open_recordings: "Ouvrir le dossier des enregistrements",
    tray_recover_recording: "Récupérer l'enregistrement incomplet",
    tray_pause: "Mettre en pause",
    tray_exit: "Quitter",

    ov_opening_mic: "Ouverture du micro...",
    ov_recognizing: "Reconnaissance...",
    ov_dictating: "Dictée en cours...",
    ov_listening_hint: "À l'écoute... (Échap pour annuler)",
    ov_btn_stop_tooltip: "Terminer et insérer",
    ov_btn_cancel_tooltip: "Annuler (Échap)",

    imp_drop_hint: "Déposez un fichier audio ici ou choisissez-le",
    imp_choose_file: "Choisir…",
    imp_lang: "Langue",
    imp_cancel: "Annuler",
    imp_waiting: "En attente d'un fichier audio",
    imp_cancelling: "Annulation en cours…",
    imp_no_speech: "Aucune parole détectée dans le fichier.",
    imp_cancelled: "Transcription annulée.",
    imp_result_header: "TEXTE TRANSCRIT",
    imp_copy: "Copier",
    imp_save_srt: "Enregistrer SRT",
    imp_save_txt: "Enregistrer TXT",
    imp_copied: "Texte copié.",
    imp_saved_txt: "Texte enregistré en TXT.",
    imp_saved_srt: "Sous-titres enregistrés en SRT.",
    imp_busy: "Un fichier est déjà en cours de traitement. Patientez ou annulez.",
    imp_filter_audio: "Fichiers audio",
    imp_filter_all: "Tous les fichiers",
    imp_filter_txt: "Texte (*.txt)",
    imp_filter_srt: "Sous-titres (*.srt)",
    imp_default_txt_name: "Transcription.txt",
    imp_default_srt_name: "Sous-titres.srt",
    imp_drop_single_error: "Déposez un seul fichier audio.",

    notice_draft_recovered: "Brouillon récupéré dans l'historique.",
    notice_hands_free_limit: "Limite de 15 minutes atteinte et enregistrée.",
    notice_recording_recovered: "Enregistrement transcrit. Disponible dans l'historique.",
    notice_no_unfinished: "Aucun enregistrement incomplet",
    notice_recording_empty: "Aucune parole reconnue dans l'enregistrement",
    notice_copied: "Copié dans le presse-papiers.",
    notice_paste_restore_failed: "Texte inséré. Impossible de restaurer le presse-papiers.",
    err_open_recordings: "Impossible d'ouvrir le dossier des enregistrements",
    err_open_dict: "Impossible d'ouvrir dictionary.json",
    err_autostart: "Impossible de configurer le démarrage automatique.",
    err_paste_spawn: "Échec du collage. La phrase est dans l'historique.",
    err_save_txt_wav: "Impossible d'écrire le TXT. Le WAV peut être retraité.",
    err_audio_saved_suffix: " L'audio capturé a été enregistré dans le dossier.",
    err_audio_in_recordings_suffix: ". Audio disponible dans le dossier des enregistrements.",
    err_open_saved_recording: "Impossible d'ouvrir l'enregistrement sauvegardé",
};

static ES: UiStrings = UiStrings {
    app_name: "Slovotok",
    settings_title: "Slovotok — Configuración",
    settings_subtitle: "Dictado local · TinyASR v10 · 75 idiomas · tinylid + tinypar",
    import_title: "Slovotok — Transcripción de archivo",
    error_title: "Slovotok — Error",

    tab_dictation: "Dictado",
    tab_languages: "Idiomas (75)",
    tab_dictionary: "Diccionario",
    tab_history: "Historial",

    sec_dictation: "DICTADO",
    lbl_hotkey: "Atajo",
    btn_change: "Cambiar",
    btn_press_keys: "Pulsa tecla o botón del ratón…",
    lbl_mode: "Activación",
    mode_hybrid: "Híbrido",
    mode_ptt: "Mantener",
    mode_toggle: "Alternar",
    mode_hybrid_full: "Híbrido (estilo Wispr Flow)",
    mode_ptt_full: "Mantener (Push-to-Talk)",
    mode_toggle_full: "Alternar (Toggle)",
    lbl_insert: "Modo de entrada",
    insert_paste: "Pegar al finalizar",
    insert_live: "Escritura en vivo (Toggle)",
    insert_paste_full: "Pegar al finalizar",
    insert_live_full: "Escritura en vivo",
    lbl_rec_lang: "Idioma",
    lbl_ui_lang: "Idioma de la interfaz",
    lang_auto: "Autodetección (tinylid)",
    lang_auto_word: "Auto",
    sec_mic: "MICRÓFONO",
    mic_default: "Micrófono predeterminado del sistema",
    lbl_level: "Nivel",
    btn_mic_test: "Probar",
    btn_mic_stop: "Detener",
    sec_system: "PREFERENCIAS",
    sw_live_text: "Mostrar texto en vivo en el overlay",
    sw_paragraphing: "Párrafos y saltos de línea (tinypar)",
    sw_sound_cues: "Sonidos de inicio / fin",
    sw_autostart: "Iniciar con el sistema",
    wayland_hotkey_hint: "En Wayland, configura el atajo global en el sistema",
    hotkey_unset: "Sin asignar",

    sw_auto_all_packs: "Auto en todos los instalados",
    search_langs_placeholder: "Buscar idioma o código (fr, ja, ar)…",
    badge_embedded: "Integrado",
    badge_active: "Activo",
    badge_installed: "Instalado",
    badge_downloading: "Descargando…",
    unit_mb: "MB",
    btn_select: "Elegir",
    btn_download: "Descargar",
    btn_cancel: "Cancelar",
    btn_delete: "Eliminar",

    sw_context_biasing: "Reforzar términos (Context Biasing)",
    lbl_boost: "Intensidad",
    boost_low: "Baja (0.9)",
    boost_med: "Media (1.3)",
    boost_high: "Alta (1.8)",
    sec_hotwords: "TÉRMINOS (una palabra o frase por línea, hasta 32 activos)",
    sec_replacements: "REEMPLAZOS (formato: origen => destino, prefijo [=] distingue mayúsculas)",
    btn_open_json: "Abrir JSON…",
    btn_save_dict: "Guardar",
    dict_saved: "Diccionario guardado.",

    history_empty: "El historial está vacío. Pulsa el atajo y habla.",
    btn_copy: "Copiar",
    btn_delete_item: "Eliminar",
    btn_clear_history: "Vaciar historial",

    btn_import_audio: "Transcribir archivo…",
    btn_exit: "Salir",
    btn_hide_to_tray: "Ocultar en bandeja",

    tray_ready: "Slovotok — Listo para dictar",
    tray_listening: "Slovotok — Grabando...",
    tray_paused: "Slovotok — En pausa",
    tray_toggle_dictation: "Iniciar / detener dictado",
    tray_settings: "Configuración…",
    tray_input_mode: "Modo de entrada",
    tray_rec_lang: "Idioma de reconocimiento",
    tray_ui_lang: "Idioma de la interfaz",
    tray_languages: "Idiomas (75)…",
    tray_dictionary: "Diccionario y reemplazos…",
    tray_import_audio: "Transcribir archivo de audio…",
    tray_history: "Historial de dictados",
    tray_history_empty: "(Vacío)",
    tray_all_history: "Todo el historial…",
    tray_open_recordings: "Abrir carpeta de grabaciones",
    tray_recover_recording: "Recuperar grabación pendiente",
    tray_pause: "Pausar atajo",
    tray_exit: "Salir",

    ov_opening_mic: "Abriendo micrófono...",
    ov_recognizing: "Reconociendo...",
    ov_dictating: "Dictando...",
    ov_listening_hint: "Escuchando... (Esc para cancelar)",
    ov_btn_stop_tooltip: "Finalizar e insertar",
    ov_btn_cancel_tooltip: "Cancelar (Esc)",

    imp_drop_hint: "Arrastra un archivo de audio aquí o elígelo",
    imp_choose_file: "Elegir archivo…",
    imp_lang: "Idioma",
    imp_cancel: "Cancelar",
    imp_waiting: "Esperando archivo de audio",
    imp_cancelling: "Cancelando transcripción…",
    imp_no_speech: "No se detectó voz en el archivo.",
    imp_cancelled: "Transcripción cancelada.",
    imp_result_header: "TEXTO TRANSCRITO",
    imp_copy: "Copiar",
    imp_save_srt: "Guardar SRT",
    imp_save_txt: "Guardar TXT",
    imp_copied: "Texto copiado.",
    imp_saved_txt: "Texto guardado en TXT.",
    imp_saved_srt: "Subtítulos guardados en SRT.",
    imp_busy: "Ya se está procesando un archivo. Espera o cancela.",
    imp_filter_audio: "Archivos de audio",
    imp_filter_all: "Todos los archivos",
    imp_filter_txt: "Texto (*.txt)",
    imp_filter_srt: "Subtítulos (*.srt)",
    imp_default_txt_name: "Transcripcion.txt",
    imp_default_srt_name: "Subtitulos.srt",
    imp_drop_single_error: "Arrastra un solo archivo de audio.",

    notice_draft_recovered: "Borrador recuperado en el historial.",
    notice_hands_free_limit: "Límite de 15 minutos alcanzado y guardado.",
    notice_recording_recovered: "Grabación transcrita. Disponible en historial y carpeta.",
    notice_no_unfinished: "No hay grabaciones pendientes",
    notice_recording_empty: "No se reconoció voz en la grabación",
    notice_copied: "Copiado al portapapeles.",
    notice_paste_restore_failed: "Texto insertado. No se pudo restaurar el portapapeles.",
    err_open_recordings: "No se pudo abrir la carpeta de grabaciones",
    err_open_dict: "No se pudo abrir dictionary.json",
    err_autostart: "No se pudo configurar el inicio automático.",
    err_paste_spawn: "No se pudo iniciar el pegado. La frase está en el historial.",
    err_save_txt_wav: "No se pudo escribir TXT. El WAV se puede volver a transcribir.",
    err_audio_saved_suffix: " El audio capturado se guardó en la carpeta de grabaciones.",
    err_audio_in_recordings_suffix: ". Audio disponible en la carpeta de grabaciones.",
    err_open_saved_recording: "No se pudo abrir la grabación guardada",
};

static ZH: UiStrings = UiStrings {
    app_name: "Slovotok",
    settings_title: "Slovotok — 设置",
    settings_subtitle: "本地语音听写 · TinyASR v10 · 75 种语言 · tinylid + tinypar",
    import_title: "Slovotok — 音频文件转录",
    error_title: "Slovotok — 错误",

    tab_dictation: "听写",
    tab_languages: "语言 (75)",
    tab_dictionary: "词典",
    tab_history: "历史",

    sec_dictation: "听写设置",
    lbl_hotkey: "快捷键",
    btn_change: "修改",
    btn_press_keys: "请按键盘或鼠标侧键…",
    lbl_mode: "触发方式",
    mode_hybrid: "混合",
    mode_ptt: "按住",
    mode_toggle: "切换",
    mode_hybrid_full: "混合（Wispr Flow 模式）",
    mode_ptt_full: "按住说话 (Push-to-Talk)",
    mode_toggle_full: "切换 (Toggle)",
    lbl_insert: "输入方式",
    insert_paste: "完成后粘贴",
    insert_live: "实时输入 (Toggle)",
    insert_paste_full: "完成后粘贴",
    insert_live_full: "实时输入",
    lbl_rec_lang: "识别语言",
    lbl_ui_lang: "界面语言",
    lang_auto: "自动检测 (tinylid)",
    lang_auto_word: "自动",
    sec_mic: "麦克风",
    mic_default: "系统默认麦克风",
    lbl_level: "音量",
    btn_mic_test: "测试",
    btn_mic_stop: "停止",
    sec_system: "偏好设置",
    sw_live_text: "在悬浮窗显示实时文字",
    sw_paragraphing: "自动分段与换行 (tinypar)",
    sw_sound_cues: "开始 / 结束提示音",
    sw_autostart: "开机自动启动",
    wayland_hotkey_hint: "在 Wayland 下请在系统设置中绑定全局快捷键",
    hotkey_unset: "未设置",

    sw_auto_all_packs: "自动识别所有已下载语言",
    search_langs_placeholder: "搜索语言或代码 (fr, ja, ar)…",
    badge_embedded: "内置",
    badge_active: "当前",
    badge_installed: "已安装",
    badge_downloading: "下载中…",
    unit_mb: "MB",
    btn_select: "选择",
    btn_download: "下载",
    btn_cancel: "取消",
    btn_delete: "删除",

    sw_context_biasing: "热词增强 (Context Biasing)",
    lbl_boost: "增强强度",
    boost_low: "低 (0.9)",
    boost_med: "中 (1.3)",
    boost_high: "高 (1.8)",
    sec_hotwords: "热词列表（每行一个词或短语，最多 32 个生效）",
    sec_replacements: "自动替换（格式：原词 => 新词，前缀 [=] 区分大小写）",
    btn_open_json: "打开 JSON…",
    btn_save_dict: "保存词典",
    dict_saved: "词典已保存。",

    history_empty: "听写历史为空。按下快捷键开始说话。",
    btn_copy: "复制",
    btn_delete_item: "删除",
    btn_clear_history: "清空历史",

    btn_import_audio: "转录文件…",
    btn_exit: "退出",
    btn_hide_to_tray: "最小化到托盘",

    tray_ready: "Slovotok — 准备就绪",
    tray_listening: "Slovotok — 正在录音...",
    tray_paused: "Slovotok — 已暂停",
    tray_toggle_dictation: "开始 / 停止听写",
    tray_settings: "设置…",
    tray_input_mode: "输入方式",
    tray_rec_lang: "识别语言",
    tray_ui_lang: "界面语言",
    tray_languages: "语言 (75)…",
    tray_dictionary: "词典与替换…",
    tray_import_audio: "转录音频文件…",
    tray_history: "听写历史",
    tray_history_empty: "（暂无记录）",
    tray_all_history: "查看全部历史…",
    tray_open_recordings: "打开录音文件夹",
    tray_recover_recording: "恢复未完成录音",
    tray_pause: "暂停监听",
    tray_exit: "退出",

    ov_opening_mic: "正在打开麦克风...",
    ov_recognizing: "正在识别...",
    ov_dictating: "正在听写...",
    ov_listening_hint: "正在聆听... (Esc 取消)",
    ov_btn_stop_tooltip: "完成并插入",
    ov_btn_cancel_tooltip: "取消 (Esc)",

    imp_drop_hint: "将音频文件拖放到此处或从磁盘选择",
    imp_choose_file: "选择文件…",
    imp_lang: "语言",
    imp_cancel: "取消",
    imp_waiting: "等待音频文件",
    imp_cancelling: "正在取消转录…",
    imp_no_speech: "文件中未检测到语音。",
    imp_cancelled: "转录已取消。",
    imp_result_header: "识别结果",
    imp_copy: "复制",
    imp_save_srt: "保存 SRT",
    imp_save_txt: "保存 TXT",
    imp_copied: "文字已复制。",
    imp_saved_txt: "已保存为 TXT。",
    imp_saved_srt: "字幕已保存为 SRT。",
    imp_busy: "正在处理其他文件，请等待完成或取消。",
    imp_filter_audio: "音频文件",
    imp_filter_all: "所有文件",
    imp_filter_txt: "文本 (*.txt)",
    imp_filter_srt: "字幕 (*.srt)",
    imp_default_txt_name: "转写文本.txt",
    imp_default_srt_name: "字幕.srt",
    imp_drop_single_error: "请拖放单个音频文件。",

    notice_draft_recovered: "草稿已恢复到历史记录。",
    notice_hands_free_limit: "已达到 15 分钟上限并保存录音。",
    notice_recording_recovered: "录音已识别，可在历史记录和录音文件夹查看。",
    notice_no_unfinished: "没有未完成的录音",
    notice_recording_empty: "录音中未识别到语音",
    notice_copied: "已复制到剪贴板。",
    notice_paste_restore_failed: "文本已输入，无法恢复剪贴板。",
    err_open_recordings: "无法打开录音文件夹",
    err_open_dict: "无法打开 dictionary.json",
    err_autostart: "无法配置开机自启。",
    err_paste_spawn: "无法启动粘贴线程，文本已保存在历史记录中。",
    err_save_txt_wav: "无法写入 TXT，WAV 文件可重新识别。",
    err_audio_saved_suffix: " 已捕获音频已保存至录音文件夹。",
    err_audio_in_recordings_suffix: "。音频可在录音文件夹中查看。",
    err_open_saved_recording: "无法打开已保存的录音",
};

pub fn strings(lang: ResolvedUiLanguage) -> &'static UiStrings {
    match lang {
        ResolvedUiLanguage::Ru => &RU,
        ResolvedUiLanguage::En => &EN,
        ResolvedUiLanguage::Uk => &UK,
        ResolvedUiLanguage::De => &DE,
        ResolvedUiLanguage::Fr => &FR,
        ResolvedUiLanguage::Es => &ES,
        ResolvedUiLanguage::Zh => &ZH,
    }
}

pub fn tr(lang: UiLanguage) -> &'static UiStrings {
    strings(lang.resolve())
}

pub fn fmt_tray_press(lang: UiLanguage, hotkey: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Словоток — Нажмите {hotkey}"),
        ResolvedUiLanguage::En => format!("Slovotok — Press {hotkey}"),
        ResolvedUiLanguage::Uk => format!("Словоток — Натисніть {hotkey}"),
        ResolvedUiLanguage::De => format!("Slovotok — {hotkey} drücken"),
        ResolvedUiLanguage::Fr => format!("Slovotok — Appuyez sur {hotkey}"),
        ResolvedUiLanguage::Es => format!("Slovotok — Pulsa {hotkey}"),
        ResolvedUiLanguage::Zh => format!("Slovotok — 按下 {hotkey}"),
    }
}

pub fn fmt_notice_input_mode(lang: UiLanguage, mode_label: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Способ ввода: {mode_label}"),
        ResolvedUiLanguage::En => format!("Input mode: {mode_label}"),
        ResolvedUiLanguage::Uk => format!("Спосіб введення: {mode_label}"),
        ResolvedUiLanguage::De => format!("Eingabemodus: {mode_label}"),
        ResolvedUiLanguage::Fr => format!("Mode de saisie : {mode_label}"),
        ResolvedUiLanguage::Es => format!("Modo de entrada: {mode_label}"),
        ResolvedUiLanguage::Zh => format!("输入方式：{mode_label}"),
    }
}

pub fn fmt_notice_language(lang: UiLanguage, label: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Язык: {label}"),
        ResolvedUiLanguage::En => format!("Language: {label}"),
        ResolvedUiLanguage::Uk => format!("Мова: {label}"),
        ResolvedUiLanguage::De => format!("Sprache: {label}"),
        ResolvedUiLanguage::Fr => format!("Langue : {label}"),
        ResolvedUiLanguage::Es => format!("Idioma: {label}"),
        ResolvedUiLanguage::Zh => format!("语言：{label}"),
    }
}

pub fn fmt_notice_ui_language(lang: UiLanguage, label: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Язык интерфейса: {label}"),
        ResolvedUiLanguage::En => format!("UI language: {label}"),
        ResolvedUiLanguage::Uk => format!("Мова інтерфейсу: {label}"),
        ResolvedUiLanguage::De => format!("Oberflächensprache: {label}"),
        ResolvedUiLanguage::Fr => format!("Langue de l'interface : {label}"),
        ResolvedUiLanguage::Es => format!("Idioma de la interfaz: {label}"),
        ResolvedUiLanguage::Zh => format!("界面语言：{label}"),
    }
}

pub fn fmt_pack_installed(lang: UiLanguage, pack_id: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Пакет {pack_id} установлен и готов к работе."),
        ResolvedUiLanguage::En => format!("Pack {pack_id} is installed and ready."),
        ResolvedUiLanguage::Uk => format!("Пакет {pack_id} встановлено й готовий до роботи."),
        ResolvedUiLanguage::De => format!("Paket {pack_id} ist installiert und bereit."),
        ResolvedUiLanguage::Fr => format!("Le pack {pack_id} est installé et prêt."),
        ResolvedUiLanguage::Es => format!("El paquete {pack_id} está instalado y listo."),
        ResolvedUiLanguage::Zh => format!("语言包 {pack_id} 已安装并就绪。"),
    }
}

pub fn fmt_pack_error(lang: UiLanguage, pack_id: &str, err: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Ошибка {pack_id}: {err}"),
        ResolvedUiLanguage::En => format!("Error {pack_id}: {err}"),
        ResolvedUiLanguage::Uk => format!("Помилка {pack_id}: {err}"),
        ResolvedUiLanguage::De => format!("Fehler {pack_id}: {err}"),
        ResolvedUiLanguage::Fr => format!("Erreur {pack_id} : {err}"),
        ResolvedUiLanguage::Es => format!("Error {pack_id}: {err}"),
        ResolvedUiLanguage::Zh => format!("错误 {pack_id}：{err}"),
    }
}

pub fn fmt_pack_deleted(lang: UiLanguage, pack_id: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Пакет {pack_id} удалён."),
        ResolvedUiLanguage::En => format!("Pack {pack_id} removed."),
        ResolvedUiLanguage::Uk => format!("Пакет {pack_id} видалено."),
        ResolvedUiLanguage::De => format!("Paket {pack_id} gelöscht."),
        ResolvedUiLanguage::Fr => format!("Le pack {pack_id} a été supprimé."),
        ResolvedUiLanguage::Es => format!("Paquete {pack_id} eliminado."),
        ResolvedUiLanguage::Zh => format!("语言包 {pack_id} 已删除。"),
    }
}

pub fn fmt_active_pack(lang: UiLanguage, pack_id: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Активный пакет: {pack_id}"),
        ResolvedUiLanguage::En => format!("Active pack: {pack_id}"),
        ResolvedUiLanguage::Uk => format!("Активний пакет: {pack_id}"),
        ResolvedUiLanguage::De => format!("Aktives Paket: {pack_id}"),
        ResolvedUiLanguage::Fr => format!("Pack actif : {pack_id}"),
        ResolvedUiLanguage::Es => format!("Paquete activo: {pack_id}"),
        ResolvedUiLanguage::Zh => format!("当前语言包：{pack_id}"),
    }
}

pub fn fmt_pack_downloading(lang: UiLanguage, pack_id: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Загрузка {pack_id}…"),
        ResolvedUiLanguage::En => format!("Downloading {pack_id}…"),
        ResolvedUiLanguage::Uk => format!("Завантаження {pack_id}…"),
        ResolvedUiLanguage::De => format!("Lade {pack_id}…"),
        ResolvedUiLanguage::Fr => format!("Téléchargement de {pack_id}…"),
        ResolvedUiLanguage::Es => format!("Descargando {pack_id}…"),
        ResolvedUiLanguage::Zh => format!("正在下载 {pack_id}…"),
    }
}

pub fn fmt_packs_shown(lang: UiLanguage, shown: usize, total: usize) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => {
            format!("Показано пакетов: {shown} из {total}. Прокрутка колесом мыши.")
        }
        ResolvedUiLanguage::En => format!("Showing {shown} of {total} packs. Scroll to browse."),
        ResolvedUiLanguage::Uk => {
            format!("Показано пакетів: {shown} з {total}. Прокрутка колесом миші.")
        }
        ResolvedUiLanguage::De => format!("{shown} von {total} Paketen angezeigt."),
        ResolvedUiLanguage::Fr => format!("{shown} sur {total} packs affichés."),
        ResolvedUiLanguage::Es => format!("Mostrando {shown} de {total} paquetes."),
        ResolvedUiLanguage::Zh => format!("显示 {shown} / {total} 个语言包，可滚动浏览。"),
    }
}

pub fn fmt_dict_saved(lang: UiLanguage, hotwords: usize, replacements: usize) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => {
            format!("Сохранено: {hotwords} подсказок, {replacements} замен.")
        }
        ResolvedUiLanguage::En => format!("Saved: {hotwords} hotwords, {replacements} replacements."),
        ResolvedUiLanguage::Uk => format!("Збережено: {hotwords} підказок, {replacements} замін."),
        ResolvedUiLanguage::De => {
            format!("Gespeichert: {hotwords} Begriffe, {replacements} Ersetzungen.")
        }
        ResolvedUiLanguage::Fr => {
            format!("Enregistré : {hotwords} mots-clés, {replacements} remplacements.")
        }
        ResolvedUiLanguage::Es => {
            format!("Guardado: {hotwords} términos, {replacements} reemplazos.")
        }
        ResolvedUiLanguage::Zh => format!("已保存：{hotwords} 个热词，{replacements} 条替换。"),
    }
}

pub fn fmt_history_count(lang: UiLanguage, count: usize) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => {
            format!("Сохранено записей: {count} (максимум 50). Колесо мыши — прокрутка.")
        }
        ResolvedUiLanguage::En => format!("Saved items: {count} (max 50). Scroll to browse."),
        ResolvedUiLanguage::Uk => {
            format!("Збережено записів: {count} (максимум 50). Колесо миші — прокрутка.")
        }
        ResolvedUiLanguage::De => format!("Gespeicherte Einträge: {count} (max. 50)."),
        ResolvedUiLanguage::Fr => format!("Entrées enregistrées : {count} (max. 50)."),
        ResolvedUiLanguage::Es => format!("Elementos guardados: {count} (máx. 50)."),
        ResolvedUiLanguage::Zh => format!("已保存 {count} 条记录（最多 50 条）。"),
    }
}

pub fn fmt_imp_recognizing(lang: UiLanguage, filename: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Распознаю {filename}…"),
        ResolvedUiLanguage::En => format!("Transcribing {filename}…"),
        ResolvedUiLanguage::Uk => format!("Розпізнаю {filename}…"),
        ResolvedUiLanguage::De => format!("Transkribiere {filename}…"),
        ResolvedUiLanguage::Fr => format!("Transcription de {filename}…"),
        ResolvedUiLanguage::Es => format!("Transcribiendo {filename}…"),
        ResolvedUiLanguage::Zh => format!("正在转录 {filename}…"),
    }
}

pub fn fmt_imp_done(lang: UiLanguage, badge: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => {
            format!("Готово [{badge}]. Можно скопировать или сохранить TXT/SRT.")
        }
        ResolvedUiLanguage::En => format!("Done [{badge}]. Copy or save as TXT/SRT."),
        ResolvedUiLanguage::Uk => {
            format!("Готово [{badge}]. Можна скопіювати або зберегти TXT/SRT.")
        }
        ResolvedUiLanguage::De => format!("Fertig [{badge}]. Kopieren oder als TXT/SRT speichern."),
        ResolvedUiLanguage::Fr => format!("Terminé [{badge}]. Copier ou enregistrer en TXT/SRT."),
        ResolvedUiLanguage::Es => format!("Listo [{badge}]. Copia o guarda como TXT/SRT."),
        ResolvedUiLanguage::Zh => format!("完成 [{badge}]。可复制或保存为 TXT/SRT。"),
    }
}

pub fn fmt_imp_dialog_error(lang: UiLanguage, code: u32) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Диалог выбора файла завершился с ошибкой {code}."),
        ResolvedUiLanguage::En => format!("File dialog failed with error {code}."),
        ResolvedUiLanguage::Uk => format!("Діалог вибору файлу завершився з помилкою {code}."),
        ResolvedUiLanguage::De => format!("Dateidialog fehlgeschlagen (Fehler {code})."),
        ResolvedUiLanguage::Fr => format!("Échec de la boîte de dialogue de fichier ({code})."),
        ResolvedUiLanguage::Es => format!("El diálogo de archivos falló con error {code}."),
        ResolvedUiLanguage::Zh => format!("文件对话框出错（错误代码 {code}）。"),
    }
}

pub fn fmt_imp_need_ext(lang: UiLanguage, ext: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Для результата выберите имя с расширением .{ext}."),
        ResolvedUiLanguage::En => format!("Choose a file name ending with .{ext}."),
        ResolvedUiLanguage::Uk => format!("Для результату виберіть ім'я з розширенням .{ext}."),
        ResolvedUiLanguage::De => format!("Bitte einen Dateinamen mit der Endung .{ext} wählen."),
        ResolvedUiLanguage::Fr => format!("Choisissez un nom de fichier se terminant par .{ext}."),
        ResolvedUiLanguage::Es => format!("Elige un nombre de archivo con extensión .{ext}."),
        ResolvedUiLanguage::Zh => format!("请选择以 .{ext} 结尾的文件名。"),
    }
}

pub fn fmt_imp_file_exists(lang: UiLanguage, ext: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Файл уже существует. Выберите другое имя для .{ext}."),
        ResolvedUiLanguage::En => format!("File already exists. Choose another .{ext} file name."),
        ResolvedUiLanguage::Uk => format!("Файл уже існує. Виберіть інше ім'я для .{ext}."),
        ResolvedUiLanguage::De => format!("Datei existiert bereits. Bitte anderen Namen für .{ext} wählen."),
        ResolvedUiLanguage::Fr => format!("Le fichier existe déjà. Choisissez un autre nom .{ext}."),
        ResolvedUiLanguage::Es => format!("El archivo ya existe. Elige otro nombre .{ext}."),
        ResolvedUiLanguage::Zh => format!("文件已存在，请换一个 .{ext} 文件名。"),
    }
}

pub fn fmt_imp_save_failed(lang: UiLanguage, ext: &str, err: &str) -> String {
    match lang.resolve() {
        ResolvedUiLanguage::Ru => format!("Не удалось сохранить .{ext}: {err}"),
        ResolvedUiLanguage::En => format!("Failed to save .{ext}: {err}"),
        ResolvedUiLanguage::Uk => format!("Не вдалося зберегти .{ext}: {err}"),
        ResolvedUiLanguage::De => format!(".{ext} konnte nicht gespeichert werden: {err}"),
        ResolvedUiLanguage::Fr => format!("Impossible d'enregistrer .{ext} : {err}"),
        ResolvedUiLanguage::Es => format!("No se pudo guardar .{ext}: {err}"),
        ResolvedUiLanguage::Zh => format!("无法保存 .{ext}：{err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_resolved_languages_have_non_empty_strings() {
        let langs = [
            ResolvedUiLanguage::Ru,
            ResolvedUiLanguage::En,
            ResolvedUiLanguage::Uk,
            ResolvedUiLanguage::De,
            ResolvedUiLanguage::Fr,
            ResolvedUiLanguage::Es,
            ResolvedUiLanguage::Zh,
        ];
        for lang in langs {
            let s = strings(lang);
            let fields = [
                s.app_name,
                s.settings_title,
                s.settings_subtitle,
                s.import_title,
                s.error_title,
                s.tab_dictation,
                s.tab_languages,
                s.tab_dictionary,
                s.tab_history,
                s.sec_dictation,
                s.lbl_hotkey,
                s.btn_change,
                s.btn_press_keys,
                s.lbl_mode,
                s.mode_hybrid,
                s.mode_ptt,
                s.mode_toggle,
                s.mode_hybrid_full,
                s.mode_ptt_full,
                s.mode_toggle_full,
                s.lbl_insert,
                s.insert_paste,
                s.insert_live,
                s.insert_paste_full,
                s.insert_live_full,
                s.lbl_rec_lang,
                s.lbl_ui_lang,
                s.lang_auto,
                s.lang_auto_word,
                s.sec_mic,
                s.mic_default,
                s.lbl_level,
                s.btn_mic_test,
                s.btn_mic_stop,
                s.sec_system,
                s.sw_live_text,
                s.sw_paragraphing,
                s.sw_sound_cues,
                s.sw_autostart,
                s.wayland_hotkey_hint,
                s.hotkey_unset,
                s.sw_auto_all_packs,
                s.search_langs_placeholder,
                s.badge_embedded,
                s.badge_active,
                s.badge_installed,
                s.badge_downloading,
                s.unit_mb,
                s.btn_select,
                s.btn_download,
                s.btn_cancel,
                s.btn_delete,
                s.sw_context_biasing,
                s.lbl_boost,
                s.boost_low,
                s.boost_med,
                s.boost_high,
                s.sec_hotwords,
                s.sec_replacements,
                s.btn_open_json,
                s.btn_save_dict,
                s.dict_saved,
                s.history_empty,
                s.btn_copy,
                s.btn_delete_item,
                s.btn_clear_history,
                s.btn_import_audio,
                s.btn_exit,
                s.btn_hide_to_tray,
                s.tray_ready,
                s.tray_listening,
                s.tray_paused,
                s.tray_toggle_dictation,
                s.tray_settings,
                s.tray_input_mode,
                s.tray_rec_lang,
                s.tray_ui_lang,
                s.tray_languages,
                s.tray_dictionary,
                s.tray_import_audio,
                s.tray_history,
                s.tray_history_empty,
                s.tray_all_history,
                s.tray_open_recordings,
                s.tray_recover_recording,
                s.tray_pause,
                s.tray_exit,
                s.ov_opening_mic,
                s.ov_recognizing,
                s.ov_dictating,
                s.ov_listening_hint,
                s.ov_btn_stop_tooltip,
                s.ov_btn_cancel_tooltip,
                s.imp_drop_hint,
                s.imp_choose_file,
                s.imp_lang,
                s.imp_cancel,
                s.imp_waiting,
                s.imp_cancelling,
                s.imp_no_speech,
                s.imp_cancelled,
                s.imp_result_header,
                s.imp_copy,
                s.imp_save_srt,
                s.imp_save_txt,
                s.imp_copied,
                s.imp_saved_txt,
                s.imp_saved_srt,
                s.imp_busy,
                s.imp_filter_audio,
                s.imp_filter_all,
                s.imp_filter_txt,
                s.imp_filter_srt,
                s.imp_default_txt_name,
                s.imp_default_srt_name,
                s.imp_drop_single_error,
                s.notice_draft_recovered,
                s.notice_hands_free_limit,
                s.notice_recording_recovered,
                s.notice_no_unfinished,
                s.notice_recording_empty,
                s.notice_copied,
                s.notice_paste_restore_failed,
                s.err_open_recordings,
                s.err_open_dict,
                s.err_autostart,
                s.err_paste_spawn,
                s.err_save_txt_wav,
                s.err_audio_saved_suffix,
                s.err_audio_in_recordings_suffix,
                s.err_open_saved_recording,
            ];
            for (idx, field) in fields.iter().enumerate() {
                assert!(!field.trim().is_empty(), "empty field #{idx} for {lang:?}");
            }
        }
        assert_eq!(UiLanguage::all().len(), 8);
        for lang in UiLanguage::all() {
            assert!(!lang.menu_label().is_empty());
            assert!(!lang.short_label().is_empty());
            assert!(!lang.pill_label().is_empty());
        }
    }

    #[test]
    fn parse_locale_tag_handles_common_variants() {
        assert_eq!(UiLanguage::parse_locale_tag("ru_RU.UTF-8"), Some(ResolvedUiLanguage::Ru));
        assert_eq!(UiLanguage::parse_locale_tag("en-US"), Some(ResolvedUiLanguage::En));
        assert_eq!(UiLanguage::parse_locale_tag("uk_UA.UTF-8"), Some(ResolvedUiLanguage::Uk));
        assert_eq!(UiLanguage::parse_locale_tag("ua"), Some(ResolvedUiLanguage::Uk));
        assert_eq!(UiLanguage::parse_locale_tag("de_DE@euro"), Some(ResolvedUiLanguage::De));
        assert_eq!(UiLanguage::parse_locale_tag("fr-FR"), Some(ResolvedUiLanguage::Fr));
        assert_eq!(UiLanguage::parse_locale_tag("es_ES.UTF-8"), Some(ResolvedUiLanguage::Es));
        assert_eq!(UiLanguage::parse_locale_tag("zh-Hans-CN"), Some(ResolvedUiLanguage::Zh));
        assert_eq!(UiLanguage::parse_locale_tag("zh_CN.UTF-8"), Some(ResolvedUiLanguage::Zh));
        assert_eq!(UiLanguage::parse_locale_tag("C"), None);
        assert_eq!(UiLanguage::parse_locale_tag("POSIX"), None);
        assert_eq!(UiLanguage::parse_locale_tag("C.UTF-8"), None);
        assert_eq!(UiLanguage::parse_locale_tag("ja_JP.UTF-8"), None);
        assert_eq!(UiLanguage::parse_locale_tag(""), None);
    }

    #[test]
    fn format_helpers_include_arguments() {
        for lang in UiLanguage::all() {
            assert!(fmt_tray_press(lang, "Ctrl+Win").contains("Ctrl+Win"));
            assert!(fmt_notice_input_mode(lang, "MODE").contains("MODE"));
            assert!(fmt_notice_language(lang, "LANG").contains("LANG"));
            assert!(fmt_notice_ui_language(lang, "UILANG").contains("UILANG"));
            assert!(fmt_pack_installed(lang, "fr-de").contains("fr-de"));
            assert!(fmt_pack_error(lang, "fr-de", "boom").contains("boom"));
            assert!(fmt_pack_deleted(lang, "fr-de").contains("fr-de"));
            assert!(fmt_active_pack(lang, "en-ru-uk").contains("en-ru-uk"));
            assert!(fmt_history_count(lang, 7).contains('7'));
            assert!(fmt_imp_recognizing(lang, "a.wav").contains("a.wav"));
            assert!(fmt_imp_done(lang, "RU").contains("RU"));
            assert!(fmt_imp_dialog_error(lang, 12345).contains("12345"));
            assert!(fmt_imp_need_ext(lang, "srt").contains(".srt"));
            assert!(fmt_imp_file_exists(lang, "txt").contains(".txt"));
            assert!(fmt_imp_save_failed(lang, "txt", "disk full").contains("disk full"));
        }
    }
}
