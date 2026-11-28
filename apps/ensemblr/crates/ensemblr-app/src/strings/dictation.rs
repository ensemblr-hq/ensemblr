//! Dictation's words (ADR 0142): what each trouble says, and the speech
//! model's row in Settings › Integrations. The composer's own words are
//! the shared part's, `ensemblr_ui::dictation`, the same as Concierge's.

use ensemblr_client::DictationProblem;
use ensemblr_lang::Msg;
use ensemblr_ui::dictation::{progress_label, size_label};

use crate::model::dictation::Trouble;
use crate::strings::{msg, tr, tr_with};

/// What `trouble` says, and what the user can do about it.
pub(crate) fn trouble(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::Daemon(problem) => problem_words(problem),
        Trouble::NoMicrophone => tr("dictation-trouble-no-microphone"),
        Trouble::AudioServer => tr("dictation-trouble-audio-server"),
        Trouble::MicrophoneStopped => tr("dictation-trouble-microphone-stopped"),
        Trouble::Unreachable => tr("dictation-trouble-unreachable"),
    }
}

/// What the daemon's `problem` says, and what the user can do about it.
fn problem_words(problem: DictationProblem) -> &'static str {
    match problem {
        DictationProblem::Unsupported => tr("dictation-problem-unsupported"),
        DictationProblem::UnsupportedProcessor => tr("dictation-problem-unsupported-processor"),
        DictationProblem::ModelMissing => tr("dictation-problem-model-missing"),
        DictationProblem::ModelUnreadable => tr("dictation-problem-model-unreadable"),
        DictationProblem::Network => tr("dictation-problem-network"),
        DictationProblem::Damaged => tr("dictation-problem-damaged"),
        DictationProblem::Storage => tr("dictation-problem-storage"),
        DictationProblem::Transcription => tr("dictation-problem-transcription"),
        DictationProblem::NothingHeard => tr("dictation-problem-nothing-heard"),
        DictationProblem::BadAudio => tr("dictation-problem-bad-audio"),
    }
}

/// The speech model's row's label.
pub(crate) const MODEL: Msg = msg("dictation-model");

/// The row's line when the model isn't downloaded.
pub(crate) fn missing(size: u64) -> String {
    tr_with(
        "dictation-model-missing",
        &[("size", size_label(size).into())],
    )
}

/// The row's line while a download stopped part way.
pub(crate) fn partial(downloaded: u64, size: u64) -> String {
    tr_with(
        "dictation-model-partial",
        &[("progress", progress_label(downloaded, size).into())],
    )
}

/// The row's line while it downloads.
pub(crate) fn downloading(downloaded: u64, size: u64) -> String {
    tr_with(
        "dictation-model-downloading",
        &[("progress", progress_label(downloaded, size).into())],
    )
}

/// The row's line once the model is in place.
pub(crate) fn ready(size: u64) -> String {
    tr_with(
        "dictation-model-ready",
        &[("size", size_label(size).into())],
    )
}

/// The row's line while the daemon hasn't said.
pub(crate) const CHECKING: Msg = msg("dictation-checking");

/// Downloads the model.
pub(crate) const DOWNLOAD: Msg = msg("dictation-download");
/// Resumes a download that stopped.
pub(crate) const RESUME: Msg = msg("dictation-resume");
/// Stops the download.
pub(crate) const CANCEL: Msg = msg("dictation-cancel");
/// Deletes the model.
pub(crate) const REMOVE: Msg = msg("dictation-remove");
/// Tries the download again.
pub(crate) const TRY_AGAIN: Msg = msg("dictation-try-again");

/// The tooltip on Remove.
pub(crate) const REMOVE_TIP: Msg = msg("dictation-remove-tip");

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
