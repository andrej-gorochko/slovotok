use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::formats::{FormatOptions, TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;
use symphonia_opus::OpusDecoder;
use tinyasr::{Transcription, Word};

use super::catalog::{EMBEDDED_PACK_ID, pack_for_lang};
use super::engine::AsrEngine;
use super::formatting::append_words;
use super::model_manager::{installed_languages, installed_pack_ids};
use super::postprocess::apply_replacements;
use crate::audio::resample::Resampler16k;
use crate::storage::config::LanguagePreference;
use crate::storage::dictionary::DictionaryConfig;

const LID_PROBE_SAMPLES: usize = 30 * tinyasr::SAMPLE_RATE as usize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTranscriptionResult {
    pub text: String,
    pub srt: String,
    pub language: String,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn transcribe(
    engine: &AsrEngine,
    path: &Path,
    language_pref: &LanguagePreference,
    active_pack_id: &str,
    auto_detect_all_packs: bool,
    enable_paragraphing: bool,
    dict: &DictionaryConfig,
    cancel: &AtomicBool,
    progress: impl Fn(u32),
) -> Result<Option<FileTranscriptionResult>, String> {
    if cancel.load(Ordering::Acquire) {
        return Ok(None);
    }

    let file = File::open(path).map_err(|error| format!("Не удалось открыть файл: {error}"))?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&hint, stream, FormatOptions::default(), Default::default())
        .map_err(|error| format!("Аудиофайл не поддерживается или повреждён: {error}"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("В файле нет аудиодорожки.")?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or("Не удалось определить аудиокодек.")?;
    let track_id = track.id;
    let start = track.start_ts.get();
    let duration = track
        .duration
        .map(|duration| duration.get())
        .filter(|&value| value > 0);
    let mut codecs = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
    let mut decoder = codecs
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|error| format!("Аудиокодек не поддерживается: {error}"))?;

    let installed = installed_pack_ids(engine.models_dir());
    let bias_phrases = dict.effective_bias_phrases();
    let bias_refs: Vec<&str> = bias_phrases.iter().map(|s| s.as_str()).collect();

    // Подготавливаем либо фиксированный язык сразу, либо буфер первых 30 с для tinylid.
    let fixed_target = language_pref.fixed_lang().map(|lang| {
        let (pack, code) = pack_for_lang(lang, &installed, Some(active_pack_id))
            .unwrap_or_else(|| {
                (
                    super::catalog::find_pack(EMBEDDED_PACK_ID).unwrap(),
                    "ru",
                )
            });
        (pack.id.to_string(), code.to_string())
    });

    let mut all_words: Vec<Word> = Vec::new();
    let mut probe_pcm: Vec<f32> = Vec::new();

    // Сценарий без повторного открытия файла: буферизуем максимум первые 30 с при Auto,
    // определяем язык и затем прогоняем префикс + поток остатка через Transcription.
    let mut chosen_lang = String::new();
    let mut chosen_pack = String::new();
    let mut resolved = false;

    if let Some((pack_id, lang_code)) = fixed_target {
        chosen_pack = pack_id;
        chosen_lang = lang_code;
        resolved = true;
    }

    let mut filter: Option<(u32, Resampler16k)> = None;
    let mut samples = Vec::new();
    let mut next_notice = Instant::now();

    // Декодируем поток. Когда язык известен, сразу отдаём в Transcription через замыкание;
    // когда Auto — сначала копим <= 30 с.
    if resolved {
        let models = engine.models_for_pack(&chosen_pack, enable_paragraphing)?;
        let mut tr = Transcription::new(&models, &chosen_lang, tinyasr::DEFAULT_BEAM)?;
        if !bias_refs.is_empty() {
            tr.set_context_phrases(&bias_refs, dict.context_score);
        }
        decode_packets(
            &mut *format,
            &mut *decoder,
            track_id,
            start,
            duration,
            &mut filter,
            &mut samples,
            cancel,
            &mut next_notice,
            &progress,
            |pcm| {
                tr.push(pcm);
                for words in &mut tr {
                    all_words.extend(words);
                }
            },
        )?;
        if cancel.load(Ordering::Acquire) {
            return Ok(None);
        }
        if let Some((_, mut resampler)) = filter.take() {
            tr.push(&resampler.finish());
        }
        tr.finish();
        for words in &mut tr {
            all_words.extend(words);
        }
    } else {
        // Сначала собираем до 30 секунд аудио, определяем язык и отдаём поток в Transcription.
        let mut eof = false;
        let mut tail_pcm = Vec::new();
        while probe_pcm.len() < LID_PROBE_SAMPLES {
            if cancel.load(Ordering::Acquire) {
                return Ok(None);
            }
            let Some(packet) = format
                .next_packet()
                .map_err(|e| format!("Ошибка чтения аудиофайла: {e}"))?
            else {
                eof = true;
                break;
            };
            if packet.track_id != track_id {
                continue;
            }
            let decoded = match decoder.decode(&packet) {
                Ok(audio) => audio,
                Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
                Err(e) => return Err(format!("Ошибка декодирования аудиофайла: {e}")),
            };
            let rate = decoded.spec().rate();
            let channels = decoded.spec().channels().count();
            if !(1..=32).contains(&channels) || !(8_000..=384_000).contains(&rate) {
                return Err("Поддерживаются 1–32 канала с частотой от 8 до 384 кГц.".into());
            }
            if filter.as_ref().is_some_and(|(prev, _)| *prev != rate)
                && let Some((_, mut prev)) = filter.take()
            {
                let flushed = prev.finish();
                if probe_pcm.len() < LID_PROBE_SAMPLES {
                    probe_pcm.extend_from_slice(&flushed);
                } else {
                    tail_pcm.extend_from_slice(&flushed);
                }
            }
            let (_, resampler) = filter.get_or_insert_with(|| (rate, Resampler16k::new(rate)));
            samples.clear();
            decoded.copy_to_vec_interleaved(&mut samples);
            for s in &mut samples {
                if !s.is_finite() {
                    *s = 0.0;
                }
            }
            for chunk in samples.chunks((rate as usize / 25) * channels) {
                let (pcm, _) = resampler.push(chunk, channels);
                if probe_pcm.len() < LID_PROBE_SAMPLES {
                    probe_pcm.extend_from_slice(&pcm);
                } else {
                    tail_pcm.extend_from_slice(&pcm);
                }
            }
            if next_notice <= Instant::now()
                && let Some(dur) = duration
            {
                let processed = packet.pts.get().saturating_sub(start).max(0) as u64;
                let position = processed.saturating_add(packet.dur.get()).min(dur);
                progress((position.saturating_mul(95) / dur) as u32);
                next_notice = Instant::now() + Duration::from_millis(180);
            }
        }
        if eof && let Some((_, mut resampler)) = filter.take() {
            probe_pcm.extend_from_slice(&resampler.finish());
        }

        // Выбираем кандидатов для tinylid.
        let candidates: Vec<(String, String)> = if auto_detect_all_packs {
            installed_languages(engine.models_dir())
        } else {
            super::catalog::find_pack(active_pack_id)
                .map(|p| {
                    p.langs
                        .iter()
                        .map(|&l| (p.id.to_string(), l.to_string()))
                        .collect()
                })
                .unwrap_or_else(|| installed_languages(engine.models_dir()))
        };
        let cand_refs: Vec<&str> = candidates.iter().map(|(_, l)| l.as_str()).collect();
        let detected = engine.lid().detect(&probe_pcm, &cand_refs);
        let (pack_id, lang_code) = if let Some((lang, _prob)) = detected {
            pack_for_lang(&lang, &installed, Some(active_pack_id))
                .map(|(p, c)| (p.id.to_string(), c.to_string()))
                .unwrap_or_else(|| (EMBEDDED_PACK_ID.to_string(), "ru".to_string()))
        } else {
            (EMBEDDED_PACK_ID.to_string(), "ru".to_string())
        };
        chosen_pack = pack_id;
        chosen_lang = lang_code;

        let models = engine.models_for_pack(&chosen_pack, enable_paragraphing)?;
        let mut tr = Transcription::new(&models, &chosen_lang, tinyasr::DEFAULT_BEAM)?;
        if !bias_refs.is_empty() {
            tr.set_context_phrases(&bias_refs, dict.context_score);
        }

        if !probe_pcm.is_empty() {
            tr.push(&probe_pcm);
            probe_pcm.clear();
            probe_pcm.shrink_to_fit();
            for words in &mut tr {
                all_words.extend(words);
            }
        }
        if !tail_pcm.is_empty() {
            tr.push(&tail_pcm);
            tail_pcm.clear();
            for words in &mut tr {
                all_words.extend(words);
            }
        }

        if !eof {
            decode_packets(
                &mut *format,
                &mut *decoder,
                track_id,
                start,
                duration,
                &mut filter,
                &mut samples,
                cancel,
                &mut next_notice,
                &progress,
                |pcm| {
                    tr.push(pcm);
                    for words in &mut tr {
                        all_words.extend(words);
                    }
                },
            )?;
            if cancel.load(Ordering::Acquire) {
                return Ok(None);
            }
            if let Some((_, mut resampler)) = filter.take() {
                tr.push(&resampler.finish());
            }
        }
        tr.finish();
        for words in &mut tr {
            all_words.extend(words);
        }
    }

    let mut raw_text = String::new();
    let mut has_any = false;
    append_words(&mut raw_text, &mut has_any, &all_words);
    let text = apply_replacements(raw_text.trim(), &dict.replacements);
    let srt = format_srt(&all_words, &dict.replacements);
    progress(100);

    Ok(Some(FileTranscriptionResult {
        text,
        srt,
        language: chosen_lang,
    }))
}

#[allow(clippy::too_many_arguments)]
fn decode_packets(
    format: &mut dyn symphonia::core::formats::FormatReader,
    decoder: &mut dyn symphonia::core::codecs::audio::AudioDecoder,
    track_id: u32,
    start: i64,
    duration: Option<u64>,
    filter: &mut Option<(u32, Resampler16k)>,
    samples: &mut Vec<f32>,
    cancel: &AtomicBool,
    next_notice: &mut Instant,
    progress: &impl Fn(u32),
    mut on_pcm: impl FnMut(&[f32]),
) -> Result<(), String> {
    while let Some(packet) = format
        .next_packet()
        .map_err(|e| format!("Ошибка чтения аудиофайла: {e}"))?
    {
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        if packet.track_id != track_id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(audio) => audio,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("Ошибка декодирования аудиофайла: {e}")),
        };
        let rate = audio.spec().rate();
        let channels = audio.spec().channels().count();
        if !(1..=32).contains(&channels) || !(8_000..=384_000).contains(&rate) {
            return Err("Поддерживаются 1–32 канала с частотой от 8 до 384 кГц.".into());
        }
        if filter.as_ref().is_some_and(|(prev, _)| *prev != rate)
            && let Some((_, mut prev)) = filter.take()
        {
            on_pcm(&prev.finish());
        }
        let (_, resampler) = filter.get_or_insert_with(|| (rate, Resampler16k::new(rate)));
        samples.clear();
        audio.copy_to_vec_interleaved(samples);
        for s in samples.iter_mut() {
            if !s.is_finite() {
                *s = 0.0;
            }
        }
        for chunk in samples.chunks((rate as usize / 25) * channels) {
            if cancel.load(Ordering::Acquire) {
                return Ok(());
            }
            let (pcm, _) = resampler.push(chunk, channels);
            on_pcm(&pcm);
        }
        if *next_notice <= Instant::now()
            && let Some(dur) = duration
        {
            let processed = packet.pts.get().saturating_sub(start).max(0) as u64;
            let position = processed.saturating_add(packet.dur.get()).min(dur);
            progress((position.saturating_mul(99) / dur) as u32);
            *next_notice = Instant::now() + Duration::from_millis(180);
        }
    }
    Ok(())
}

/// Форматирует список слов `tinyasr` в стандартные субтитры SubRip (`.srt`).
pub fn format_srt(
    words: &[Word],
    rules: &[crate::storage::dictionary::ReplacementRule],
) -> String {
    if words.is_empty() {
        return String::new();
    }
    let mut cues: Vec<(f32, f32, String)> = Vec::new();
    let mut chunk: Vec<&Word> = Vec::new();

    let flush = |chunk: &mut Vec<&Word>, cues: &mut Vec<(f32, f32, String)>| {
        if chunk.is_empty() {
            return;
        }
        let start = chunk.first().unwrap().start.max(0.0);
        let end = chunk.last().unwrap().end.max(start + 0.4);
        let mut text = String::new();
        let mut has_any = false;
        for w in chunk.iter() {
            if has_any && !w.join {
                text.push(' ');
            }
            text.push_str(&w.text);
            has_any = true;
        }
        let clean = apply_replacements(text.trim(), rules);
        if !clean.is_empty() {
            cues.push((start, end, clean));
        }
        chunk.clear();
    };

    for w in words {
        if w.text.trim().is_empty() {
            continue;
        }
        let starts_para = w.text.starts_with('\n');
        if starts_para && !chunk.is_empty() {
            flush(&mut chunk, &mut cues);
        }
        chunk.push(w);
        let ends_sentence = w.text.ends_with(['.', '!', '?', '。', '？', '！', '।', '۔']);
        if chunk.len() >= 12 || (ends_sentence && chunk.len() >= 4) {
            flush(&mut chunk, &mut cues);
        }
    }
    flush(&mut chunk, &mut cues);

    let mut out = String::new();
    for (idx, (start, end, text)) in cues.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n",
            idx + 1,
            format_srt_time(*start),
            format_srt_time(*end),
            text
        ));
    }
    out
}

fn format_srt_time(seconds: f32) -> String {
    let total_ms = (seconds.max(0.0) * 1000.0).round() as u64;
    let h = total_ms / 3_600_000;
    let m = (total_ms / 60_000) % 60;
    let s = (total_ms / 1_000) % 60;
    let ms = total_ms % 1_000;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::dictionary::ReplacementRule;

    fn w(text: &str, start: f32, end: f32, join: bool) -> Word {
        Word {
            text: text.into(),
            start,
            end,
            join,
        }
    }

    #[test]
    fn formats_srt_cues_with_timestamps_and_replacements() {
        let words = vec![
            w("Привет,", 0.0, 0.4, false),
            w("это", 0.5, 0.8, false),
            w("тест", 0.9, 1.3, false),
            w("аср.", 1.4, 2.0, false),
            w("Вторая", 2.5, 3.0, false),
            w("строка.", 3.1, 3.6, false),
        ];
        let rules = vec![ReplacementRule {
            from: "аср".into(),
            to: "TinyASR".into(),
            case_sensitive: false,
        }];
        let srt = format_srt(&words, &rules);
        assert!(srt.contains("1\n00:00:00,000 --> 00:00:02,000\nПривет, это тест TinyASR.\n"));
        assert!(srt.contains("2\n00:00:02,500 --> 00:00:03,600\nВторая строка.\n"));
    }
}
