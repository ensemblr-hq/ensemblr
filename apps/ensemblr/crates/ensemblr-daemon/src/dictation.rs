//! Dictation (ADR 0142): the daemon keeps the speech model under its data
//! directory, downloads it when the app asks, and transcribes what the app
//! recorded with whisper.cpp on this Machine. The app only records.
//!
//! One download runs at a time. Its progress lives in atomics the status
//! reads, so the app polls `Status` while it runs rather than holding a
//! subscription open; the last failure stays until the next attempt.

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_dictation::{Dictation, DictationError, ModelState};
use ensemblr_protocol::{
    DictationProblem, DictationRequest, DictationStatus, Failure, Response, SpeechModel,
    decode_audio,
};

use crate::shared::Shared;

/// The folder under the data directory that holds the speech model.
const MODELS: &str = "models";

/// The daemon's dictation.
#[derive(Debug)]
pub(crate) struct Dictations {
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
    /// Dictation with its model in `data_dir/models`.
    pub(crate) fn new(data_dir: &std::path::Path) -> Self {
        Self {
            dictation: Arc::new(Dictation::new(data_dir.join(MODELS))),
            download: Mutex::new(Download::default()),
        }
    }

    fn download(&self) -> MutexGuard<'_, Download> {
        self.download.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where dictation stands.
    pub(crate) fn status(&self) -> DictationStatus {
        let size = self.dictation.model().size;
        let model = if let Err(error) = Dictation::check_support() {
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
        DictationStatus { model, size }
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
                Ok(()) => tracing::info!("the speech model is downloaded"),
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

/// The part a download writes beside the model, as `ensemblr-dictation`
/// names it.
fn partial(model: &std::path::Path) -> PathBuf {
    let mut name = model.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

/// The bytes a download would resume from.
const fn kept(state: ModelState) -> u64 {
    match state {
        ModelState::Partial { downloaded, .. } => downloaded,
        ModelState::Missing | ModelState::Ready => 0,
    }
}

/// `error` as the code the app words.
fn problem(error: &DictationError) -> DictationProblem {
    match error {
        DictationError::Unsupported | DictationError::NoDataDirectory => {
            DictationProblem::Unsupported
        }
        DictationError::UnsupportedProcessor => DictationProblem::UnsupportedProcessor,
        DictationError::ModelMissing => DictationProblem::ModelMissing,
        DictationError::ModelUnreadable { .. } => DictationProblem::ModelUnreadable,
        DictationError::ChecksumMismatch => DictationProblem::Damaged,
        DictationError::Storage { .. } => DictationProblem::Storage,
        DictationError::NothingHeard => DictationProblem::NothingHeard,
        DictationError::Transcription(_) => DictationProblem::Transcription,
        // The network, and anything new, can pass: try again.
        _ => DictationProblem::Network,
    }
}

/// `Request::Dictation` → `Dictation`, `Transcribed` or `Done`.
///
/// # Errors
///
/// [`Failure::Dictation`] when the model can't be removed or the
/// recording can't be transcribed.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: DictationRequest,
) -> Result<Response, Failure> {
    let dictations = &shared.dictation;
    match request {
        DictationRequest::Status => {}
        DictationRequest::Download => dictations.start_download(),
        DictationRequest::CancelDownload => dictations.cancel_download(),
        DictationRequest::Remove => dictations.remove()?,
        DictationRequest::Prepare => {
            let dictation = Arc::clone(&dictations.dictation);
            tokio::task::spawn_blocking(move || {
                if let Err(error) = dictation.load_model() {
                    tracing::debug!(%error, "couldn't load the speech model ahead");
                }
            });
            return Ok(Response::Done);
        }
        DictationRequest::Transcribe { audio } => {
            return transcribe(Arc::clone(&dictations.dictation), &audio).await;
        }
    }
    Ok(Response::Dictation {
        status: dictations.status(),
    })
}

/// What `audio` says.
async fn transcribe(dictation: Arc<Dictation>, audio: &str) -> Result<Response, Failure> {
    let refused = |problem| Failure::Dictation { problem };
    let samples = decode_audio(audio).ok_or(refused(DictationProblem::BadAudio))?;
    tokio::task::spawn_blocking(move || dictation.transcribe(&samples))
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
    use std::sync::Arc;

    use ensemblr_dictation::Dictation;
    use ensemblr_protocol::{DictationProblem, SpeechModel};

    use super::{Dictations, partial};

    #[test]
    fn the_model_is_kept_under_the_data_directory() {
        let data = tempfile::tempdir().unwrap();
        let dictations = Dictations::new(data.path());
        assert!(
            dictations
                .dictation
                .model_path()
                .starts_with(data.path().join("models"))
        );
    }

    #[test]
    fn the_status_follows_the_files_on_disk() {
        let data = tempfile::tempdir().unwrap();
        let dictations = Dictations::new(data.path());
        if Dictation::check_support().is_err() {
            assert!(matches!(
                dictations.status().model,
                SpeechModel::Unavailable { .. }
            ));
            return;
        }
        assert_eq!(dictations.status().model, SpeechModel::Missing);
        let model = dictations.dictation.model_path().to_path_buf();
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::write(partial(&model), b"abc").unwrap();
        assert_eq!(
            dictations.status().model,
            SpeechModel::Partial { downloaded: 3 }
        );
        dictations.download().failed = Some(DictationProblem::Network);
        assert_eq!(
            dictations.status().model,
            SpeechModel::Failed {
                problem: DictationProblem::Network,
                downloaded: 3
            }
        );
        dictations.cancel_download();
        assert_eq!(
            dictations.status().model,
            SpeechModel::Partial { downloaded: 3 }
        );
    }

    #[test]
    fn removing_the_model_deletes_it_and_its_part() {
        let data = tempfile::tempdir().unwrap();
        let dictations = Arc::new(Dictations::new(data.path()));
        let model = dictations.dictation.model_path().to_path_buf();
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::write(&model, b"model").unwrap();
        std::fs::write(partial(&model), b"part").unwrap();
        dictations.remove().unwrap();
        assert!(!model.exists());
        assert!(!partial(&model).exists());
        dictations.remove().unwrap();
    }
}
