//! Dictation's rules, as plain data: what the composer offers after each
//! kind of failure (ADR 0027). `ensemblr_ui::dictation` words the rest.

use ensemblr_dictation::DictationError;

/// What the composer offers once dictation failed with an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Recovery {
    /// The model isn't there: ask to download it.
    Download,
    /// The model is there but can't be read: offer to download it again.
    Redownload,
    /// Something passing: say what and offer to try again.
    Retry,
    /// Nothing went wrong as such: say so gently, with nothing to press.
    Notice,
    /// Another download is running: show its progress.
    Wait,
    /// The user stopped it: nothing to say.
    Quiet,
    /// Dictation can't run here: hide the microphone button.
    Hide,
}

/// What follows `error`.
pub(crate) const fn recovery(error: &DictationError) -> Recovery {
    match error {
        DictationError::ModelMissing => Recovery::Download,
        DictationError::ModelUnreadable { .. } => Recovery::Redownload,
        DictationError::NothingHeard => Recovery::Notice,
        DictationError::AlreadyDownloading => Recovery::Wait,
        DictationError::DownloadCancelled => Recovery::Quiet,
        DictationError::Unsupported
        | DictationError::UnsupportedProcessor
        | DictationError::NoDataDirectory => Recovery::Hide,
        // Microphone, PipeWire, network, checksum, disk and whisper.cpp
        // failures can all pass; anything new is treated the same.
        _ => Recovery::Retry,
    }
}
