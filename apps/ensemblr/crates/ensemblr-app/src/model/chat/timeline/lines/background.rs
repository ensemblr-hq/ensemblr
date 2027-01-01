//! A background task's end, from what the daemon kept of it (ADR 0330): the
//! closed line says what ended, how and for how long, and the open one shows
//! the command, the report and the end of the output.

use std::time::Duration;

use ensemblr_core::harness_activity::{BackgroundKind, BackgroundOutcome, BackgroundOutput};
use ensemblr_core::timeline::KeptRun;
use ensemblr_ui::commands::one_line;
use ensemblr_ui::timeline::{BackgroundEnd, OUTPUT_HEAD, cut};
use gpui::SharedString;

use crate::model::chat::activity::kind_icon;
use crate::strings::chat::activity::cut as cut_note;
use crate::strings::chat::timeline as words;

/// The end of the task `id` of `kind`, called `name`, which went as `outcome`
/// says and reported `summary`, drawn `open` or closed.
///
/// An end recorded before its run was `kept` holds the Harness's whole
/// sentence, so its closed line goes on showing that beside the name.
pub(super) fn end(
    (id, kind, name): (&str, &BackgroundKind, &str),
    (outcome, summary): (&BackgroundOutcome, &str),
    kept: Option<&KeptRun>,
    open: bool,
) -> BackgroundEnd {
    let failed = *outcome == BackgroundOutcome::Failed;
    let summary = summary.trim();
    let said = Some(one_line(summary)).filter(|said| kept.is_none() && !failed && !said.is_empty());
    let shown = [Some(one_line(name)).filter(|name| !name.is_empty()), said]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let (output, output_note) = output(kept.and_then(|kept| kept.output.as_ref()));
    BackgroundEnd {
        icon: kind_icon(kind),
        label: words::background_ended(kind, outcome).into(),
        name_full: name.trim().to_owned().into(),
        name: (!shown.is_empty()).then(|| shown.into()),
        task: words::task_tip(id).into(),
        failed,
        reason: (failed && !summary.is_empty()).then(|| on_one_line(summary)),
        exit: kept
            .and_then(|kept| kept.exit_code)
            .map(|code| words::exit_code(code).into()),
        duration: kept
            .and_then(|kept| kept.duration_ms)
            .map(Duration::from_millis),
        command: kept
            .and_then(|kept| kept.command.clone())
            .map(SharedString::from),
        report: (!summary.is_empty()).then(|| report(summary)),
        output,
        output_note: output_note.map(SharedString::from),
        open,
    }
}

/// `text` with each run of blanks and line breaks as one space.
fn on_one_line(text: &str) -> SharedString {
    text.split_whitespace().collect::<Vec<_>>().join(" ").into()
}

/// The start of `summary`, as much as an opened call shows of its output.
fn report(summary: &str) -> SharedString {
    match cut(summary, OUTPUT_HEAD) {
        (whole, false) => whole.to_owned().into(),
        (start, true) => format!("{start}…").into(),
    }
}

/// What an open line shows of the `kept` output, and what it says about it:
/// that its start was cut, that the task printed nothing, or that nothing was
/// kept.
fn output(kept: Option<&BackgroundOutput>) -> (Option<SharedString>, Option<String>) {
    let Some(output) = kept else {
        return (None, Some(words::NO_OUTPUT_KEPT.get().to_owned()));
    };
    let text = Some(output.text.trim_end()).filter(|text| !text.is_empty());
    let note = if output.truncated {
        Some(cut_note(output.text.len() as u64, output.total_bytes))
    } else {
        text.is_none()
            .then(|| words::PRINTED_NOTHING.get().to_owned())
    };
    (text.map(|text| text.to_owned().into()), note)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shell command called "Run the suite" that ended as `outcome` with
    /// `summary`, and what was `kept` of it.
    fn shell(outcome: &BackgroundOutcome, summary: &str, kept: Option<&KeptRun>) -> BackgroundEnd {
        end(
            ("b1", &BackgroundKind::Shell, "Run the suite"),
            (outcome, summary),
            kept,
            false,
        )
    }

    /// What the line shows of an end that printed `text`, `total` bytes of it.
    fn printed(text: &str, total_bytes: u64, truncated: bool) -> KeptRun {
        KeptRun {
            output: Some(BackgroundOutput {
                text: text.to_owned(),
                total_bytes,
                truncated,
            }),
            ..KeptRun::default()
        }
    }

    #[test]
    fn a_failed_end_says_why_on_the_closed_line() {
        let kept = KeptRun {
            exit_code: Some(101),
            duration_ms: Some(72_000),
            ..KeptRun::default()
        };
        let line = shell(
            &BackgroundOutcome::Failed,
            "The gate\nrejected it",
            Some(&kept),
        );
        assert_eq!(line.label, "The shell command failed");
        assert_eq!(line.name.as_deref(), Some("Run the suite"));
        assert_eq!(line.exit.as_deref(), Some("Exit code 101"));
        assert_eq!(line.reason.as_deref(), Some("The gate rejected it"));
        assert_eq!(line.duration, Some(Duration::from_secs(72)));
        assert!(line.failed);
    }

    #[test]
    fn a_report_stays_off_a_closed_line_unless_the_end_is_an_old_one() {
        let done = BackgroundOutcome::Completed;
        let new = shell(&done, "stream ended", Some(&KeptRun::default()));
        assert_eq!(new.name.as_deref(), Some("Run the suite"));
        assert_eq!(new.reason, None);
        assert_eq!(new.report.as_deref(), Some("stream ended"));

        let old = shell(&done, "line 1\nline 2", None);
        assert_eq!(old.name.as_deref(), Some("Run the suite · line 1 …"));
        assert_eq!(
            old.output_note.as_deref(),
            Some(words::NO_OUTPUT_KEPT.get())
        );
    }

    #[test]
    fn the_output_says_when_it_was_cut_empty_or_never_kept() {
        let shown = |kept: &KeptRun| {
            let line = shell(&BackgroundOutcome::Completed, "", Some(kept));
            (line.output, line.output_note)
        };
        assert_eq!(
            shown(&printed("one\ntwo\n", 8, false)),
            (Some("one\ntwo".into()), None)
        );
        assert_eq!(
            shown(&printed("two\n", 3_145_728, true)),
            (
                Some("two".into()),
                Some("Showing the last 4 B of 3 MB.".into())
            )
        );
        assert_eq!(
            shown(&printed("two\n", 4, true)),
            (
                Some("two".into()),
                Some("Showing only the end of the output.".into())
            )
        );
        assert_eq!(
            shown(&printed("\n\n", 8, true)),
            (None, Some("Showing the last 2 B of 8 B.".into()))
        );
        assert_eq!(
            shown(&printed("", 0, false)),
            (None, Some("It printed nothing.".into()))
        );
        assert_eq!(
            shown(&KeptRun::default()),
            (None, Some("No output was kept.".into()))
        );
    }

    #[test]
    fn a_script_for_a_name_keeps_to_one_line() {
        let line = end(
            ("7", &BackgroundKind::Shell, "set -e\njust build\njust test"),
            (&BackgroundOutcome::Completed, ""),
            Some(&KeptRun::default()),
            false,
        );
        assert_eq!(line.name.as_deref(), Some("set -e …"));
        assert_eq!(line.name_full, "set -e\njust build\njust test");
    }
}
