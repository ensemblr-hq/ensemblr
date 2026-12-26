//! Dictation: records the microphone and turns speech into text on this
//! machine (ADR 0027, 0142).
//!
//! It runs on Linux and macOS and nowhere else, where every call reports
//! [`DictationError::Unsupported`]. Audio never leaves the machine; the one
//! network request is the model's first download.
//!
//! - [`Dictation`] owns the model: whether it's on disk, the download that
//!   puts it there, and the whisper.cpp context, loaded once and reused.
//!   [`Dictation::transcribe`] turns audio into text.
//! - [`Capture`] is one take from the default microphone, into memory:
//!   `PipeWire` on Linux, Core Audio on macOS, with a live input level.
//! - [`Recording`] is a [`Capture`] with the [`Dictation`] that started it,
//!   for a UI that both records and transcribes, as Concierge's does.
//!   Ensemblr's app records and its daemon transcribes (ADR 0142).
//!
//! Every call that does real work blocks, and nothing here needs an async
//! runtime: callers run them on a background thread. [`Dictation`] is
//! `Send + Sync`; share it in an `Arc`.

mod error;
mod model;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod engine;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use engine as platform;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as microphone;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as microphone;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod unsupported;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
use unsupported as platform;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
use unsupported as microphone;

use std::env;
use std::fmt;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub use error::DictationError;
pub use model::{BASE_EN, Model, ModelState, partial_path};

/// The longest a recording runs. Capture stops keeping audio past it, which
/// bounds the memory a forgotten recording takes to a few tens of
/// megabytes; [`Recording::reached_limit`] tells the UI to finish.
pub const MAX_RECORDING: Duration = Duration::from_mins(5);

/// Dictation for one user: the model on disk and, once loaded, in memory.
pub struct Dictation {
    model: Model,
    path: PathBuf,
    transcriber: Arc<platform::Transcriber>,
}

impl fmt::Debug for Dictation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dictation")
            .field("model", &self.model.file_name)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Dictation {
    /// Dictation with [`BASE_EN`] kept in `directory`, which is created on
    /// the first download.
    #[must_use]
    pub fn new(directory: impl AsRef<Path>) -> Self {
        let model = BASE_EN;
        let path = directory.as_ref().join(model.file_name);
        Self {
            transcriber: Arc::new(platform::Transcriber::new(path.clone(), model.sha256)),
            model,
            path,
        }
    }

    /// Dictation with its model in `$XDG_DATA_HOME/concierge/models`, or
    /// `~/.local/share/concierge/models`, where Concierge keeps it.
    ///
    /// # Errors
    ///
    /// [`DictationError::NoDataDirectory`] when neither variable holds an
    /// absolute path.
    pub fn from_env() -> Result<Self, DictationError> {
        model::models_directory(env::var_os("HOME"), env::var_os("XDG_DATA_HOME"))
            .map(Self::new)
            .ok_or(DictationError::NoDataDirectory)
    }

    /// Whether dictation can run on this machine at all, and if not, why:
    /// [`DictationError::Unsupported`] off Linux and macOS, or
    /// [`DictationError::UnsupportedProcessor`]. Cheap; the UI asks it to
    /// decide whether to show the microphone button.
    ///
    /// # Errors
    ///
    /// The reason dictation can't run here.
    pub fn check_support() -> Result<(), DictationError> {
        platform::check_support()
    }

    /// The model this dictation uses.
    #[must_use]
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// Where the model is kept.
    #[must_use]
    pub fn model_path(&self) -> &Path {
        &self.path
    }

    /// Whether the model is on disk. Reads file sizes only, so it's cheap
    /// enough to call from the UI thread; the checksum is checked when the
    /// download ends and again before the model loads.
    #[must_use]
    pub fn model_state(&self) -> ModelState {
        model::state(&self.path, self.model.size)
    }

    /// Downloads the model, resuming a download that stopped part way, and
    /// checks its SHA-256 before it takes the model's place. Returns at
    /// once when the model is already there and intact.
    ///
    /// `progress` gets the bytes on disk and the total before the request
    /// and after every chunk; returning [`ControlFlow::Break`] stops the
    /// download and keeps what arrived for the next attempt. Between the
    /// request and the first chunk nothing can stop it, at most for the
    /// connection's timeouts. Blocks until the download ends.
    ///
    /// # Errors
    ///
    /// [`DictationError::Download`] when the network fails,
    /// [`DictationError::ChecksumMismatch`] when the bytes aren't the
    /// pinned model, [`DictationError::DownloadCancelled`],
    /// [`DictationError::AlreadyDownloading`] and
    /// [`DictationError::Storage`].
    pub fn download_model(
        &self,
        mut progress: impl FnMut(u64, u64) -> ControlFlow<()>,
    ) -> Result<(), DictationError> {
        platform::check_support()?;
        platform::download(&self.model, &self.path, &mut progress)
    }

    /// Loads the model into memory, if it isn't yet. [`Recording::finish`]
    /// does this itself; calling it ahead, say right after the download or
    /// when a recording starts, takes that second off the first
    /// transcription.
    ///
    /// # Errors
    ///
    /// [`DictationError::ModelMissing`] and
    /// [`DictationError::ModelUnreadable`].
    pub fn load_model(&self) -> Result<(), DictationError> {
        platform::check_support()?;
        self.transcriber.load()
    }

    /// Forgets the loaded model, so a model removed from disk isn't used
    /// again. The next transcription loads it afresh.
    pub fn unload_model(&self) {
        self.transcriber.unload();
    }

    /// The words in `audio`, mono 32-bit float at 16 kHz, trimmed. Loads
    /// the model first if need be. Blocks for the transcription, a few
    /// seconds for a minute of speech.
    ///
    /// # Errors
    ///
    /// [`DictationError::NothingHeard`] for silence, and
    /// [`DictationError::Transcription`],
    /// [`DictationError::ModelMissing`] or
    /// [`DictationError::ModelUnreadable`] from whisper.cpp.
    pub fn transcribe(&self, audio: &[f32]) -> Result<String, DictationError> {
        platform::check_support()?;
        self.transcriber.transcribe(audio)
    }

    /// Starts recording from the default microphone for `app`, as the
    /// desktop's mixer names it. Returns once audio is flowing, within a few
    /// seconds at most.
    ///
    /// # Errors
    ///
    /// [`DictationError::ModelMissing`] before the model is downloaded, and
    /// [`Capture::start`]'s.
    pub fn start(&self, app: &'static str) -> Result<Recording, DictationError> {
        platform::check_support()?;
        if self.model_state() != ModelState::Ready {
            return Err(DictationError::ModelMissing);
        }
        Ok(Recording {
            capture: Capture::start(app)?,
            transcriber: Arc::clone(&self.transcriber),
        })
    }
}

/// One take from the default microphone, kept in memory, without
/// transcribing it. Dropping it stops the capture and throws the audio
/// away.
pub struct Capture {
    inner: microphone::Capture,
}

impl fmt::Debug for Capture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Capture")
            .field("elapsed", &self.elapsed())
            .finish_non_exhaustive()
    }
}

impl Capture {
    /// Starts recording from the default microphone, keeping at most
    /// [`MAX_RECORDING`]. `app` is the recording app's name, which the
    /// desktop's mixer and microphone indicator show. Returns once audio is
    /// flowing, within a few seconds at most.
    ///
    /// # Errors
    ///
    /// [`DictationError::Unsupported`] off Linux and macOS,
    /// [`DictationError::AudioServer`] without `PipeWire`,
    /// [`DictationError::NoMicrophone`] and [`DictationError::Capture`].
    pub fn start(app: &'static str) -> Result<Self, DictationError> {
        Ok(Self {
            inner: microphone::Capture::start(app, MAX_RECORDING)?,
        })
    }

    /// How loud the microphone is right now, from 0 (silence) to 1 (full
    /// scale), on a decibel scale and smoothed so it falls back gently.
    /// Cheap; poll it every frame for a pulsing button.
    #[must_use]
    pub fn level(&self) -> f32 {
        self.inner.level()
    }

    /// How much audio is recorded, which stops growing at
    /// [`MAX_RECORDING`].
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.inner.elapsed()
    }

    /// Whether the recording reached [`MAX_RECORDING`] and keeps no more
    /// audio. The caller should [`finish`](Self::finish) it.
    #[must_use]
    pub fn reached_limit(&self) -> bool {
        self.inner.reached_limit()
    }

    /// Stops recording and returns what was heard, mono 32-bit float at
    /// 16 kHz, for [`Dictation::transcribe`].
    ///
    /// # Errors
    ///
    /// [`DictationError::Capture`] when the microphone went away.
    pub fn finish(self) -> Result<Vec<f32>, DictationError> {
        self.inner.finish()
    }
}

/// One recording in progress. Dropping it stops the capture and throws the
/// audio away.
pub struct Recording {
    capture: Capture,
    transcriber: Arc<platform::Transcriber>,
}

impl fmt::Debug for Recording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recording")
            .field("elapsed", &self.elapsed())
            .finish_non_exhaustive()
    }
}

impl Recording {
    /// How loud the microphone is right now, from 0 (silence) to 1 (full
    /// scale), on a decibel scale and smoothed so it falls back gently.
    /// Cheap; poll it every frame for a pulsing button.
    #[must_use]
    pub fn level(&self) -> f32 {
        self.capture.level()
    }

    /// How much audio is recorded, which stops growing at
    /// [`MAX_RECORDING`].
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.capture.elapsed()
    }

    /// Whether the recording reached [`MAX_RECORDING`] and keeps no more
    /// audio. The UI should [`finish`](Self::finish) it.
    #[must_use]
    pub fn reached_limit(&self) -> bool {
        self.capture.reached_limit()
    }

    /// Stops recording and transcribes what was said, trimmed. Blocks for
    /// the transcription, a few seconds for a minute of speech.
    ///
    /// # Errors
    ///
    /// [`DictationError::Capture`] when the microphone went away,
    /// [`DictationError::NothingHeard`] for a silent recording, and
    /// [`DictationError::Transcription`],
    /// [`DictationError::ModelMissing`] or
    /// [`DictationError::ModelUnreadable`] from whisper.cpp.
    pub fn finish(self) -> Result<String, DictationError> {
        let audio = self.capture.finish()?;
        self.transcriber.transcribe(&audio)
    }
}

#[cfg(test)]
mod tests {
    use super::{Dictation, DictationError, ModelState};

    #[test]
    fn a_new_dictation_keeps_its_model_in_the_directory_it_is_given() {
        let directory = tempfile::tempdir().unwrap();
        let dictation = Dictation::new(directory.path());
        assert_eq!(
            dictation.model_path(),
            directory.path().join(dictation.model().file_name)
        );
        assert_eq!(dictation.model_state(), ModelState::Missing);
    }

    #[test]
    fn recording_needs_the_model_first() {
        let directory = tempfile::tempdir().unwrap();
        let dictation = Dictation::new(directory.path());
        let refused = dictation.start("Concierge").unwrap_err();
        if Dictation::check_support().is_ok() {
            assert!(matches!(refused, DictationError::ModelMissing), "{refused}");
        } else {
            assert!(
                matches!(
                    refused,
                    DictationError::Unsupported | DictationError::UnsupportedProcessor
                ),
                "{refused}"
            );
        }
    }

    #[test]
    fn loading_a_missing_model_says_so() {
        let directory = tempfile::tempdir().unwrap();
        let dictation = Dictation::new(directory.path());
        if Dictation::check_support().is_ok() {
            assert!(matches!(
                dictation.load_model(),
                Err(DictationError::ModelMissing)
            ));
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    #[test]
    fn elsewhere_every_call_reports_unsupported() {
        let directory = tempfile::tempdir().unwrap();
        let dictation = Dictation::new(directory.path());
        assert!(matches!(
            Dictation::check_support(),
            Err(DictationError::Unsupported)
        ));
        assert!(matches!(
            dictation.download_model(|_, _| std::ops::ControlFlow::Continue(())),
            Err(DictationError::Unsupported)
        ));
        assert!(matches!(
            dictation.load_model(),
            Err(DictationError::Unsupported)
        ));
        assert!(matches!(
            dictation.start("Concierge"),
            Err(DictationError::Unsupported)
        ));
    }
}
