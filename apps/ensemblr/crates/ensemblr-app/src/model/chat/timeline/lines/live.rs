//! The live row's lines: what the Harness is still writing (answer text as
//! it grows, a thought's last sentence, a call's input as it streams), then
//! the working row, the last line while a turn runs: what is under way and
//! for how long, the only thing in the column that moves.

use std::path::Path;
use std::time::Duration;

use ensemblr_client::{LiveKind, SessionState};
use ensemblr_ui::timeline::{Answer, Entry, Line, Thinking, ToolKind, Working};
use gpui::SharedString;
use serde_json::Value;

use super::{Source, calls};
use crate::strings::chat::timeline as words;

/// A block still being written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LiveBlock<'a> {
    /// What it holds.
    pub(crate) kind: &'a LiveKind,
    /// The end of its text so far.
    pub(crate) tail: &'a SharedString,
}

/// What the working row says.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UnderWay<'a> {
    /// Where the Session is.
    pub(crate) state: SessionState,
    /// The kind of the call that runs, when one does.
    pub(crate) call: Option<&'a ToolKind>,
    /// For how long the turn has run.
    pub(crate) elapsed: Option<Duration>,
}

/// The live row's lines: `blocks`, then the working row while `under_way`.
pub(crate) fn live_lines(
    blocks: &[LiveBlock<'_>],
    under_way: Option<UnderWay<'_>>,
    root: Option<&Path>,
) -> Vec<Line> {
    let streamed = blocks.iter().enumerate().map(|(index, block)| {
        let id = Source::Live(index).id(format!("l{index}"));
        let entry = match block.kind {
            LiveKind::Text => Entry::Answer(Answer {
                markdown: block.tail.clone(),
                streaming: true,
                ..Answer::default()
            }),
            LiveKind::Thinking => Entry::Thinking(Thinking {
                text: block.tail.clone(),
                streaming: true,
                ..Thinking::default()
            }),
            LiveKind::ToolInput { tool, .. } => {
                let input = serde_json::from_str::<Value>(block.tail)
                    .unwrap_or_else(|_| calls::partial_input(block.tail));
                Entry::Tool(calls::said(tool, &input, root).call)
            }
        };
        Line::new(id, entry)
    });
    let last = blocks.last().map(|block| block.kind);
    // A permission request that waits says so on its call's line, with
    // how long it has waited; the working row would say it twice.
    let under_way = under_way.filter(|under_way| under_way.state != SessionState::AwaitingApproval);
    let working = under_way.map(|under_way| {
        Line::new(
            Source::Other.id("working"),
            Entry::Working(working(under_way, last)),
        )
    });
    streamed.chain(working).collect()
}

/// The working row, while `under_way`, the newest block being `last`.
fn working(under_way: UnderWay<'_>, last: Option<&LiveKind>) -> Working {
    let (label, needs_you): (SharedString, bool) = match (under_way.state, last) {
        (SessionState::AwaitingAnswer, _) => (words::WAITING_ANSWER.into(), true),
        (_, Some(LiveKind::Text)) => (words::WRITING.into(), false),
        (_, Some(LiveKind::Thinking)) => (words::THINKING.into(), false),
        (_, Some(LiveKind::ToolInput { .. })) => (words::PREPARING.into(), false),
        (_, None) => (doing(under_way.call), false),
    };
    Working {
        label,
        elapsed: under_way.elapsed,
        needs_you,
        elsewhere: false,
    }
}

/// What a call of `kind` doing its work is, in words.
fn doing(kind: Option<&ToolKind>) -> SharedString {
    match kind {
        Some(ToolKind::Shell) => words::RUNNING_COMMAND.into(),
        Some(ToolKind::Read) => words::READING.into(),
        Some(ToolKind::Write | ToolKind::Edit) => words::EDITING.into(),
        Some(ToolKind::Search) => words::SEARCHING.into(),
        Some(ToolKind::Web) => words::ON_THE_WEB.into(),
        Some(ToolKind::Mcp { server }) => words::using(server).into(),
        Some(ToolKind::SubAgent) => words::SUBAGENT_AT_WORK.into(),
        Some(ToolKind::Tasks | ToolKind::Worktree | ToolKind::Control { .. } | ToolKind::Other)
        | None => words::WORKING.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ensemblr_client::{LiveKind, SessionState};
    use ensemblr_ui::timeline::{CallState, Entry, ToolKind};
    use gpui::SharedString;

    use super::{LiveBlock, UnderWay, live_lines};

    #[test]
    fn a_streaming_call_runs_and_the_working_row_says_what_is_under_way() {
        let kind = LiveKind::ToolInput {
            tool: "Bash".to_owned(),
            call: "c".to_owned(),
        };
        let tail = SharedString::from(r#"{"command": "cargo te"#);
        let lines = live_lines(
            &[LiveBlock {
                kind: &kind,
                tail: &tail,
            }],
            Some(UnderWay {
                state: SessionState::Running,
                call: None,
                elapsed: Some(Duration::from_secs(55)),
            }),
            None,
        );
        let Entry::Tool(call) = &lines[0].entry else {
            panic!("not a call: {:?}", lines[0].entry);
        };
        assert_eq!(
            (call.verb.as_ref(), call.state.clone()),
            ("Bash", CallState::Running)
        );
        assert_eq!(call.target.as_deref(), Some("cargo te"));
        let Entry::Working(working) = &lines[1].entry else {
            panic!("no working row");
        };
        assert_eq!(working.elapsed, Some(Duration::from_secs(55)));
    }

    #[test]
    fn the_working_row_names_the_call_that_runs_or_what_waits() {
        let row = |state, call| {
            let lines = live_lines(
                &[],
                Some(UnderWay {
                    state,
                    call,
                    elapsed: None,
                }),
                None,
            );
            match &lines[0].entry {
                Entry::Working(working) => (working.label.to_string(), working.needs_you),
                other => panic!("not the working row: {other:?}"),
            }
        };
        assert_eq!(
            row(SessionState::Running, Some(&ToolKind::Shell)),
            ("Running a command".to_owned(), false)
        );
        assert_eq!(
            row(SessionState::AwaitingAnswer, None),
            ("Waiting for your answer".to_owned(), true)
        );
    }

    #[test]
    fn a_waiting_permission_request_draws_no_working_row() {
        let lines = live_lines(
            &[],
            Some(UnderWay {
                state: SessionState::AwaitingApproval,
                call: None,
                elapsed: Some(Duration::from_secs(5)),
            }),
            None,
        );
        assert!(lines.is_empty(), "{lines:?}");
    }
}
