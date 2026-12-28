use crate::i18n::ResolvedUiLanguage;

/// Каталог всех 38 языковых пакетов `TelegramMessenger/TinyASR` (75 языков и вариантов письменности).
#[derive(Clone, Copy, Debug)]
pub struct ModelPackSpec {
    pub id: &'static str,
    pub file_name: &'static str,
    pub name_ru: &'static str,
    pub name_en: &'static str,
    pub langs: &'static [&'static str],
    pub size_mb: f32,
    pub embedded: bool,
}

pub fn pack_display_name(pack: &ModelPackSpec, lang: ResolvedUiLanguage) -> &'static str {
    match lang {
        ResolvedUiLanguage::Ru => pack.name_ru,
        _ => pack.name_en,
    }
}

const HF_MODELS_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";
const GH_MODELS_BASE: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models";

pub const EMBEDDED_PACK_ID: &str = "en-ru-uk";

pub const MODEL_PACKS: &[ModelPackSpec] = &[
    ModelPackSpec {
        id: "en-ru-uk",
        file_name: "en-ru-uk.tzf.gz",
        name_ru: "Английский, русский, украинский",
        name_en: "English, Russian, Ukrainian",
        langs: &["en", "ru", "uk"],
        size_mb: 33.4,
        embedded: true,
    },
    ModelPackSpec {
        id: "en-es-it-pt",
        file_name: "en-es-it-pt.tzf.gz",
        name_ru: "Испанский, итальянский, португальский",
        name_en: "Spanish, Italian, Portuguese",
        langs: &["es", "it", "pt"],
        size_mb: 32.2,
        embedded: false,
    },
    ModelPackSpec {
        id: "fr-de",
        file_name: "fr-de.tzf.gz",
        name_ru: "Французский, немецкий",
        name_en: "French, German",
        langs: &["fr", "de"],
        size_mb: 32.3,
        embedded: false,
    },
    ModelPackSpec {
        id: "pl-cs-sk",
        file_name: "pl-cs-sk.tzf.gz",
        name_ru: "Польский, чешский, словацкий",
        name_en: "Polish, Czech, Slovak",
        langs: &["pl", "cs", "sk"],
        size_mb: 31.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "bg-sr-hr-bs-sl-mk",
        file_name: "bg-sr-hr-bs-sl-mk.tzf.gz",
        name_ru: "Южнославянские (BG, SR, HR, BS, SL, MK)",
        name_en: "South Slavic (BG, SR, HR, BS, SL, MK)",
        langs: &["bg", "sr", "sr_latn", "hr", "bs", "sl", "mk"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "nl-sv-no-da-is-af",
        file_name: "nl-sv-no-da-is-af.tzf.gz",
        name_ru: "Германские (NL, SV, NO, DA, IS, AF)",
        name_en: "Germanic (NL, SV, NO, DA, IS, AF)",
        langs: &["nl", "sv", "no-Bokmål", "no-Nynorsk", "da", "is", "af"],
        size_mb: 38.3,
        embedded: false,
    },
    ModelPackSpec {
        id: "hu-fi-et",
        file_name: "hu-fi-et.tzf.gz",
        name_ru: "Венгерский, финский, эстонский",
        name_en: "Hungarian, Finnish, Estonian",
        langs: &["hu", "fi", "et"],
        size_mb: 37.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "ro-sq",
        file_name: "ro-sq.tzf.gz",
        name_ru: "Румынский, албанский",
        name_en: "Romanian, Albanian",
        langs: &["ro", "sq"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "el",
        file_name: "el.tzf.gz",
        name_ru: "Греческий",
        name_en: "Greek",
        langs: &["el"],
        size_mb: 35.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "lt-lv",
        file_name: "lt-lv.tzf.gz",
        name_ru: "Литовский, латышский",
        name_en: "Lithuanian, Latvian",
        langs: &["lt", "lv"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "be",
        file_name: "be.tzf.gz",
        name_ru: "Белорусский",
        name_en: "Belarusian",
        langs: &["be"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "zh",
        file_name: "zh.tzf.gz",
        name_ru: "Китайский (упрощённый и традиционный)",
        name_en: "Chinese (Simplified & Traditional)",
        langs: &["zh-Hans", "zh-Hant"],
        size_mb: 37.2,
        embedded: false,
    },
    ModelPackSpec {
        id: "ja",
        file_name: "ja.tzf.gz",
        name_ru: "Японский (стандарт, хирагана, катакана)",
        name_en: "Japanese (Standard, Hiragana, Katakana)",
        langs: &["ja", "ja-Hira", "ja-Kana"],
        size_mb: 38.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "ko",
        file_name: "ko.tzf.gz",
        name_ru: "Корейский",
        name_en: "Korean",
        langs: &["ko"],
        size_mb: 37.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "vi",
        file_name: "vi.tzf.gz",
        name_ru: "Вьетнамский",
        name_en: "Vietnamese",
        langs: &["vi"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "th-lo",
        file_name: "th-lo.tzf.gz",
        name_ru: "Тайский, лаосский",
        name_en: "Thai, Lao",
        langs: &["th", "lo"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "id-ms",
        file_name: "id-ms.tzf.gz",
        name_ru: "Индонезийский, малайский",
        name_en: "Indonesian, Malay",
        langs: &["id", "ms"],
        size_mb: 31.3,
        embedded: false,
    },
    ModelPackSpec {
        id: "my",
        file_name: "my.tzf.gz",
        name_ru: "Бирманский",
        name_en: "Burmese",
        langs: &["my"],
        size_mb: 35.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "en-km",
        file_name: "en-km.tzf.gz",
        name_ru: "Кхмерский",
        name_en: "Khmer",
        langs: &["km"],
        size_mb: 30.1,
        embedded: false,
    },
    ModelPackSpec {
        id: "yue",
        file_name: "yue.tzf.gz",
        name_ru: "Кантонский",
        name_en: "Cantonese",
        langs: &["yue"],
        size_mb: 39.7,
        embedded: false,
    },
    ModelPackSpec {
        id: "ar",
        file_name: "ar.tzf.gz",
        name_ru: "Арабский (стандарт + 11 диалектов)",
        name_en: "Arabic (MSA + 11 dialects)",
        langs: &[
            "ar",
            "ar-EG",
            "ar-Levantine",
            "ar-Gulf",
            "ar-IQ",
            "ar-MA",
            "ar-DZ",
            "ar-TN",
            "ar-LY",
            "ar-SD",
            "ar-YE",
            "ar-MR",
        ],
        size_mb: 31.3,
        embedded: false,
    },
    ModelPackSpec {
        id: "fa",
        file_name: "fa.tzf.gz",
        name_ru: "Персидский (фарси)",
        name_en: "Persian (Farsi)",
        langs: &["fa"],
        size_mb: 35.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "en-fa",
        file_name: "en-fa.tzf.gz",
        name_ru: "Английский, персидский",
        name_en: "English, Persian",
        langs: &["en", "fa"],
        size_mb: 30.1,
        embedded: false,
    },
    ModelPackSpec {
        id: "he",
        file_name: "he.tzf.gz",
        name_ru: "Иврит",
        name_en: "Hebrew",
        langs: &["he"],
        size_mb: 37.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "tr-az",
        file_name: "tr-az.tzf.gz",
        name_ru: "Турецкий, азербайджанский",
        name_en: "Turkish, Azerbaijani",
        langs: &["tr", "az"],
        size_mb: 31.3,
        embedded: false,
    },
    ModelPackSpec {
        id: "ku",
        file_name: "ku.tzf.gz",
        name_ru: "Курдский (курманджи, сорани)",
        name_en: "Kurdish (Kurmanji, Sorani)",
        langs: &["ku-Kurmanji", "ku-Sorani"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "hi-mr-ur",
        file_name: "hi-mr-ur.tzf.gz",
        name_ru: "Хинди, маратхи, урду",
        name_en: "Hindi, Marathi, Urdu",
        langs: &["hi", "hi-Deva", "mr", "mr-Deva", "ur"],
        size_mb: 31.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "gu-bn-pa-si-or-as",
        file_name: "gu-bn-pa-si-or-as.tzf.gz",
        name_ru: "Индийские (GU, BN, PA, SI, OR, AS)",
        name_en: "Indic (GU, BN, PA, SI, OR, AS)",
        langs: &["gu", "bn", "pa", "si", "or", "as"],
        size_mb: 38.3,
        embedded: false,
    },
    ModelPackSpec {
        id: "ta-te-kn-ml",
        file_name: "ta-te-kn-ml.tzf.gz",
        name_ru: "Дравидийские (TA, TE, KN, ML)",
        name_en: "Dravidian (TA, TE, KN, ML)",
        langs: &["ta", "te", "kn", "ml"],
        size_mb: 38.7,
        embedded: false,
    },
    ModelPackSpec {
        id: "bn",
        file_name: "bn.tzf.gz",
        name_ru: "Бенгальский",
        name_en: "Bengali",
        langs: &["bn"],
        size_mb: 35.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "kk-ky",
        file_name: "kk-ky.tzf.gz",
        name_ru: "Казахский, киргизский",
        name_en: "Kazakh, Kyrgyz",
        langs: &["kk", "ky"],
        size_mb: 37.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "uz",
        file_name: "uz.tzf.gz",
        name_ru: "Узбекский (латиница, кириллица)",
        name_en: "Uzbek (Latin, Cyrillic)",
        langs: &["uz-Latn", "uz-Latin-Russian", "uz-Cyrl"],
        size_mb: 34.2,
        embedded: false,
    },
    ModelPackSpec {
        id: "tg",
        file_name: "tg.tzf.gz",
        name_ru: "Таджикский",
        name_en: "Tajik",
        langs: &["tg"],
        size_mb: 36.7,
        embedded: false,
    },
    ModelPackSpec {
        id: "tk",
        file_name: "tk.tzf.gz",
        name_ru: "Туркменский",
        name_en: "Turkmen",
        langs: &["tk"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "tt-ba",
        file_name: "tt-ba.tzf.gz",
        name_ru: "Татарский, башкирский",
        name_en: "Tatar, Bashkir",
        langs: &["tt", "ba"],
        size_mb: 37.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "ka-hy",
        file_name: "ka-hy.tzf.gz",
        name_ru: "Грузинский, армянский",
        name_en: "Georgian, Armenian",
        langs: &["ka", "hy"],
        size_mb: 36.8,
        embedded: false,
    },
    ModelPackSpec {
        id: "mn",
        file_name: "mn.tzf.gz",
        name_ru: "Монгольский",
        name_en: "Mongolian",
        langs: &["mn"],
        size_mb: 36.7,
        embedded: false,
    },
    ModelPackSpec {
        id: "am",
        file_name: "am.tzf.gz",
        name_ru: "Амхарский",
        name_en: "Amharic",
        langs: &["am"],
        size_mb: 36.7,
        embedded: false,
    },
];

pub fn all_packs() -> &'static [ModelPackSpec] {
    MODEL_PACKS
}

pub fn find_pack(id: &str) -> Option<&'static ModelPackSpec> {
    MODEL_PACKS.iter().find(|p| p.id == id)
}

pub fn pack_download_urls(pack_id: &str) -> Option<[String; 2]> {
    let spec = find_pack(pack_id)?;
    Some([
        format!("{HF_MODELS_BASE}/{}", spec.file_name),
        format!("{GH_MODELS_BASE}/{}", spec.file_name),
    ])
}

pub fn pack_supports_lang(pack: &ModelPackSpec, lang: &str) -> Option<&'static str> {
    let lang = lang.trim();
    if lang.is_empty() {
        return None;
    }
    let same = |a: &str, b: &str| {
        a.len() == b.len()
            && a.bytes().zip(b.bytes()).all(|(a, b)| {
                a.eq_ignore_ascii_case(&b)
                    || (matches!(a, b'-' | b'_') && matches!(b, b'-' | b'_'))
            })
    };
    if let Some(exact) = pack.langs.iter().copied().find(|c| same(c, lang)) {
        return Some(exact);
    }
    let base = lang.split(['-', '_']).next().unwrap_or(lang);
    pack.langs
        .iter()
        .copied()
        .find(|c| same(c.split(['-', '_']).next().unwrap_or(c), base))
}

/// Подбирает лучший установленный пакет для указанного кода языка (с приоритетом `en-ru-uk`).
pub fn pack_for_lang(
    lang: &str,
    installed_pack_ids: &[String],
    preferred_pack_id: Option<&str>,
) -> Option<(&'static ModelPackSpec, &'static str)> {
    if let Some(pref_id) = preferred_pack_id
        && installed_pack_ids.iter().any(|id| id == pref_id)
        && let Some(pack) = find_pack(pref_id)
        && let Some(code) = pack_supports_lang(pack, lang)
    {
        return Some((pack, code));
    }
    if let Some(base) = find_pack(EMBEDDED_PACK_ID)
        && let Some(code) = pack_supports_lang(base, lang)
    {
        return Some((base, code));
    }
    for id in installed_pack_ids {
        if let Some(pack) = find_pack(id)
            && let Some(code) = pack_supports_lang(pack, lang)
        {
            return Some((pack, code));
        }
    }
    None
}

pub fn lang_badge(code: &str) -> String {
    let base = code.split(['-', '_']).next().unwrap_or(code);
    base.to_ascii_uppercase()
}

pub fn lang_display_ru(code: &str) -> &'static str {
    match code.to_ascii_lowercase().as_str() {
        "ru" => "Русский",
        "en" => "English",
        "uk" => "Українська",
        "be" => "Беларуская",
        "de" => "Deutsch",
        "fr" => "Français",
        "es" => "Español",
        "it" => "Italiano",
        "pt" => "Português",
        "pl" => "Polski",
        "cs" => "Čeština",
        "sk" => "Slovenčina",
        "bg" => "Български",
        "sr" => "Српски (кир.)",
        "sr_latn" | "sr-latn" => "Srpski (lat.)",
        "hr" => "Hrvatski",
        "bs" => "Bosanski",
        "sl" => "Slovenščina",
        "mk" => "Македонски",
        "nl" => "Nederlands",
        "sv" => "Svenska",
        "no-bokmål" | "no" => "Norsk (Bokmål)",
        "no-nynorsk" => "Norsk (Nynorsk)",
        "da" => "Dansk",
        "is" => "Íslenska",
        "af" => "Afrikaans",
        "hu" => "Magyar",
        "fi" => "Suomi",
        "et" => "Eesti",
        "ro" => "Română",
        "sq" => "Shqip",
        "el" => "Ελληνικά",
        "lt" => "Lietuvių",
        "lv" => "Latviešu",
        "zh-hans" | "zh" => "中文 (简体)",
        "zh-hant" => "中文 (繁體)",
        "ja" => "日本語",
        "ja-hira" => "日本語 (ひらがな)",
        "ja-kana" => "日本語 (カタカナ)",
        "ko" => "한국어",
        "vi" => "Tiếng Việt",
        "th" => "ไทย",
        "lo" => "ລາວ",
        "id" => "Indonesia",
        "ms" => "Melayu",
        "my" => "မြန်မာ",
        "km" => "ខ្មែរ",
        "yue" => "粵語",
        "ar" => "العربية (MSA)",
        "ar-eg" => "العربية (EG)",
        "ar-levantine" => "العربية (Lev)",
        "ar-gulf" => "العربية (Gulf)",
        "ar-iq" => "العربية (IQ)",
        "ar-ma" => "العربية (MA)",
        "ar-dz" => "العربية (DZ)",
        "ar-tn" => "العربية (TN)",
        "ar-ly" => "العربية (LY)",
        "ar-sd" => "العربية (SD)",
        "ar-ye" => "العربية (YE)",
        "ar-mr" => "العربية (MR)",
        "fa" => "فارسی",
        "he" => "עברית",
        "tr" => "Türkçe",
        "az" => "Azərbaycan",
        "ku-kurmanji" | "ku" => "Kurmancî",
        "ku-sorani" => "سۆرانی",
        "hi" => "हिन्दी",
        "hi-deva" => "हिन्दी (Deva)",
        "mr" => "मराठी",
        "mr-deva" => "मराठी (Deva)",
        "ur" => "اردو",
        "gu" => "ગુજરાતી",
        "bn" => "বাংলা",
        "pa" => "ਪੰਜਾਬੀ",
        "si" => "සිංහල",
        "or" => "ଓଡ଼ିଆ",
        "as" => "অসমীয়া",
        "ta" => "தமிழ்",
        "te" => "తెలుగు",
        "kn" => "ಕನ್ನಡ",
        "ml" => "മലയാളം",
        "kk" => "Қазақша",
        "ky" => "Кыргызча",
        "uz-latn" | "uz" => "Oʻzbek (Lat)",
        "uz-latin-russian" => "Oʻzbek (Lat+RU)",
        "uz-cyrl" => "Ўзбек (кир.)",
        "tg" => "Тоҷикӣ",
        "tk" => "Türkmençe",
        "tt" => "Татарча",
        "ba" => "Башҡортса",
        "ka" => "ქართული",
        "hy" => "Հայերեն",
        "mn" => "Монгол",
        "am" => "አማርኛ",
        _ => "Language",
    }
}

pub fn lang_label_with_code(code: &str) -> String {
    let name = lang_display_ru(code);
    if name == "Language" {
        code.to_string()
    } else {
        format!("{name} ({code})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_unique_ids_and_all_embedded_defaults() {
        let mut ids = HashSet::new();
        for p in all_packs() {
            assert!(ids.insert(p.id), "duplicate pack id: {}", p.id);
            assert!(p.file_name.ends_with(".tzf.gz"));
            assert!(!p.langs.is_empty());
            assert!(!p.name_ru.is_empty());
            assert!(!p.name_en.is_empty());
        }
        assert!(find_pack(EMBEDDED_PACK_ID).unwrap().embedded);
        assert_eq!(all_packs().len(), 38);
    }

    #[test]
    fn resolves_pack_and_variant_for_lang() {
        let installed = vec!["en-ru-uk".to_string(), "fr-de".to_string(), "uz".to_string()];
        let (p, c) = pack_for_lang("ru", &installed, None).unwrap();
        assert_eq!(p.id, "en-ru-uk");
        assert_eq!(c, "ru");

        let (p, c) = pack_for_lang("de", &installed, Some("en-ru-uk")).unwrap();
        assert_eq!(p.id, "fr-de");
        assert_eq!(c, "de");

        let (p, c) = pack_for_lang("uz", &installed, None).unwrap();
        assert_eq!(p.id, "uz");
        assert_eq!(c, "uz-Latn");

        let (p, c) = pack_for_lang("UZ_cyrl", &installed, None).unwrap();
        assert_eq!(p.id, "uz");
        assert_eq!(c, "uz-Cyrl");

        assert!(pack_for_lang("ja", &installed, None).is_none());
    }
}
