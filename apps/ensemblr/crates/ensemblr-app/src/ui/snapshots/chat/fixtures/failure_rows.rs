//! The rows of phase 23's failure scenes: every code in groups, the refused
//! tools, the Harness's notices and a rate limit with its Continue at reset.

use ensemblr_core::failure::{ConnectorTrouble, ContinueBy};
use ensemblr_core::permission::RefuseReason;
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineSeq, TurnFailure};

use super::{NOW, alone, entry, errors, prompt};
use crate::model::chat::timeline::Row;

/// How many codes a scene shows at once: the rest are in its siblings.
pub(crate) const GROUP: usize = 5;

/// The sequence numbers of the rows that carry a detail, to open.
pub(crate) const DETAIL_OPEN: [TimelineSeq; 3] = [TimelineSeq(2), TimelineSeq(4), TimelineSeq(6)];

/// Each failure row of [`errors::codes`] in group `group` of [`GROUP`].
pub(crate) fn codes_rows(group: usize) -> Vec<Row> {
    errors::failure_entries()
        .into_iter()
        .skip(group * GROUP)
        .take(GROUP)
        .map(alone)
        .collect()
}

/// One refused tool for every reason a refusal has.
pub(crate) fn refused_rows() -> Vec<Row> {
    [
        RefuseReason::ReadOnly,
        RefuseReason::PlanMode,
        RefuseReason::Afk,
        RefuseReason::Unvouched,
    ]
    .into_iter()
    .zip(1_u64..)
    .map(|(reason, n)| {
        alone(entry(
            n * 2,
            u32::try_from(n).unwrap_or(1),
            EntryKind::ToolRefused {
                request: format!("perm-{n}"),
                tool: "Bash".to_owned(),
                reason,
            },
        ))
    })
    .collect()
}

/// Every notice Phase 23 adds, in rows.
pub(crate) fn notice_rows() -> Vec<Row> {
    errors::notice_entries(2).into_iter().map(alone).collect()
}

/// The notice that a queued planning message wasn't sent because the plan tool
/// isn't connected, after a short one in turn 1.
pub(crate) fn plan_tool_notice_rows() -> Vec<Row> {
    [
        SessionNotice::Compacted,
        SessionNotice::PlanToolDisconnected,
    ]
    .into_iter()
    .zip(2_u64..)
    .map(|(notice, seq)| {
        let detail = None;
        alone(entry(seq, 1, EntryKind::Notice { notice, detail }))
    })
    .collect()
}

/// Eight claude.ai Connectors a Harness reports signed out as it starts,
/// one notice each in turn 1, from sequence 2.
pub(crate) fn signed_out_connector_rows() -> Vec<Row> {
    [
        "Dropbox",
        "Docusign",
        "Notion",
        "monday.com",
        "Intercom",
        "Canva",
        "Box",
        "Atlassian",
    ]
    .into_iter()
    .zip(2_u64..)
    .map(|(name, seq)| {
        alone(entry(
            seq,
            1,
            EntryKind::Notice {
                notice: SessionNotice::ConnectorDown {
                    name: format!("claude.ai {name}"),
                    trouble: ConnectorTrouble::NeedsSignIn,
                },
                detail: None,
            },
        ))
    })
    .collect()
}

/// A rate limit with a known reset after a prompt, and when `sent` the
/// prompt the daemon sent at the reset, armed by `by`.
pub(crate) fn continue_rows(sent: Option<ContinueBy>) -> Vec<Row> {
    let mut rows = vec![
        prompt(1, 1, "Bench the switch time with 50 workspaces open."),
        alone(entry(
            2,
            1,
            EntryKind::Failure {
                failure: TurnFailure::RateLimit {
                    resets_at: Some(NOW + ((60 + 42) * 60 + 10) * 1_000),
                },
                detail: None,
            },
        )),
    ];
    if let Some(by) = sent {
        rows.push(alone(entry(
            3,
            2,
            EntryKind::UserPrompt {
                text: ensemblr_core::failure::CONTINUE_MESSAGE.to_owned(),
                steered: false,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: None,
                prompt_id: None,
                continued_by: Some(by),
            },
        )));
    }
    rows
}
