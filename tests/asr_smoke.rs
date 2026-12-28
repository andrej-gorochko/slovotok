use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::unbounded;
use slovotok::asr::catalog::EMBEDDED_PACK_ID;
use slovotok::asr::engine::AsrEngine;
use slovotok::asr::formatting::format_transcript;
use slovotok::asr::worker::{AsrCommand, AsrUiEvent, AsrWorkerHandle};
use slovotok::storage::config::LanguagePreference;
use slovotok::storage::dictionary::DictionaryConfig;
use slovotok::storage::recordings::{Recording, RecordingWriter};
use tinyasr::{Event, Options, Session, Transcription};

#[test]
fn embedded_v10_models_tinylid_tinypar_and_context_load_cleanly() {
    let engine = AsrEngine::load_embedded().expect("embedded tinyasr v10 models should load");
    let langs = engine.models().langs();
    assert!(langs.contains(&"ru"));
    assert!(langs.contains(&"en"));
    assert!(langs.contains(&"uk"));

    // tinylid smoke
    let silence = vec![0.0_f32; 24_000];
    let _ = engine.lid().detect(&silence, &["ru", "en", "uk"]);

    // Session v10 with context biasing
    let mut session = Session::new(
        engine.models(),
        "ru",
        Options {
            clock: None,
            decode_rtf: 0.1,
            beam: tinyasr::DEFAULT_BEAM,
            low_cpu: false,
        },
    )
    .expect("session ru");
    session.set_context_phrases(&["Словоток", "TinyASR", "Zipformer"], 1.3);

    let mut committed = Vec::new();
    for ev in session.push(&silence).into_iter().chain(session.finish()) {
        match ev {
            Event::Commit(words) => committed.extend(words),
            Event::Replace(words) => committed = words,
            _ => {}
        }
    }
    let text = format_transcript(&committed, &[], &[]);
    assert!(text.trim().is_empty());

    // Chunked full-context Transcription v10
    let mut tr = Transcription::new(engine.models(), "en", tinyasr::DEFAULT_BEAM)
        .expect("transcription en");
    tr.set_context_phrases(&["TinyASR", "Slovotok"], 1.3);
    tr.push(&silence);
    tr.finish();
    let tr_words: Vec<_> = tr.flatten().collect();
    assert!(tr_words.is_empty());
}

fn write_silence_wav(path: &Path, channels: u16, sample_rate: u32, seconds: u32) {
    let mut wav = hound::WavWriter::create(
        path,
        hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    let total_samples = sample_rate as usize * channels as usize * seconds as usize;
    for _ in 0..total_samples {
        wav.write_sample(0_i16).unwrap();
    }
    wav.finalize().unwrap();
}

#[test]
fn import_handles_stereo_wav_cancel_and_invalid_file() {
    let dir = std::env::temp_dir().join(format!("slovotok-import-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let valid = dir.join("тишина.wav");
    let invalid = dir.join("повреждённый.wav");
    write_silence_wav(&valid, 2, 44_100, 1);
    std::fs::write(&invalid, b"not a WAV").unwrap();
    let checksum_input = std::fs::read(&valid).unwrap();

    let engine = AsrEngine::load_embedded().expect("load model");
    let (tx, rx) = unbounded();
    let worker = AsrWorkerHandle::spawn(
        engine,
        EMBEDDED_PACK_ID.to_string(),
        true,
        true,
        DictionaryConfig::default(),
        Box::new(move |event| {
            let _ = tx.send(event);
        }),
    );
    let import = |path, language, cancelled| {
        worker.send(AsrCommand::TranscribeFile {
            path,
            language,
            cancel: Arc::new(AtomicBool::new(cancelled)),
        });
        loop {
            if let AsrUiEvent::FileFinished(result) =
                rx.recv_timeout(Duration::from_secs(30)).unwrap()
            {
                break result;
            }
        }
    };
    let ok = import(valid.clone(), LanguagePreference::Fixed("ru".into()), false)
        .unwrap()
        .unwrap();
    assert_eq!(ok.text, "");
    assert_eq!(ok.srt, "");
    let ok_auto = import(valid.clone(), LanguagePreference::Auto, false)
        .unwrap()
        .unwrap();
    assert_eq!(ok_auto.text, "");
    assert_eq!(
        import(valid.clone(), LanguagePreference::Fixed("ru".into()), true).unwrap(),
        None
    );
    assert!(import(invalid.clone(), LanguagePreference::Fixed("ru".into()), false).is_err());
    assert_eq!(std::fs::read(&valid).unwrap(), checksum_input);

    drop(worker);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn concurrent_file_import_and_dictation_do_not_block_each_other() {
    let dir =
        std::env::temp_dir().join(format!("slovotok-concurrent-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();

    let long_wav = dir.join("long.wav");
    let short_wav = dir.join("short.wav");
    write_silence_wav(&long_wav, 1, 44_100, 45);
    write_silence_wav(&short_wav, 1, 44_100, 1);

    let engine = AsrEngine::load_embedded().expect("load model");
    let (tx, rx) = unbounded();
    let worker = AsrWorkerHandle::spawn(
        engine,
        EMBEDDED_PACK_ID.to_string(),
        true,
        true,
        DictionaryConfig::default(),
        Box::new(move |event| {
            let _ = tx.send(event);
        }),
    );

    let cancel_first = Arc::new(AtomicBool::new(false));
    worker.send(AsrCommand::TranscribeFile {
        path: long_wav.clone(),
        language: LanguagePreference::Fixed("ru".into()),
        cancel: cancel_first,
    });

    let recording = Recording::new(&dir);
    let mut writer = RecordingWriter::create(recording.clone()).expect("create wav spool");
    writer.append(&vec![0.0_f32; 8_000]).expect("append PCM");
    writer.finish().expect("finalize WAV");

    worker.send(AsrCommand::StartSession {
        session_id: 42,
        language_pref: LanguagePreference::Auto,
        cancel_flag: Arc::new(AtomicBool::new(false)),
        recording: recording.clone(),
        draft_path: None,
    });
    worker.send(AsrCommand::FinishSession { session_id: 42 });

    let mut dictation_done = false;
    let mut file_done = false;
    let deadline = Instant::now() + Duration::from_secs(30);
    while !(dictation_done && file_done) {
        match rx
            .recv_deadline(deadline)
            .expect("receive concurrent ASR event")
        {
            AsrUiEvent::Completed { session_id: 42, .. } => {
                dictation_done = true;
            }
            AsrUiEvent::FileFinished(result) => {
                assert_eq!(result.unwrap().unwrap().text, "");
                file_done = true;
            }
            AsrUiEvent::FileProgress(_) | AsrUiEvent::Partial { .. } => {}
            AsrUiEvent::Cancelled { .. } => panic!("unexpected cancellation"),
            AsrUiEvent::Failed { error, .. } => panic!("dictation failed: {error}"),
            other => panic!("unexpected event: {other:?}"),
        }
    }

    // Повторный импорт поверх активного отклоняется немедленно.
    let cancel_second = Arc::new(AtomicBool::new(false));
    worker.send(AsrCommand::TranscribeFile {
        path: long_wav,
        language: LanguagePreference::Fixed("ru".into()),
        cancel: cancel_second.clone(),
    });
    worker.send(AsrCommand::TranscribeFile {
        path: short_wav.clone(),
        language: LanguagePreference::Fixed("ru".into()),
        cancel: Arc::new(AtomicBool::new(false)),
    });
    let reject_err = loop {
        match rx
            .recv_deadline(Instant::now() + Duration::from_secs(10))
            .expect("reject second import")
        {
            AsrUiEvent::FileFinished(Err(err)) => break err,
            AsrUiEvent::FileProgress(_) => {}
            other => panic!("expected rejection, got {other:?}"),
        }
    };
    assert!(reject_err.contains("уже обрабатывается"));

    cancel_second.store(true, Ordering::Release);
    loop {
        match rx
            .recv_deadline(Instant::now() + Duration::from_secs(10))
            .expect("cancel confirm")
        {
            AsrUiEvent::FileFinished(Ok(_)) => break,
            AsrUiEvent::FileProgress(_) => {}
            other => panic!("expected cancel FileFinished, got {other:?}"),
        }
    }

    // Проверка, что поток не залип после отмены.
    worker.send(AsrCommand::TranscribeFile {
        path: short_wav,
        language: LanguagePreference::Fixed("ru".into()),
        cancel: Arc::new(AtomicBool::new(false)),
    });
    loop {
        match rx
            .recv_deadline(Instant::now() + Duration::from_secs(15))
            .expect("third import")
        {
            AsrUiEvent::FileFinished(res) => {
                assert_eq!(res.unwrap().unwrap().text, "");
                break;
            }
            AsrUiEvent::FileProgress(_) => {}
            other => panic!("unexpected: {other:?}"),
        }
    }

    drop(worker);
    thread::sleep(Duration::from_millis(20));
    let _ = std::fs::remove_dir_all(dir);
}
