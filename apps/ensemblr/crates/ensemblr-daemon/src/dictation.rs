//! Dictation (ADR 0142, 0289): the daemon keeps the speech models under its
//! data directory, downloads one when the app asks, and transcribes what the
//! app recorded with the one the dictation began on, on this Machine. The
//! app only records. Only the model `app.dictation.speechModel` names stays
//! loaded.
//!
//! One download of each model runs at a time. Its progress lives in atomics the status
//! reads, so the app polls `Status` while it runs rather than holding a
//! subscription open; the last failure stays until the next attempt.

use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_base::SpeechModelId;
use ensemblr_core::config::spec::SettingId;
use ensemblr_dictation::{Dictation, DictationError, ModelState, partial_path as partial};
use ensemblr_protocol::{
    DictationProblem, DictationRequest, DictationStatus, Failure, ModelStatus, Response,
    SpeechModel, decode_audio,
};
use tokio::task::JoinHandle;

use crate::shared::Shared;

/// The folder under the data directory that holds the speech model.
const MODELS: &str = "models";

/// The daemon's dictation: every speech model, in [`SpeechModelId::ALL`]'s
/// order.
#[derive(Debug)]
pub(crate) struct Dictations {
    keepers: [Arc<Keeper>; SpeechModelId::ALL.len()],
}

/// One speech model: its file and memory, and its download.
#[derive(Debug)]
struct Keeper {
    id: SpeechModelId,
    dictation: Arc<Dictation>,
    download: Mutex<Download>,
}

/// The download running, or how the last one ended.
#[derive(Debug, Default)]
struct Download {
    running: Option<Arc<Progress>>,
    failed: Option<DictationProblem>,
}

/// A download's progress, shared with the thread doing it.
#[derive(Debug, Default)]
struct Progress {
    downloaded: AtomicU64,
    cancelled: AtomicBool,
}

impl Dictations {
    /// Dictation with its models in `data_dir/models`.
    pub(crate) fn new(data_dir: &std::path::Path) -> Self {
        let directory = data_dir.join(MODELS);
        Self {
            keepers: SpeechModelId::ALL.map(|id| {
                Arc::new(Keeper {
                    id,
                    dictation: Arc::new(Dictation::new(&directory, id)),
                    download: Mutex::new(Download::default()),
                })
            }),
        }
    }

    /// The keeper of `id`'s model.
    fn keeper(&self, id: SpeechModelId) -> &Arc<Keeper> {
        let [first, second] = &self.keepers;
        if first.id == id { first } else { second }
    }

    /// Where dictation stands with `selected` chosen.
    pub(crate) fn status(&self, selected: SpeechModelId) -> DictationStatus {
        DictationStatus {
            selected,
            models: SpeechModelId::ALL.map(|id| self.keeper(id).status()),
        }
    }

    /// Takes every model but `selected` out of memory, off the async
    /// threads: a model still loading is waited for.
    fn unload_all_but(&self, selected: SpeechModelId) {
        for keeper in self.keepers.iter().filter(|keeper| keeper.id != selected) {
            let dictation = Arc::clone(&keeper.dictation);
            tokio::task::spawn_blocking(move || dictation.unload_model());
        }
    }
}

impl Keeper {
    /// The download's state.
    fn download(&self) -> MutexGuard<'_, Download> {
        self.download.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where this model stands.
    fn status(&self) -> ModelStatus {
        let state = if let Err(error) = Dictation::check_support() {
            SpeechModel::Unavailable {
                why: problem(&error),
            }
        } else {
            let download = self.download();
            match (
                &download.running,
                download.failed,
                self.dictation.model_state(),
            ) {
                (_, _, ModelState::Ready) => SpeechModel::Ready,
                (Some(progress), _, _) => SpeechModel::Downloading {
                    downloaded: progress.downloaded.load(Ordering::Relaxed),
                },
                (None, Some(problem), state) => SpeechModel::Failed {
                    problem,
                    downloaded: kept(state),
                },
                (None, None, ModelState::Partial { downloaded, .. }) => {
                    SpeechModel::Partial { downloaded }
                }
                (None, None, ModelState::Missing) => SpeechModel::Missing,
            }
        };
        ModelStatus {
            id: self.id,
            state,
            size: self.dictation.model().size,
        }
    }

    /// Starts the download unless one runs or the model is there.
    fn start_download(self: &Arc<Self>) {
        if Dictation::check_support().is_err() || self.dictation.model_state() == ModelState::Ready
        {
            return;
        }
        let progress = {
            let mut download = self.download();
            if download.running.is_some() {
                return;
            }
            let progress = Arc::new(Progress::default());
            progress
                .downloaded
                .store(kept(self.dictation.model_state()), Ordering::Relaxed);
            download.running = Some(Arc::clone(&progress));
            download.failed = None;
            progress
        };
        let this = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            let result = this.dictation.download_model(|downloaded, _| {
                progress.downloaded.store(downloaded, Ordering::Relaxed);
                if progress.cancelled.load(Ordering::Relaxed) {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            });
            let mut download = this.download();
            download.running = None;
            match result {
                Ok(()) => tracing::info!(model = this.id.word(), "the speech model is downloaded"),
                Err(DictationError::DownloadCancelled) => {}
                Err(error) => {
                    tracing::warn!(%error, "the speech model's download failed");
                    download.failed = Some(problem(&error));
                }
            }
        });
    }

    /// Stops the download; what arrived is kept.
    fn cancel_download(&self) {
        let mut download = self.download();
        if let Some(progress) = &download.running {
            progress.cancelled.store(true, Ordering::Relaxed);
        }
        download.failed = None;
    }

    /// Deletes the model, and a part, from disk and memory.
    ///
    /// # Errors
    ///
    /// [`Failure::Dictation`] when a file can't be removed.
    fn remove(&self) -> Result<(), Failure> {
        self.cancel_download();
        self.dictation.unload_model();
        let model = self.dictation.model_path().to_path_buf();
        for path in [partial(&model), model] {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "couldn't remove the speech model");
                    return Err(Failure::Dictation {
                        problem: DictationProblem::Storage,
                    });
                }
            }
        }
        Ok(())
    }
}

/// The bytes a download would resume from.
const fn kept(state: ModelState) -> u64 {
    match state {
        ModelState::Partial { downloaded, .. } => downloaded,
        ModelState::Missing | ModelState::Ready => 0,
    }
}

/// `error` as the code the app words. The network, and anything new, can pass,
/// so both are worded as a network problem to try again.
fn problem(error: &DictationError) -> DictationProblem {
    match error {
        DictationError::NoDataDirectory => DictationProblem::Unsupported,
        DictationError::UnsupportedProcessor => DictationProblem::UnsupportedProcessor,
        DictationError::ModelMissing => DictationProblem::ModelMissing,
        DictationError::ModelUnreadable { .. } => DictationProblem::ModelUnreadable,
        DictationError::ChecksumMismatch => DictationProblem::Damaged,
        DictationError::Storage { .. } => DictationProblem::Storage,
        DictationError::NothingHeard => DictationProblem::NothingHeard,
        DictationError::Transcription(_) => DictationProblem::Transcription,
        _ => DictationProblem::Network,
    }
}

/// The model the settings' `value` names; the default for none or a word
/// that names no model.
fn model_of(value: Option<&str>) -> SpeechModelId {
    value.and_then(SpeechModelId::from_word).unwrap_or_default()
}

/// The model `app.dictation.speechModel` selects now.
fn selected(shared: &Shared) -> SpeechModelId {
    let value = crate::user_config::resolved(shared)
        .into_iter()
        .find(|setting| setting.id == SettingId::DictationSpeechModel)
        .map(|setting| setting.value);
    model_of(value.as_ref().and_then(serde_json::Value::as_str))
}

/// Runs `job`, which uses `model`, then calls `unload` when the model
/// `selected` reads afterwards is another one.
///
/// A load or a transcription can outlast a change of the setting, and a
/// dictation that began before one names the old model, so either may leave a
/// model in memory that nothing else takes out until the next request.
fn then_release<T>(
    model: SpeechModelId,
    job: impl FnOnce() -> T,
    selected: impl FnOnce() -> SpeechModelId,
    unload: impl FnOnce(),
) -> T {
    let done = job();
    if selected() != model {
        unload();
    }
    done
}

/// Runs `job` on `model`'s dictation, off the async threads, and releases
/// the model as [`then_release`] does, reading the setting from `shared`.
/// Returns the handle that yields what `job` returned.
fn on_model<T: Send + 'static>(
    shared: &Arc<Shared>,
    model: SpeechModelId,
    job: impl FnOnce(&Dictation) -> T + Send + 'static,
) -> JoinHandle<T> {
    let shared = Arc::clone(shared);
    let dictation = Arc::clone(&shared.dictation.keeper(model).dictation);
    tokio::task::spawn_blocking(move || {
        then_release(
            model,
            || job(&dictation),
            || selected(&shared),
            || dictation.unload_model(),
        )
    })
}

/// `Request::Dictation` → `Dictation`, `Transcribed` or `Done`. Every
/// request reads the selected model and unloads the others.
///
/// # Errors
///
/// [`Failure::Dictation`] when a model can't be removed or the recording
/// can't be transcribed.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: DictationRequest,
) -> Result<Response, Failure> {
    let dictations = &shared.dictation;
    let selected = selected(shared);
    dictations.unload_all_but(selected);
    match request {
        DictationRequest::Status => {}
        DictationRequest::Download { model } => dictations.keeper(model).start_download(),
        DictationRequest::CancelDownload { model } => dictations.keeper(model).cancel_download(),
        DictationRequest::Remove { model } => dictations.keeper(model).remove()?,
        DictationRequest::Prepare { model } => {
            drop(on_model(shared, model, |dictation| {
                if let Err(error) = dictation.load_model() {
                    tracing::debug!(%error, "couldn't load the speech model ahead");
                }
            }));
            return Ok(Response::Done);
        }
        DictationRequest::Transcribe { model, audio } => {
            return transcribe(shared, model, &audio).await;
        }
    }
    Ok(Response::Dictation {
        status: dictations.status(selected),
    })
}

/// What `audio` says, as `model` hears it, run on `shared`'s dictation.
///
/// # Errors
///
/// [`Failure::Dictation`] when the audio is malformed or can't be
/// transcribed.
async fn transcribe(
    shared: &Arc<Shared>,
    model: SpeechModelId,
    audio: &str,
) -> Result<Response, Failure> {
    let refused = |problem| Failure::Dictation { problem };
    let samples = decode_audio(audio).ok_or(refused(DictationProblem::BadAudio))?;
    on_model(shared, model, move |dictation| {
        dictation.transcribe(&samples)
    })
    .await
    .map_err(|_| Failure::Internal)?
    .map(|text| Response::Transcribed { text })
    .map_err(|error| {
        tracing::debug!(%error, "couldn't transcribe the recording");
        refused(problem(&error))
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;

    use ensemblr_base::SpeechModelId;
    use ensemblr_dictation::Dictation;
    use ensemblr_protocol::{DictationProblem, SpeechModel};

    use super::{Dictations, model_of, partial, then_release};

    const COHERE: SpeechModelId = SpeechModelId::CohereTranscribe2Nano;
    const WHISPER: SpeechModelId = SpeechModelId::WhisperBaseEn;

    /// Writes `bytes` where `path` is, making its folder.
    fn put(path: &std::path::Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_user_who_never_chose_gets_cohere() {
        assert_eq!(model_of(None), COHERE);
        assert_eq!(model_of(Some("base.en")), COHERE);
        assert_eq!(model_of(Some("whisper-base-en")), WHISPER);
    }

    #[test]
    fn a_job_that_outlasts_a_change_of_model_releases_the_one_it_used() {
        let setting = Cell::new(COHERE);
        let unloaded = Cell::new(false);
        let release = |job: &dyn Fn()| {
            then_release(COHERE, job, || setting.get(), || unloaded.set(true));
            unloaded.get()
        };

        assert!(!release(&|| {}), "still selected, so it stays loaded");
        assert!(release(&|| setting.set(WHISPER)));
    }

    #[test]
    fn a_whisper_file_on_disk_leaves_the_selected_cohere_missing() {
        if Dictation::check_support().is_err() {
            return;
        }
        let data = tempfile::tempdir().unwrap();
        let dictations = Dictations::new(data.path());
        let dictation = &dictations.keeper(WHISPER).dictation;
        std::fs::create_dir_all(dictation.model_path().parent().unwrap()).unwrap();
        std::fs::File::create(dictation.model_path())
            .unwrap()
            .set_len(dictation.model().size)
            .unwrap();

        let status = dictations.status(COHERE);

        assert_eq!(status.selected().state, SpeechModel::Missing);
        assert_eq!(status.of(WHISPER).state, SpeechModel::Ready);
    }

    #[test]
    fn each_model_follows_its_own_files_download_and_failure() {
        let data = tempfile::tempdir().unwrap();
        let dictations = Dictations::new(data.path());
        if Dictation::check_support().is_err() {
            assert!(matches!(
                dictations.status(COHERE).selected().state,
                SpeechModel::Unavailable { .. }
            ));
            return;
        }
        let cohere = dictations.keeper(COHERE);
        let state = |id| dictations.status(COHERE).of(id).state;
        put(&partial(cohere.dictation.model_path()), b"abc");
        assert_eq!(state(COHERE), SpeechModel::Partial { downloaded: 3 });
        assert_eq!(state(WHISPER), SpeechModel::Missing);
        cohere.download().failed = Some(DictationProblem::Network);
        assert_eq!(
            state(COHERE),
            SpeechModel::Failed {
                problem: DictationProblem::Network,
                downloaded: 3
            }
        );
        assert_eq!(state(WHISPER), SpeechModel::Missing);
        dictations.keeper(WHISPER).cancel_download();
        assert!(matches!(state(COHERE), SpeechModel::Failed { .. }));
        cohere.cancel_download();
        assert_eq!(state(COHERE), SpeechModel::Partial { downloaded: 3 });
    }

    #[test]
    fn removing_a_model_deletes_it_and_its_part_and_leaves_the_other() {
        let data = tempfile::tempdir().unwrap();
        let dictations = Arc::new(Dictations::new(data.path()));
        let keeper = dictations.keeper(WHISPER);
        let model = keeper.dictation.model_path().to_path_buf();
        let other = dictations
            .keeper(COHERE)
            .dictation
            .model_path()
            .to_path_buf();
        put(&model, b"model");
        put(&partial(&model), b"part");
        put(&other, b"model");
        keeper.remove().unwrap();
        assert!(!model.exists());
        assert!(!partial(&model).exists());
        assert!(other.exists());
        keeper.remove().unwrap();
    }
}
