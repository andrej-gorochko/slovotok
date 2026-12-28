use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::storage::paths;

pub const MAX_HOTWORDS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacementRule {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub case_sensitive: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DictionaryConfig {
    pub context_enabled: bool,
    pub context_score: f32,
    pub hotwords: Vec<String>,
    pub replacements: Vec<ReplacementRule>,
}

impl Default for DictionaryConfig {
    fn default() -> Self {
        Self {
            context_enabled: true,
            context_score: 1.3,
            hotwords: Vec::new(),
            replacements: Vec::new(),
        }
    }
}

impl DictionaryConfig {
    pub fn sanitized(mut self) -> Self {
        if !self.context_score.is_finite() {
            self.context_score = 1.3;
        }
        self.context_score = self.context_score.clamp(0.5, 2.5);
        self.hotwords = self
            .hotwords
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        self.replacements = self
            .replacements
            .into_iter()
            .map(|mut r| {
                r.from = r.from.trim().to_string();
                r.to = r.to.trim().to_string();
                r
            })
            .filter(|r| !r.from.is_empty() && !r.to.is_empty())
            .collect();
        self
    }

    pub fn load_default_location() -> Self {
        match paths::dictionary_file_path() {
            Ok(path) => Self::load_from(&path),
            Err(_) => Self::default(),
        }
    }

    pub fn save_default_location(&self) -> io::Result<()> {
        let path = paths::dictionary_file_path()?;
        self.save_to(&path)
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&raw)
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let sanitized = self.clone().sanitized();
        let json = serde_json::to_vec_pretty(&sanitized)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        paths::atomic_write(path, &json)
    }

    /// Возвращает до 32 уникальных фраз для `tinyasr::Session::set_context_phrases`.
    /// Приоритет отдаётся `hotwords`, затем целевым словам `replacements.to`.
    pub fn effective_bias_phrases(&self) -> Vec<String> {
        if !self.context_enabled {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for raw in self
            .hotwords
            .iter()
            .chain(self.replacements.iter().map(|r| &r.to))
        {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_lowercase();
            if seen.insert(key) {
                out.push(trimmed.to_string());
                if out.len() >= MAX_HOTWORDS {
                    break;
                }
            }
        }
        out
    }

    pub fn hotwords_to_lines(&self) -> String {
        self.hotwords.join("\r\n")
    }

    pub fn replacements_to_lines(&self) -> String {
        self.replacements
            .iter()
            .map(|r| {
                if r.case_sensitive {
                    format!("[=] {} => {}", r.from, r.to)
                } else {
                    format!("{} => {}", r.from, r.to)
                }
            })
            .collect::<Vec<_>>()
            .join("\r\n")
    }
}

pub fn parse_hotwords_lines(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if seen.insert(trimmed.to_lowercase()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub fn parse_replacements_lines(text: &str) -> Vec<ReplacementRule> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let case_sensitive = if let Some(rest) = trimmed.strip_prefix("[=]") {
            trimmed = rest.trim();
            true
        } else {
            false
        };
        let split = trimmed
            .split_once("=>")
            .or_else(|| trimmed.split_once("->"));
        if let Some((from, to)) = split {
            let from = from.trim();
            let to = to.trim();
            if !from.is_empty() && !to.is_empty() {
                out.push(ReplacementRule {
                    from: from.to_string(),
                    to: to.to_string(),
                    case_sensitive,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hotwords_and_replacements_cleanly() {
        let hot = parse_hotwords_lines("# comment\nTinyASR\n  Zipformer  \ntinyasr\n\nСловоток\r\n");
        assert_eq!(hot, vec!["TinyASR", "Zipformer", "Словоток"]);

        let repl = parse_replacements_lines(
            "# rules\nтиньиаср => TinyASR\n[=] api -> API\ninvalid line\n  => empty\n",
        );
        assert_eq!(repl.len(), 2);
        assert_eq!(repl[0].from, "тиньиаср");
        assert_eq!(repl[0].to, "TinyASR");
        assert!(!repl[0].case_sensitive);
        assert_eq!(repl[1].from, "api");
        assert_eq!(repl[1].to, "API");
        assert!(repl[1].case_sensitive);
    }

    #[test]
    fn effective_bias_respects_flag_priority_and_limit() {
        let mut dict = DictionaryConfig {
            hotwords: (0..40).map(|i| format!("term_{i}")).collect(),
            replacements: vec![ReplacementRule {
                from: "foo".into(),
                to: "bar".into(),
                case_sensitive: false,
            }],
            ..Default::default()
        };
        assert_eq!(dict.effective_bias_phrases().len(), MAX_HOTWORDS);
        dict.context_enabled = false;
        assert!(dict.effective_bias_phrases().is_empty());
    }
}
