use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use tinyasr::{Event, Models, Options, Session, Word};

use crate::asr::catalog::{EMBEDDED_PACK_ID, find_pack, pack_for_lang};
use crate::asr::engine::AsrEngine;
pub use crate::asr::file::FileTranscriptionResult;
use crate::asr::formatting::{append_words, compose_with_prefix};
use crate::asr::lid::AutoLidTracker;
use crate::asr::model_manager::{installed_languages, installed_pack_ids};
use crate::asr::postprocess::apply_replacements;
use crate::storage::config::LanguagePreference;
use crate::storage::dictionary::DictionaryConfig;
use crate::storage::draft::DraftSession;
use crate::storage::logger::{LogLevel, log_event};
use crate::storage::recordings::{Recording, RecordingReader};

pub enum AsrCommand {
    TranscribeFile {
        path: PathBuf,
        language: LanguagePreference,
        cancel: Arc<AtomicBool>,
    },
    StartSession {
        session_id: u64,
        language_pref: LanguagePreference,
        cancel_flag: Arc<AtomicBool>,
        recording: Arc<Recording>,
        draft_path: Option<PathBuf>,
    },
    FinishSession {
        session_id: u64,
    },
    CancelSession {
        session_id: u64,
        draft_path: Option<PathBuf>,
    },
    UpdateDictionary(DictionaryConfig),
    UpdateRuntimeSettings {
        active_pack_id: String,
        auto_detect_all_packs: bool,
        enable_paragraphing: bool,
    },
    EvictPack(String),
    Shutdown,
}

#[derive(Clone, Debug)]
pub enum AsrUiEvent {
    FileProgress(u32),
    FileFinished(Result<Option<FileTranscriptionResult>, String>),
    Partial {
        session_id: u64,
        text: String,
        language: Option<String>,
    },
    Completed {
        session_id: u64,
        text: String,
        language: Option<String>,
    },
    Cancelled {
        session_id: u64,
    },
    Failed {
        session_id: u64,
        error: String,
    },
}

enum DictationCommand {
    StartSession {
        session_id: u64,
        language_pref: LanguagePreference,
        cancel_flag: Arc<AtomicBool>,
        recording: Arc<Recording>,
        draft_path: Option<PathBuf>,
    },
    FinishSession {
        session_id: u64,
    },
    CancelSession {
        session_id: u64,
        draft_path: Option<PathBuf>,
    },
    UpdateDictionary(DictionaryConfig),
    UpdateRuntimeSettings {
        active_pack_id: String,
        auto_detect_all_packs: bool,
        enable_paragraphing: bool,
    },
    EvictPack(String),
    Shutdown,
}

enum ImportCommand {
    TranscribeFile {
        path: PathBuf,
        language: LanguagePreference,
        cancel: Arc<AtomicBool>,
    },
    UpdateDictionary(DictionaryConfig),
    UpdateRuntimeSettings {
        active_pack_id: String,
        auto_detect_all_packs: bool,
        enable_paragraphing: bool,
    },
    Shutdown,
}

#[derive(Clone)]
struct RuntimeConfig {
    active_pack_id: String,
    auto_detect_all_packs: bool,
    enable_paragraphing: bool,
    dictionary: DictionaryConfig,
}

pub struct AsrWorkerHandle {
    dictation_tx: Sender<DictationCommand>,
    import_tx: Sender<ImportCommand>,
    import_busy: Arc<AtomicBool>,
    emit: Arc<dyn Fn(AsrUiEvent) + Send + Sync>,
    dictation_join: Option<JoinHandle<()>>,
    import_join: Option<JoinHandle<()>>,
}

impl AsrWorkerHandle {
    pub fn spawn(
        engine: AsrEngine,
        active_pack_id: String,
        auto_detect_all_packs: bool,
        enable_paragraphing: bool,
        dictionary: DictionaryConfig,
        event_callback: Box<dyn Fn(AsrUiEvent) + Send + Sync>,
    ) -> Self {
        let low_cpu = engine.cpu_profile().low_cpu;
        let emit: Arc<dyn Fn(AsrUiEvent) + Send + Sync> = Arc::from(event_callback);
        let import_busy = Arc::new(AtomicBool::new(false));
        let runtime = RuntimeConfig {
            active_pack_id,
            auto_detect_all_packs,
            enable_paragraphing,
            dictionary,
        };

        let (dictation_tx, dictation_rx) = unbounded::<DictationCommand>();
        let dict_engine = engine.clone();
        let dict_emit = emit.clone();
        let dict_runtime = runtime.clone();
        let dictation_join = thread::Builder::new()
            .name("slovotok-dictation".to_string())
            .spawn(move || {
                run_dictation_loop(dict_engine, low_cpu, dict_runtime, dictation_rx, dict_emit);
            })
            .expect("spawn slovotok dictation worker thread");

        let (import_tx, import_rx) = unbounded::<ImportCommand>();
        let import_emit = emit.clone();
        let import_busy_worker = import_busy.clone();
        let import_join = thread::Builder::new()
            .name("slovotok-import".to_string())
            .spawn(move || {
                run_import_loop(
                    engine,
                    runtime,
                    import_rx,
                    import_busy_worker,
                    import_emit,
                );
            })
            .expect("spawn slovotok import worker thread");

        Self {
            dictation_tx,
            import_tx,
            import_busy,
            emit,
            dictation_join: Some(dictation_join),
            import_join: Some(import_join),
        }
    }

    pub fn send(&self, cmd: AsrCommand) {
        match cmd {
            AsrCommand::TranscribeFile {
                path,
                language,
                cancel,
            } => {
                if self
                    .import_busy
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_err()
                {
                    (self.emit)(AsrUiEvent::FileFinished(Err(
                        "Файл уже обрабатывается. Дождитесь результата или отмените распознавание."
                            .into(),
                    )));
                    return;
                }
                if self
                    .import_tx
                    .send(ImportCommand::TranscribeFile {
                        path,
                        language,
                        cancel,
                    })
                    .is_err()
                {
                    self.import_busy.store(false, Ordering::Release);
                    (self.emit)(AsrUiEvent::FileFinished(Err(
                        "Поток распознавания файлов остановлен.".into(),
                    )));
                }
            }
            AsrCommand::StartSession {
                session_id,
                language_pref,
                cancel_flag,
                recording,
                draft_path,
            } => {
                let _ = self.dictation_tx.send(DictationCommand::StartSession {
                    session_id,
                    language_pref,
                    cancel_flag,
                    recording,
                    draft_path,
                });
            }
            AsrCommand::FinishSession { session_id } => {
                let _ = self
                    .dictation_tx
                    .send(DictationCommand::FinishSession { session_id });
            }
            AsrCommand::CancelSession {
                session_id,
                draft_path,
            } => {
                let _ = self.dictation_tx.send(DictationCommand::CancelSession {
                    session_id,
                    draft_path,
                });
            }
            AsrCommand::UpdateDictionary(dict) => {
                let _ = self
                    .dictation_tx
                    .send(DictationCommand::UpdateDictionary(dict.clone()));
                let _ = self
                    .import_tx
                    .send(ImportCommand::UpdateDictionary(dict));
            }
            AsrCommand::UpdateRuntimeSettings {
                active_pack_id,
                auto_detect_all_packs,
                enable_paragraphing,
            } => {
                let _ = self
                    .dictation_tx
                    .send(DictationCommand::UpdateRuntimeSettings {
                        active_pack_id: active_pack_id.clone(),
                        auto_detect_all_packs,
                        enable_paragraphing,
                    });
                let _ = self
                    .import_tx
                    .send(ImportCommand::UpdateRuntimeSettings {
                        active_pack_id,
                        auto_detect_all_packs,
                        enable_paragraphing,
                    });
            }
            AsrCommand::EvictPack(pack_id) => {
                let _ = self.dictation_tx.send(DictationCommand::EvictPack(pack_id));
            }
            AsrCommand::Shutdown => {
                let _ = self.dictation_tx.send(DictationCommand::Shutdown);
                let _ = self.import_tx.send(ImportCommand::Shutdown);
            }
        }
    }
}

impl Drop for AsrWorkerHandle {
    fn drop(&mut self) {
        let _ = self.dictation_tx.send(DictationCommand::Shutdown);
        let _ = self.import_tx.send(ImportCommand::Shutdown);
        if let Some(join) = self.dictation_join.take() {
            let _ = join.join();
        }
        if let Some(join) = self.import_join.take() {
            let _ = join.join();
        }
    }
}

pub(super) fn create_session<'m>(
    models: &'m Models,
    lang: &str,
    low_cpu: bool,
    dict: &DictionaryConfig,
) -> Result<Session<'m>, String> {
    let started = Instant::now();
    let mut session = Session::new(
        models,
        lang,
        Options {
            clock: Some(Box::new(move || started.elapsed().as_secs_f64())),
            decode_rtf: 0.1,
            beam: tinyasr::DEFAULT_BEAM,
            low_cpu,
        },
    )?;
    let phrases = dict.effective_bias_phrases();
    if !phrases.is_empty() {
        let refs: Vec<&str> = phrases.iter().map(|s| s.as_str()).collect();
        session.set_context_phrases(&refs, dict.context_score);
    }
    Ok(session)
}

enum SessionOutcome {
    Done { last_lang: String },
    Switch { new_pack_id: String, new_lang: String },
    Shutdown,
}

struct SessionState {
    id: u64,
    lang: String,
    committed: String,
    has_committed: bool,
    draft_path: Option<PathBuf>,
    draft_len: usize,
    next_checkpoint: Instant,
    open: Vec<Word>,
    tail: Vec<Word>,
    cancel_flag: Arc<AtomicBool>,
    recording: Arc<Recording>,
    reader: RecordingReader,
    lid_tracker: Option<AutoLidTracker>,
    /// Аудио, накопленное для перепроигрывания при горячей смене пакета/языка.
    pending_replay: Vec<f32>,
}

impl SessionState {
    fn reset_text(&mut self) {
        self.committed.clear();
        self.has_committed = false;
        self.open.clear();
        self.tail.clear();
    }

    fn apply_events(&mut self, events: Vec<Event>) -> bool {
        let mut changed = false;
        for ev in events {
            match ev {
                Event::Commit(words) => {
                    append_words(&mut self.committed, &mut self.has_committed, &words);
                    self.open.clear();
                    self.tail.clear();
                    changed = true;
                }
                Event::Replace(words) => {
                    self.committed.clear();
                    self.has_committed = false;
                    append_words(&mut self.committed, &mut self.has_committed, &words);
                    self.open.clear();
                    self.tail.clear();
                    changed = true;
                }
                Event::Partial { open, tail } => {
                    self.open = open;
                    self.tail = tail;
                    changed = true;
                }
                Event::Eou { .. } => {}
            }
        }
        changed
    }

    fn current_text(&self, dict: &DictionaryConfig) -> String {
        let start = self
            .committed
            .char_indices()
            .rev()
            .nth(360)
            .map_or(0, |(idx, _)| idx);
        let raw = compose_with_prefix(
            &self.committed[start..],
            self.has_committed,
            &self.open,
            &self.tail,
        );
        apply_replacements(&raw, &dict.replacements)
    }

    fn checkpoint_draft(&mut self, force: bool) {
        let Some(path) = &self.draft_path else { return };
        let now = Instant::now();
        if self.committed.len() == self.draft_len || (!force && now < self.next_checkpoint) {
            return;
        }
        self.next_checkpoint = now + Duration::from_secs(1);
        if DraftSession::checkpoint(path, self.id, &self.committed, Some(self.lang.clone())).is_ok()
        {
            self.draft_len = self.committed.len();
        } else {
            log_event(
                LogLevel::Warn,
                "draft",
                "Could not save the committed transcript checkpoint",
            );
        }
    }

    fn report_read_failure(
        &self,
        error: io::Error,
        dict: &DictionaryConfig,
        emit: &dyn Fn(AsrUiEvent),
    ) {
        let mut message = format!("Не удалось прочитать запись: {error}");
        let raw = compose_with_prefix(&self.committed, self.has_committed, &self.open, &self.tail);
        let partial = apply_replacements(&raw, &dict.replacements);
        if !partial.is_empty() && self.recording.save_partial(&partial).is_ok() {
            message.push_str(". Промежуточный текст сохранён");
        }
        emit(AsrUiEvent::Failed {
            session_id: self.id,
            error: message,
        });
    }
}

/// Исполняет одну сессию, безопасно заимствуя `&Models` (без self-referential struct).
#[allow(clippy::too_many_arguments)]
fn drive_session(
    engine: &AsrEngine,
    models: &Models,
    low_cpu: bool,
    installed: &[String],
    runtime: &mut RuntimeConfig,
    st: &mut SessionState,
    rx: &Receiver<DictationCommand>,
    emit: &dyn Fn(AsrUiEvent),
    deferred_start: &mut Option<DictationCommand>,
) -> SessionOutcome {
    let mut session = match create_session(models, &st.lang, low_cpu, &runtime.dictionary) {
        Ok(s) => s,
        Err(err) => {
            emit(AsrUiEvent::Failed {
                session_id: st.id,
                error: err,
            });
            return SessionOutcome::Done {
                last_lang: st.lang.clone(),
            };
        }
    };

    if !st.pending_replay.is_empty() {
        let replay = std::mem::take(&mut st.pending_replay);
        st.reset_text();
        let events = session.push(&replay);
        if st.apply_events(events) {
            emit(AsrUiEvent::Partial {
                session_id: st.id,
                text: st.current_text(&runtime.dictionary),
                language: Some(st.lang.clone()),
            });
        }
    }

    loop {
        let wait = if st.reader.has_samples(&st.recording) {
            Duration::ZERO
        } else {
            Duration::from_millis(15)
        };
        let command = match rx.recv_timeout(wait) {
            Ok(cmd) => Some(cmd),
            Err(RecvTimeoutError::Disconnected) => return SessionOutcome::Shutdown,
            Err(RecvTimeoutError::Timeout) => None,
        };

        let Some(cmd) = command else {
            if st.cancel_flag.load(Ordering::Acquire) {
                st.checkpoint_draft(true);
                emit(AsrUiEvent::Cancelled { session_id: st.id });
                return SessionOutcome::Done {
                    last_lang: st.lang.clone(),
                };
            }
            match st.reader.read(&st.recording) {
                Ok(Some(samples)) => {
                    if let Some(tracker) = st.lid_tracker.as_mut()
                        && let Some((new_lang, _prob, replay)) =
                            tracker.push_and_check(engine.lid(), &samples)
                        && let Some((pack, code)) =
                            pack_for_lang(&new_lang, installed, Some(&runtime.active_pack_id))
                    {
                        st.lang = code.to_string();
                        st.pending_replay = replay;
                        return SessionOutcome::Switch {
                            new_pack_id: pack.id.to_string(),
                            new_lang: code.to_string(),
                        };
                    }
                    let events = session.push(&samples);
                    if st.apply_events(events) {
                        emit(AsrUiEvent::Partial {
                            session_id: st.id,
                            text: st.current_text(&runtime.dictionary),
                            language: Some(st.lang.clone()),
                        });
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    st.report_read_failure(error, &runtime.dictionary, emit);
                    return SessionOutcome::Done {
                        last_lang: st.lang.clone(),
                    };
                }
            }
            st.checkpoint_draft(false);
            continue;
        };

        match cmd {
            DictationCommand::FinishSession { session_id } if session_id == st.id => {
                // Дочитываем оставшиеся сэмплы с диска.
                let ready = loop {
                    if st.cancel_flag.load(Ordering::Acquire) {
                        st.checkpoint_draft(true);
                        emit(AsrUiEvent::Cancelled { session_id });
                        break false;
                    }
                    match st.reader.read(&st.recording) {
                        Ok(Some(samples)) => {
                            if let Some(tracker) = st.lid_tracker.as_mut()
                                && let Some((new_lang, _prob, replay)) =
                                    tracker.push_and_check(engine.lid(), &samples)
                                && let Some((pack, code)) = pack_for_lang(
                                    &new_lang,
                                    installed,
                                    Some(&runtime.active_pack_id),
                                )
                            {
                                st.lang = code.to_string();
                                st.pending_replay = replay;
                                // Повторно запустим финальную команду уже в новой модели.
                                *deferred_start = Some(DictationCommand::FinishSession {
                                    session_id,
                                });
                                return SessionOutcome::Switch {
                                    new_pack_id: pack.id.to_string(),
                                    new_lang: code.to_string(),
                                };
                            }
                            let events = session.push(&samples);
                            st.apply_events(events);
                            st.checkpoint_draft(false);
                        }
                        Ok(None) => break true,
                        Err(error) => {
                            st.report_read_failure(error, &runtime.dictionary, emit);
                            break false;
                        }
                    }
                };
                if !ready {
                    return SessionOutcome::Done {
                        last_lang: st.lang.clone(),
                    };
                }
                // Если фраза была короткой и язык ещё не зафиксирован — финальная проверка tinylid.
                if let Some(tracker) = st.lid_tracker.as_mut()
                    && let Some((new_lang, _prob, replay)) = tracker.finish_check(engine.lid())
                    && let Some((pack, code)) =
                        pack_for_lang(&new_lang, installed, Some(&runtime.active_pack_id))
                {
                    st.lang = code.to_string();
                    st.pending_replay = replay;
                    *deferred_start = Some(DictationCommand::FinishSession { session_id });
                    return SessionOutcome::Switch {
                        new_pack_id: pack.id.to_string(),
                        new_lang: code.to_string(),
                    };
                }

                let events = session.finish();
                st.apply_events(events);
                st.checkpoint_draft(true);
                let final_text =
                    apply_replacements(&st.committed, &runtime.dictionary.replacements);
                emit(AsrUiEvent::Completed {
                    session_id,
                    text: final_text,
                    language: Some(st.lang.clone()),
                });
                return SessionOutcome::Done {
                    last_lang: st.lang.clone(),
                };
            }
            DictationCommand::CancelSession {
                session_id,
                draft_path,
            } => {
                if session_id == st.id {
                    emit(AsrUiEvent::Cancelled { session_id });
                    if let Some(path) = draft_path {
                        let _ = DraftSession::clear(&path);
                    }
                    return SessionOutcome::Done {
                        last_lang: st.lang.clone(),
                    };
                }
            }
            DictationCommand::StartSession { .. } => {
                *deferred_start = Some(cmd);
                return SessionOutcome::Done {
                    last_lang: st.lang.clone(),
                };
            }
            DictationCommand::UpdateDictionary(dict) => {
                runtime.dictionary = dict;
            }
            DictationCommand::UpdateRuntimeSettings {
                active_pack_id,
                auto_detect_all_packs,
                enable_paragraphing,
            } => {
                runtime.active_pack_id = active_pack_id;
                runtime.auto_detect_all_packs = auto_detect_all_packs;
                runtime.enable_paragraphing = enable_paragraphing;
            }
            DictationCommand::EvictPack(pack_id) => {
                engine.evict_cached_pack(&pack_id);
            }
            DictationCommand::FinishSession { .. } => {}
            DictationCommand::Shutdown => return SessionOutcome::Shutdown,
        }
    }
}

fn run_dictation_loop(
    engine: AsrEngine,
    low_cpu: bool,
    mut runtime: RuntimeConfig,
    rx: Receiver<DictationCommand>,
    emit: Arc<dyn Fn(AsrUiEvent) + Send + Sync>,
) {
    thread_priority::prefer_interactive();
    let mut last_detected_lang = "ru".to_string();
    let mut deferred: Option<DictationCommand> = None;

    loop {
        let cmd = match deferred.take() {
            Some(c) => c,
            None => match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            },
        };

        match cmd {
            DictationCommand::StartSession {
                session_id,
                language_pref,
                cancel_flag,
                recording,
                draft_path,
            } => {
                if cancel_flag.load(Ordering::Acquire) {
                    emit(AsrUiEvent::Cancelled { session_id });
                    continue;
                }
                let installed = installed_pack_ids(engine.models_dir());
                let (mut pack_id, start_lang, lid_tracker) = match language_pref {
                    LanguagePreference::Fixed(code) => {
                        let (pack, resolved_code) =
                            pack_for_lang(&code, &installed, Some(&runtime.active_pack_id))
                                .unwrap_or_else(|| {
                                    (find_pack(EMBEDDED_PACK_ID).unwrap(), "ru")
                                });
                        (pack.id.to_string(), resolved_code.to_string(), None)
                    }
                    LanguagePreference::Auto => {
                        let candidates: Vec<String> = if runtime.auto_detect_all_packs {
                            installed_languages(engine.models_dir())
                                .into_iter()
                                .map(|(_, l)| l)
                                .collect()
                        } else {
                            find_pack(&runtime.active_pack_id)
                                .map(|p| p.langs.iter().map(|s| s.to_string()).collect())
                                .unwrap_or_else(|| vec!["ru".into(), "en".into(), "uk".into()])
                        };
                        let initial = if let Some((p, c)) = pack_for_lang(
                            &last_detected_lang,
                            &installed,
                            Some(&runtime.active_pack_id),
                        ) && candidates.iter().any(|x| x.eq_ignore_ascii_case(c))
                        {
                            (p.id.to_string(), c.to_string())
                        } else if let Some(first) = candidates.first()
                            && let Some((p, c)) =
                                pack_for_lang(first, &installed, Some(&runtime.active_pack_id))
                        {
                            (p.id.to_string(), c.to_string())
                        } else {
                            (EMBEDDED_PACK_ID.to_string(), "ru".to_string())
                        };
                        let tracker = AutoLidTracker::new(initial.1.clone(), candidates);
                        (initial.0, initial.1, Some(tracker))
                    }
                };

                let mut st = SessionState {
                    id: session_id,
                    lang: start_lang,
                    committed: String::new(),
                    has_committed: false,
                    draft_path,
                    draft_len: 0,
                    next_checkpoint: Instant::now(),
                    open: Vec::new(),
                    tail: Vec::new(),
                    cancel_flag,
                    recording,
                    reader: RecordingReader::default(),
                    lid_tracker,
                    pending_replay: Vec::new(),
                };

                loop {
                    let models = match engine.models_for_pack(&pack_id, runtime.enable_paragraphing)
                    {
                        Ok(m) => m,
                        Err(_) => match engine
                            .models_for_pack(EMBEDDED_PACK_ID, runtime.enable_paragraphing)
                        {
                            Ok(m) => {
                                st.lang = "ru".to_string();
                                m
                            }
                            Err(err) => {
                                emit(AsrUiEvent::Failed {
                                    session_id,
                                    error: err,
                                });
                                break;
                            }
                        },
                    };
                    match drive_session(
                        &engine,
                        &models,
                        low_cpu,
                        &installed,
                        &mut runtime,
                        &mut st,
                        &rx,
                        emit.as_ref(),
                        &mut deferred,
                    ) {
                        SessionOutcome::Done { last_lang } => {
                            last_detected_lang = last_lang;
                            break;
                        }
                        SessionOutcome::Switch {
                            new_pack_id,
                            new_lang,
                        } => {
                            pack_id = new_pack_id;
                            last_detected_lang = new_lang;
                            // Если был отложен FinishSession во время автоопределения — выполним сразу после перепроигрывания.
                            if matches!(
                                deferred,
                                Some(DictationCommand::FinishSession { session_id: s }) if s == st.id
                            ) {
                                deferred = None;
                                if let Ok(new_models) =
                                    engine.models_for_pack(&pack_id, runtime.enable_paragraphing)
                                    && let Ok(mut session) = create_session(
                                        &new_models,
                                        &st.lang,
                                        low_cpu,
                                        &runtime.dictionary,
                                    )
                                {
                                    st.reset_text();
                                    let replay = std::mem::take(&mut st.pending_replay);
                                    if !replay.is_empty() {
                                        st.apply_events(session.push(&replay));
                                    }
                                    // Дочитываем остаток записи с диска после смены языка, чтобы не терять хвост.
                                    let ready = loop {
                                        if st.cancel_flag.load(Ordering::Acquire) {
                                            st.checkpoint_draft(true);
                                            emit(AsrUiEvent::Cancelled { session_id: st.id });
                                            break false;
                                        }
                                        match st.reader.read(&st.recording) {
                                            Ok(Some(more)) => {
                                                st.apply_events(session.push(&more));
                                                st.checkpoint_draft(false);
                                            }
                                            Ok(None) => break true,
                                            Err(error) => {
                                                st.report_read_failure(
                                                    error,
                                                    &runtime.dictionary,
                                                    emit.as_ref(),
                                                );
                                                break false;
                                            }
                                        }
                                    };
                                    if !ready {
                                        break;
                                    }
                                    st.apply_events(session.finish());
                                    st.checkpoint_draft(true);
                                    let final_text = apply_replacements(
                                        &st.committed,
                                        &runtime.dictionary.replacements,
                                    );
                                    emit(AsrUiEvent::Completed {
                                        session_id: st.id,
                                        text: final_text,
                                        language: Some(st.lang.clone()),
                                    });
                                    break;
                                }
                            }
                        }
                        SessionOutcome::Shutdown => return,
                    }
                }
            }
            DictationCommand::CancelSession { draft_path, .. } => {
                if let Some(path) = draft_path {
                    let _ = DraftSession::clear(&path);
                }
            }
            DictationCommand::UpdateDictionary(dict) => {
                runtime.dictionary = dict;
            }
            DictationCommand::UpdateRuntimeSettings {
                active_pack_id,
                auto_detect_all_packs,
                enable_paragraphing,
            } => {
                runtime.active_pack_id = active_pack_id;
                runtime.auto_detect_all_packs = auto_detect_all_packs;
                runtime.enable_paragraphing = enable_paragraphing;
            }
            DictationCommand::EvictPack(pack_id) => {
                engine.evict_cached_pack(&pack_id);
            }
            DictationCommand::FinishSession { .. } => {}
            DictationCommand::Shutdown => break,
        }
    }
}

fn run_import_loop(
    engine: AsrEngine,
    mut runtime: RuntimeConfig,
    rx: Receiver<ImportCommand>,
    import_busy: Arc<AtomicBool>,
    emit: Arc<dyn Fn(AsrUiEvent) + Send + Sync>,
) {
    thread_priority::prefer_background();
    while let Ok(command) = rx.recv() {
        match command {
            ImportCommand::TranscribeFile {
                path,
                language,
                cancel,
            } => {
                let result = super::file::transcribe(
                    &engine,
                    &path,
                    &language,
                    &runtime.active_pack_id,
                    runtime.auto_detect_all_packs,
                    runtime.enable_paragraphing,
                    &runtime.dictionary,
                    &cancel,
                    |progress| emit(AsrUiEvent::FileProgress(progress)),
                );
                import_busy.store(false, Ordering::Release);
                emit(AsrUiEvent::FileFinished(result));
            }
            ImportCommand::UpdateDictionary(dict) => {
                runtime.dictionary = dict;
            }
            ImportCommand::UpdateRuntimeSettings {
                active_pack_id,
                auto_detect_all_packs,
                enable_paragraphing,
            } => {
                runtime.active_pack_id = active_pack_id;
                runtime.auto_detect_all_packs = auto_detect_all_packs;
                runtime.enable_paragraphing = enable_paragraphing;
            }
            ImportCommand::Shutdown => break,
        }
    }
}

mod thread_priority {
    #[cfg(target_os = "macos")]
    pub(super) fn prefer_interactive() {
        unsafe {
            let _ = libc::pthread_set_qos_class_self_np(
                libc::qos_class_t::QOS_CLASS_USER_INITIATED,
                0,
            );
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn prefer_interactive() {}

    #[cfg(target_os = "macos")]
    pub(super) fn prefer_background() {
        unsafe {
            let _ =
                libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
        }
    }

    #[cfg(target_os = "windows")]
    pub(super) fn prefer_background() {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    pub(super) fn prefer_background() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_import_channel_releases_busy_slot_and_reports_error() {
        let (dictation_tx, _dictation_rx) = unbounded();
        let (import_tx, import_rx) = unbounded();
        drop(import_rx);

        let (ev_tx, ev_rx) = unbounded();
        let handle = AsrWorkerHandle {
            dictation_tx,
            import_tx,
            import_busy: Arc::new(AtomicBool::new(false)),
            emit: Arc::new(move |ev| {
                let _ = ev_tx.send(ev);
            }),
            dictation_join: None,
            import_join: None,
        };

        handle.send(AsrCommand::TranscribeFile {
            path: PathBuf::from("missing.wav"),
            language: LanguagePreference::Auto,
            cancel: Arc::new(AtomicBool::new(false)),
        });

        assert!(!handle.import_busy.load(Ordering::Acquire));
        match ev_rx.try_recv().expect("error event emitted") {
            AsrUiEvent::FileFinished(Err(err)) => assert!(!err.is_empty()),
            other => panic!("unexpected event: {other:?}"),
        }
    }
}
