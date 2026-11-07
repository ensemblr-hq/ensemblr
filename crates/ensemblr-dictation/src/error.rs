//! What can go wrong with dictation, in words the UI shows as they are.

use std::io;
use std::path::PathBuf;

/// Why dictation couldn't record, download its model or transcribe.
///
/// Every message names what happened and, where there is one, what the user
/// can do about it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DictationError {
    /// Dictation runs on Linux and macOS only.
    #[error("Dictation isn't available on this platform.")]
    Unsupported,
    /// The speech model is built for processors with AVX2, FMA and F16C.
    #[error(
        "Dictation needs a processor with AVX2, which this one doesn't have. Every Intel Core \
         and AMD Ryzen processor from 2015 on has it."
    )]
    UnsupportedProcessor,
    /// Neither `XDG_DATA_HOME` nor `HOME` names a directory.
    #[error(
        "Neither XDG_DATA_HOME nor HOME is set to an absolute path, so there's nowhere to keep \
         the speech model."
    )]
    NoDataDirectory,
    /// `PipeWire` isn't running, or refused the connection.
    #[error(
        "Couldn't connect to PipeWire ({0}). Dictation records through PipeWire; check that it's \
         running in your session."
    )]
    AudioServer(String),
    /// `PipeWire` runs but no microphone answered.
    #[error(
        "No microphone is available. Connect one, or pick an input device in your sound \
         settings, and try again."
    )]
    NoMicrophone,
    /// The recording stopped on its own, say because the microphone was
    /// unplugged.
    #[error("The recording stopped: {0}")]
    Capture(String),
    /// [`Dictation::download_model`](crate::Dictation::download_model) hasn't
    /// finished yet.
    #[error("The speech model isn't downloaded yet.")]
    ModelMissing,
    /// The model's file is there but whisper.cpp can't read it.
    #[error(
        "The speech model at {} couldn't be loaded. Download it again to replace it.",
        path.display()
    )]
    ModelUnreadable {
        /// The model's file.
        path: PathBuf,
    },
    /// The download failed on the way. The part already downloaded is kept,
    /// and the next attempt resumes from it.
    #[error(
        "Couldn't download the speech model: {0}. Check your connection and try again; the \
         download resumes where it stopped."
    )]
    Download(String),
    /// What arrived isn't the pinned model. The file is deleted.
    #[error(
        "The downloaded speech model was damaged on the way (its checksum doesn't match), so it \
         was deleted. Try the download again."
    )]
    ChecksumMismatch,
    /// The progress callback asked the download to stop. The part already
    /// downloaded is kept.
    #[error("The speech model's download was stopped.")]
    DownloadCancelled,
    /// Another download of the same model is running, in this process or
    /// another.
    #[error("The speech model is already downloading.")]
    AlreadyDownloading,
    /// A file under the model's directory couldn't be read or written.
    #[error("Couldn't use {}: {source}", path.display())]
    Storage {
        /// The file or directory.
        path: PathBuf,
        /// What the system said.
        source: io::Error,
    },
    /// whisper.cpp failed on the recording.
    #[error("Couldn't transcribe the recording: {0}")]
    Transcription(String),
    /// The recording held nothing louder than silence, or Whisper found no
    /// words in it.
    #[error("Didn't hear anything. Check that the right microphone is selected and isn't muted.")]
    NothingHeard,
}

impl DictationError {
    /// A [`DictationError::Storage`] for `path`.
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "macos")),
        expect(dead_code, reason = "Linux and macOS only")
    )]
    pub(crate) fn storage(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Storage { path, source }
    }
}
