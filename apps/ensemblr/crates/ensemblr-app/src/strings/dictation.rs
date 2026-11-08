//! Dictation's words (ADR 0142): what each trouble says, and the speech
//! model's row in Settings › Integrations. The composer's own words are
//! the shared part's, `ensemblr_ui::dictation`, the same as Concierge's.

use ensemblr_client::DictationProblem;
use ensemblr_ui::dictation::{progress_label, size_label};

use crate::model::dictation::Trouble;

/// What `trouble` says, and what the user can do about it.
pub(crate) const fn trouble(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::Daemon(problem) => problem_words(problem),
        Trouble::NoMicrophone => {
            "No microphone is available. Connect one, or pick an input device in your sound \
             settings, and try again."
        }
        Trouble::AudioServer => {
            "Couldn't connect to PipeWire. Dictation records through PipeWire; check that it's \
             running in your login session."
        }
        Trouble::MicrophoneStopped => {
            "The recording stopped. Check that the microphone is still connected, and try again."
        }
        Trouble::Unreachable => {
            "Ensemblr's daemon didn't answer, so the recording wasn't transcribed. \
             Try again."
        }
    }
}

const fn problem_words(problem: DictationProblem) -> &'static str {
    match problem {
        DictationProblem::Unsupported => "Dictation isn't available on this computer.",
        DictationProblem::UnsupportedProcessor => {
            "Dictation needs a processor with AVX2, which this one doesn't have. Every Intel \
             Core and AMD Ryzen processor from 2015 on has it."
        }
        DictationProblem::ModelMissing => "The speech model isn't downloaded yet.",
        DictationProblem::ModelUnreadable => {
            "The speech model couldn't be loaded. Download it again to replace it."
        }
        // The row under it already says the download resumes.
        DictationProblem::Network => {
            "Couldn't download the speech model. Check your connection and try again."
        }
        DictationProblem::Damaged => {
            "The downloaded speech model was damaged on the way, so it was deleted. Try the \
             download again."
        }
        DictationProblem::Storage => {
            "Couldn't write the speech model to Ensemblr's data folder. Check that the disk \
             has room."
        }
        DictationProblem::Transcription => "Couldn't transcribe the recording. Try again.",
        DictationProblem::NothingHeard => {
            "Didn't hear anything. Check that the right microphone is selected and isn't muted."
        }
        DictationProblem::BadAudio => "The recording couldn't be read. Try again.",
    }
}

/// The speech model's row's label.
pub(crate) const MODEL: &str = "Speech model";

/// The row's line when the model isn't downloaded.
pub(crate) fn missing(size: u64) -> String {
    format!(
        "Whisper base, English, {}. It downloads once and turns speech into text on this \
         computer; audio never leaves it.",
        size_label(size)
    )
}

/// The row's line while a download stopped part way.
pub(crate) fn partial(downloaded: u64, size: u64) -> String {
    format!(
        "Partly downloaded, {}. The download resumes where it stopped.",
        progress_label(downloaded, size)
    )
}

/// The row's line while it downloads.
pub(crate) fn downloading(downloaded: u64, size: u64) -> String {
    format!("Downloading… {}", progress_label(downloaded, size))
}

/// The row's line once the model is in place.
pub(crate) fn ready(size: u64) -> String {
    format!(
        "Downloaded, {}. Dictation works offline on this computer.",
        size_label(size)
    )
}

/// The row's line while the daemon hasn't said.
pub(crate) const CHECKING: &str = "Checking the speech model…";

/// The row's buttons.
pub(crate) const DOWNLOAD: &str = "Download";
/// Resumes a download that stopped.
pub(crate) const RESUME: &str = "Resume";
/// Stops the download.
pub(crate) const CANCEL: &str = "Cancel";
/// Deletes the model.
pub(crate) const REMOVE: &str = "Remove";
/// Tries the download again.
pub(crate) const TRY_AGAIN: &str = "Try again";

/// The tooltip on Remove.
pub(crate) const REMOVE_TIP: &str = "Delete the speech model from this computer";

#[cfg(test)]
mod tests {
    use ensemblr_client::DictationProblem;

    use super::{missing, partial, ready, trouble};
    use crate::model::dictation::Trouble;

    #[test]
    fn every_trouble_says_something_that_ends_a_sentence() {
        let problems = [
            DictationProblem::Unsupported,
            DictationProblem::UnsupportedProcessor,
            DictationProblem::ModelMissing,
            DictationProblem::ModelUnreadable,
            DictationProblem::Network,
            DictationProblem::Damaged,
            DictationProblem::Storage,
            DictationProblem::Transcription,
            DictationProblem::NothingHeard,
            DictationProblem::BadAudio,
        ];
        let troubles = problems.into_iter().map(Trouble::Daemon).chain([
            Trouble::NoMicrophone,
            Trouble::AudioServer,
            Trouble::MicrophoneStopped,
            Trouble::Unreachable,
        ]);
        for each in troubles {
            assert!(trouble(each).ends_with('.'), "{each:?}");
        }
    }

    #[test]
    fn the_model_row_says_its_size_in_megabytes() {
        assert!(missing(81_781_811).contains("78 MB"));
        assert!(partial(12 * 1024 * 1024, 81_781_811).contains("12 of 78 MB"));
        assert!(ready(81_781_811).contains("78 MB"));
    }
}
