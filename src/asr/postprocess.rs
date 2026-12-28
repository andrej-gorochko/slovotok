use crate::storage::dictionary::ReplacementRule;

struct CompiledRule {
    from_chars: Vec<char>,
    to: String,
    case_sensitive: bool,
}

fn match_char(src: char, pat: char, case_sensitive: bool) -> bool {
    if case_sensitive {
        src == pat
    } else {
        src.to_lowercase().eq(pat.to_lowercase())
    }
}

fn is_word_boundary(chars: &[char], idx: usize) -> bool {
    chars.get(idx).is_none_or(|c| !c.is_alphanumeric())
}

fn maybe_capitalize_like(source_first: char, replacement: &str) -> String {
    if !source_first.is_uppercase() {
        return replacement.to_string();
    }
    let mut chars = replacement.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if first.is_lowercase() {
        let mut out = String::with_capacity(replacement.len() + 2);
        for c in first.to_uppercase() {
            out.push(c);
        }
        out.push_str(chars.as_str());
        out
    } else {
        replacement.to_string()
    }
}

/// Применяет детерминированные пользовательские замены с проверкой границ Unicode-слов.
/// Работает по вектору `char`, поэтому не зависит от смещений байт при `to_lowercase()`.
pub fn apply_replacements(text: &str, rules: &[ReplacementRule]) -> String {
    if text.is_empty() || rules.is_empty() {
        return text.to_string();
    }
    let mut compiled: Vec<CompiledRule> = rules
        .iter()
        .filter(|r| !r.from.trim().is_empty() && !r.to.is_empty())
        .map(|r| CompiledRule {
            from_chars: r.from.trim().chars().collect(),
            to: r.to.clone(),
            case_sensitive: r.case_sensitive,
        })
        .collect();
    if compiled.is_empty() {
        return text.to_string();
    }
    // Сначала более длинные фразы, чтобы многословные замены срабатывали раньше коротких.
    compiled.sort_by_key(|r| std::cmp::Reverse(r.from_chars.len()));

    let src: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < src.len() {
        let left_ok = i == 0 || is_word_boundary(&src, i - 1);
        let mut matched = false;
        if left_ok {
            for rule in &compiled {
                let len = rule.from_chars.len();
                if i + len > src.len() {
                    continue;
                }
                if !is_word_boundary(&src, i + len) {
                    continue;
                }
                let ok = src[i..i + len]
                    .iter()
                    .zip(rule.from_chars.iter())
                    .all(|(&s, &p)| match_char(s, p, rule.case_sensitive));
                if ok {
                    if rule.case_sensitive {
                        out.push_str(&rule.to);
                    } else {
                        out.push_str(&maybe_capitalize_like(src[i], &rule.to));
                    }
                    i += len;
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            out.push(src[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(from: &str, to: &str, case_sensitive: bool) -> ReplacementRule {
        ReplacementRule {
            from: from.into(),
            to: to.into(),
            case_sensitive,
        }
    }

    #[test]
    fn replaces_whole_words_preserving_punctuation_and_substrings() {
        let rules = vec![
            r("едекс", "Yodesk", false),
            r("тиньи аср", "TinyASR", false),
            r("аср", "ASR", false),
        ];
        assert_eq!(
            apply_replacements("Привет, едекс! И тиньи аср тоже, не медекс.", &rules),
            "Привет, Yodesk! И TinyASR тоже, не медекс."
        );
    }

    #[test]
    fn respects_case_sensitivity_and_sentence_capitalization() {
        let rules = vec![
            r("привет", "здравствуйте", false),
            r("api", "API", true),
        ];
        assert_eq!(
            apply_replacements("Привет, api и API и Api.", &rules),
            "Здравствуйте, API и API и Api."
        );
    }

    #[test]
    fn handles_empty_and_multibyte_unicode_safely() {
        let rules = vec![r("İstanbul", "Istanbul", false)];
        assert_eq!(apply_replacements("", &rules), "");
        assert_eq!(apply_replacements("Hello world", &[]), "Hello world");
        assert_eq!(apply_replacements("В İstanbul тепло.", &rules), "В Istanbul тепло.");
    }
}
