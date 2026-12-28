use std::sync::Arc;

use tinyasr::lid::Model as LidModel;

/// Максимальный объём аудио (20 сек при 16 кГц = 1.28 МБ), удерживаемый для перепроигрывания при смене языка.
pub const MAX_LID_SAMPLES: usize = 20 * tinyasr::SAMPLE_RATE as usize;

/// Калиброванные пороги уверенности `tinylid` из `dkaraush/tinyasr/web/index.html`.
const LID_CHECKPOINTS: [(usize, f32); 5] = [
    (16_000, 0.85),
    (32_000, 0.75),
    (80_000, 0.60),
    (160_000, 0.60),
    (320_000, 0.60),
];

/// Порог уверенности при завершении короткой фразы.
pub const LID_FINISH_THRESHOLD: f32 = 0.40;

#[derive(Clone)]
pub struct LanguageDetector {
    model: Arc<LidModel>,
}

impl LanguageDetector {
    pub fn load(lid_bytes: &[u8], vad_bytes: &[u8], threads: usize) -> Result<Self, String> {
        let mut model =
            LidModel::from_bytes(lid_bytes).map_err(|e| format!("Ошибка загрузки tinylid: {e}"))?;
        model
            .set_vad(vad_bytes)
            .map_err(|e| format!("Ошибка привязки Silero VAD к tinylid: {e}"))?;
        model.set_threads(threads);
        Ok(Self {
            model: Arc::new(model),
        })
    }

    pub fn detect(&self, pcm_16k: &[f32], candidates: &[&str]) -> Option<(String, f32)> {
        if pcm_16k.is_empty() || candidates.is_empty() {
            return None;
        }
        self.model.detect(pcm_16k, candidates)
    }

    pub fn model(&self) -> &Arc<LidModel> {
        &self.model
    }
}

/// Прогрессивный трекер автоопределения языка во время живой диктовки.
pub struct AutoLidTracker {
    audio: Vec<f32>,
    voiced_samples: usize,
    next_checkpoint: usize,
    locked: bool,
    current_lang: String,
    candidates: Vec<String>,
}

impl AutoLidTracker {
    pub fn new(initial_lang: String, candidates: Vec<String>) -> Self {
        Self {
            audio: Vec::with_capacity(32_000),
            voiced_samples: 0,
            next_checkpoint: 0,
            locked: candidates.len() <= 1,
            current_lang: initial_lang,
            candidates,
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn current_lang(&self) -> &str {
        &self.current_lang
    }

    /// Накапливает аудио (до 20 с) и на калиброванных чекпоинтах вызывает `tinylid`.
    /// Возвращает `Some((new_lang, confidence, replay_pcm))`, если язык нужно переключить.
    pub fn push_and_check(
        &mut self,
        detector: &LanguageDetector,
        samples: &[f32],
    ) -> Option<(String, f32, Vec<f32>)> {
        if self.locked || samples.is_empty() {
            return None;
        }
        let room = MAX_LID_SAMPLES.saturating_sub(self.audio.len());
        let take = if room > 0 {
            let n = samples.len().min(room);
            self.audio.extend_from_slice(&samples[..n]);
            let rms = {
                let sum_sq: f32 = samples[..n].iter().map(|s| s * s).sum();
                (sum_sq / n as f32).sqrt()
            };
            // Тишина в начале фразы не должна тратить ранние чекпоинты tinylid.
            if rms > 0.008 {
                self.voiced_samples = self.voiced_samples.saturating_add(n);
            } else {
                self.voiced_samples = self.voiced_samples.saturating_add(n / 8);
            }
            n
        } else {
            0
        };

        let mut switch = None;
        while self.next_checkpoint < LID_CHECKPOINTS.len() {
            let (at_samples, threshold) = LID_CHECKPOINTS[self.next_checkpoint];
            if self.voiced_samples < at_samples {
                break;
            }
            self.next_checkpoint += 1;
            let cand_refs: Vec<&str> = self.candidates.iter().map(|s| s.as_str()).collect();
            if let Some((lang, prob)) = detector.detect(&self.audio, &cand_refs)
                && prob >= threshold
            {
                let same = same_lang(&lang, &self.current_lang);
                self.current_lang = lang.clone();
                self.locked = true;
                let mut replay = if same {
                    Vec::new()
                } else {
                    self.audio.clone()
                };
                if !same && take < samples.len() {
                    replay.extend_from_slice(&samples[take..]);
                }
                self.release_buffer();
                if !same {
                    switch = Some((lang, prob, replay));
                }
                break;
            }
        }
        if self.audio.len() >= MAX_LID_SAMPLES && !self.locked {
            self.locked = true;
            self.release_buffer();
        }
        switch
    }

    /// Финальная проверка на короткой фразе при завершении диктовки.
    pub fn finish_check(
        &mut self,
        detector: &LanguageDetector,
    ) -> Option<(String, f32, Vec<f32>)> {
        if self.locked || self.audio.len() < 8_000 {
            self.release_buffer();
            return None;
        }
        let cand_refs: Vec<&str> = self.candidates.iter().map(|s| s.as_str()).collect();
        let detected = detector.detect(&self.audio, &cand_refs);
        let replay = std::mem::take(&mut self.audio);
        self.locked = true;
        if let Some((lang, prob)) = detected
            && prob >= LID_FINISH_THRESHOLD
            && !same_lang(&lang, &self.current_lang)
        {
            self.current_lang = lang.clone();
            return Some((lang, prob, replay));
        }
        None
    }

    pub fn release_buffer(&mut self) {
        self.audio.clear();
        self.audio.shrink_to_fit();
    }
}

pub fn same_lang(a: &str, b: &str) -> bool {
    let a = a.trim();
    let b = b.trim();
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    let ab = a.split(['-', '_']).next().unwrap_or(a);
    let bb = b.split(['-', '_']).next().unwrap_or(b);
    ab.eq_ignore_ascii_case(bb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_lang_handles_variants_and_case() {
        assert!(same_lang("ru", "RU"));
        assert!(same_lang("uz", "uz-Latn"));
        assert!(same_lang("uz-Cyrl", "uz_cyrl"));
        assert!(!same_lang("ru", "en"));
    }

    #[test]
    fn tracker_locks_when_single_candidate() {
        let tracker = AutoLidTracker::new("ru".into(), vec!["ru".into()]);
        assert!(tracker.is_locked());
        assert_eq!(tracker.current_lang(), "ru");
    }
}
