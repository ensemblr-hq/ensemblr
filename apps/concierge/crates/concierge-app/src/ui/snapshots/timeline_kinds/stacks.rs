//! Sub-agent cards that sit back to back, as one grouped block: three of
//! them, as the owner's Council rounds were, and two with the second
//! opened to its steps, which ends the block above them.

use std::time::Duration;

use ensemblr_ui::timeline::{CallState, Entry, Line, SubAgent};

use super::fixtures::{every_kind, line};

/// The card of Council round `round`, `stacked` when another follows it.
fn round(round: u32, (steps, secs): (usize, u64), open: bool, stacked: bool) -> Line {
    line(
        &format!("r{round}"),
        Entry::SubAgent(SubAgent {
            asked: format!("Council r{round}: Claude member").into(),
            kind: Some("general-purpose".into()),
            mark: None,
            steps,
            took: Some(Duration::from_secs(secs)),
            state: CallState::Done,
            open,
            stacked,
            stoppable: false,
        }),
    )
}

/// Three rounds back to back.
pub(super) fn three() -> Vec<Line> {
    vec![
        round(1, (40, 479), false, true),
        round(2, (42, 459), false, true),
        round(3, (41, 600), false, false),
    ]
}

/// Two rounds back to back, the second opened to its first steps.
pub(super) fn two_one_open() -> Vec<Line> {
    let mut lines = vec![
        round(1, (40, 479), false, true),
        round(2, (42, 459), true, false),
    ];
    lines.extend(
        every_kind(&CallState::Done)
            .into_iter()
            .take(2)
            .map(Line::as_step),
    );
    lines
}
