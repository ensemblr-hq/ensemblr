//! Dictation's rules, as plain data: what the composer offers after each
//! kind of failure, and how it words the time recorded and the download's
//! progress (ADR 0027).

use std::time::Duration;

use concierge_dictation::DictationError;

/// What the composer asks before the first download.
pub(crate) const DOWNLOAD_QUESTION: &str =
    "Download the 78 MB speech model? It stays on this machine.";

/// What the composer says while a recording is transcribed.
pub(crate) const TRANSCRIBING: &str = "Transcribing…";

/// A mebibyte, the unit the download's progress is shown in.
const MIB: u64 = 1024 * 1024;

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

/// The time recorded, as `m:ss`.
pub(crate) fn elapsed_label(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The download's progress, as "12 of 78 MB".
pub(crate) fn progress_label(downloaded: u64, total: u64) -> String {
    let rounded = |bytes: u64| (bytes + MIB / 2) / MIB;
    format!("{} of {} MB", rounded(downloaded), rounded(total))
}

/// The download's progress from 0 to 1.
#[expect(
    clippy::cast_precision_loss,
    reason = "a fraction for a progress bar needs no more than f32 holds"
)]
pub(crate) fn progress_fraction(downloaded: u64, total: u64) -> f32 {
    if total == 0 {
        return 0.;
    }
    (downloaded.min(total) as f32) / (total as f32)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn each_failure_leads_to_what_the_user_can_do_about_it() {
        assert_eq!(recovery(&DictationError::ModelMissing), Recovery::Download);
        assert_eq!(
            recovery(&DictationError::ModelUnreadable {
                path: PathBuf::from("/m.bin")
            }),
            Recovery::Redownload
        );
        assert_eq!(recovery(&DictationError::NoMicrophone), Recovery::Retry);
        assert_eq!(
            recovery(&DictationError::AudioServer("refused".to_owned())),
            Recovery::Retry
        );
        assert_eq!(
            recovery(&DictationError::Capture("unplugged".to_owned())),
            Recovery::Retry
        );
        assert_eq!(
            recovery(&DictationError::Download("timed out".to_owned())),
            Recovery::Retry
        );
        assert_eq!(recovery(&DictationError::ChecksumMismatch), Recovery::Retry);
        assert_eq!(recovery(&DictationError::NothingHeard), Recovery::Notice);
        assert_eq!(
            recovery(&DictationError::AlreadyDownloading),
            Recovery::Wait
        );
        assert_eq!(
            recovery(&DictationError::DownloadCancelled),
            Recovery::Quiet
        );
        for hidden in [
            DictationError::Unsupported,
            DictationError::UnsupportedProcessor,
            DictationError::NoDataDirectory,
        ] {
            assert_eq!(recovery(&hidden), Recovery::Hide);
        }
    }

    #[test]
    fn elapsed_time_reads_as_minutes_and_seconds() {
        assert_eq!(elapsed_label(Duration::ZERO), "0:00");
        assert_eq!(elapsed_label(Duration::from_millis(7_900)), "0:07");
        assert_eq!(elapsed_label(Duration::from_secs(300)), "5:00");
    }

    #[test]
    fn progress_reads_in_whole_megabytes() {
        assert_eq!(progress_label(0, 81_781_811), "0 of 78 MB");
        assert_eq!(progress_label(12 * MIB + 1, 81_781_811), "12 of 78 MB");
        assert!((progress_fraction(50, 100) - 0.5).abs() < f32::EPSILON);
        assert!((progress_fraction(200, 100) - 1.).abs() < f32::EPSILON);
        assert!(progress_fraction(1, 0).abs() < f32::EPSILON);
    }
}
