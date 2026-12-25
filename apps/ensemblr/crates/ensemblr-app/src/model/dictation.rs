//! Dictation's rules, as plain data (ADR 0142): what went wrong, from the
//! microphone here or from the daemon's speech model, and what the
//! composer and Settings offer after each.

use ensemblr_client::{ClientError, DictationProblem, Failure};
use ensemblr_dictation::DictationError;

use crate::strings::tr;

/// What went wrong with a dictation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// The daemon's code: the model, its download or the transcription.
    Daemon(DictationProblem),
    /// No microphone answered.
    NoMicrophone,
    /// `PipeWire` couldn't be reached.
    AudioServer,
    /// The recording stopped on its own.
    MicrophoneStopped,
    /// The daemon didn't answer.
    Unreachable,
}

impl Trouble {
    /// What the microphone's `error` was.
    pub(crate) const fn of_capture(error: &DictationError) -> Self {
        match error {
            DictationError::NoMicrophone => Self::NoMicrophone,
            DictationError::AudioServer(_) => Self::AudioServer,
            DictationError::Unsupported => Self::Daemon(DictationProblem::Unsupported),
            DictationError::UnsupportedProcessor => {
                Self::Daemon(DictationProblem::UnsupportedProcessor)
            }
            _ => Self::MicrophoneStopped,
        }
    }

    /// What the daemon's `error` was.
    pub(crate) const fn of_client(error: &ClientError) -> Self {
        match error {
            ClientError::Daemon(Failure::Dictation { problem }) => Self::Daemon(*problem),
            _ => Self::Unreachable,
        }
    }
}

/// What the composer offers once dictation failed.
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
    /// Dictation can't run here: hide the microphone button.
    Hide,
}

/// What follows `trouble`.
pub(crate) const fn recovery(trouble: Trouble) -> Recovery {
    match trouble {
        Trouble::Daemon(DictationProblem::ModelMissing) => Recovery::Download,
        Trouble::Daemon(DictationProblem::ModelUnreadable) => Recovery::Redownload,
        Trouble::Daemon(DictationProblem::NothingHeard) => Recovery::Notice,
        Trouble::Daemon(DictationProblem::Unsupported | DictationProblem::UnsupportedProcessor) => {
            Recovery::Hide
        }
        _ => Recovery::Retry,
    }
}

/// The label of the button that tries again after `recovery`, if one does.
pub(crate) fn retry_label(recovery: Recovery) -> Option<&'static str> {
    match recovery {
        Recovery::Retry => Some(tr("dictation-try-again")),
        Recovery::Redownload => Some(tr("dictation-download-again")),
        Recovery::Download | Recovery::Notice | Recovery::Hide => None,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ClientError, DictationProblem, Failure};
    use ensemblr_dictation::DictationError;

    use super::Trouble;

    #[test]
    fn a_microphone_error_and_a_daemon_refusal_name_their_trouble() {
        assert_eq!(
            Trouble::of_capture(&DictationError::NoMicrophone),
            Trouble::NoMicrophone
        );
        assert_eq!(
            Trouble::of_capture(&DictationError::Capture("unplugged".to_owned())),
            Trouble::MicrophoneStopped
        );
        let refused = ClientError::Daemon(Failure::Dictation {
            problem: DictationProblem::NothingHeard,
        });
        assert_eq!(
            Trouble::of_client(&refused),
            Trouble::Daemon(DictationProblem::NothingHeard)
        );
        assert_eq!(
            Trouble::of_client(&ClientError::Daemon(Failure::Internal)),
            Trouble::Unreachable
        );
    }
}
