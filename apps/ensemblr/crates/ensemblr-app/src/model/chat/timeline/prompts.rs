//! The user's prompts among a timeline's rows, as the shared rail ticks
//! them (`ensemblr_ui::timeline::rail`): each with its row, and the start
//! of the agent's answer to it.

use ensemblr_core::timeline::EntryKind;
use ensemblr_ui::timeline::rail::RailPrompt;

use super::Row;

/// Every prompt in `rows`, in order: those recorded, a Steer among them,
/// and those on their way. A prompt's reply is the agent's first block of
/// text after it, before the next prompt; a Subagent's own words are
/// never one.
pub(crate) fn rail_prompts(rows: &[Row]) -> Vec<RailPrompt> {
    let mut prompts: Vec<(usize, &str, Option<&str>)> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        match row {
            Row::Pending { message, .. } => prompts.push((index, &message.text, None)),
            Row::Entry(row) if row.entry.parent_call.is_none() => match &row.entry.kind {
                EntryKind::UserPrompt { text, .. } => prompts.push((index, text, None)),
                EntryKind::Text { text, .. } => {
                    if let Some(last) = prompts.last_mut().filter(|last| last.2.is_none()) {
                        last.2 = Some(text);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    prompts
        .into_iter()
        .map(|(row, prompt, reply)| RailPrompt::new(row, prompt, reply.unwrap_or_default()))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ensemblr_core::message::Message;
    use ensemblr_core::timeline::{EntryKind, TimelineEntry};

    use super::rail_prompts;
    use crate::model::chat::timeline::Row;
    use crate::model::chat::timeline::rows::EntryRow;
    use crate::ui::snapshots::chat::fixtures::entry;

    fn row(entry: TimelineEntry) -> Row {
        Row::Entry(Arc::new(EntryRow {
            entry,
            followers: Vec::new(),
            steps: Vec::new(),
        }))
    }

    fn prompt(seq: u64, text: &str) -> Row {
        row(entry(
            seq,
            1,
            EntryKind::UserPrompt {
                text: text.to_owned(),
                steered: false,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: None,
                prompt_id: None,
            },
        ))
    }

    fn said(seq: u64, text: &str) -> TimelineEntry {
        entry(
            seq,
            1,
            EntryKind::Text {
                text: text.to_owned(),
                incomplete: false,
            },
        )
    }

    #[test]
    fn each_prompt_ticks_at_its_row_with_the_first_answer_after_it() {
        let subagent = TimelineEntry {
            parent_call: Some("c1".to_owned()),
            ..said(3, "a Subagent's words")
        };
        let rows = vec![
            Row::LoadingOlder,
            prompt(1, "Fix the band"),
            row(subagent),
            row(said(4, "Fixed it.")),
            row(said(5, "Anything else?")),
            prompt(6, "Ship it"),
            Row::Pending {
                id: 1,
                message: Message {
                    text: "And the docs".to_owned(),
                    tokens: Vec::new(),
                    tray: Vec::new(),
                },
                state: crate::model::chat::echo::EchoState::Sending,
            },
            Row::Live,
        ];
        let ticked: Vec<_> = rail_prompts(&rows)
            .into_iter()
            .map(|prompt| {
                (
                    prompt.row,
                    prompt.title.to_string(),
                    prompt.reply.to_string(),
                )
            })
            .collect();
        assert_eq!(
            ticked,
            [
                (1, "Fix the band".to_owned(), "Fixed it.".to_owned()),
                (5, "Ship it".to_owned(), String::new()),
                (6, "And the docs".to_owned(), String::new()),
            ]
        );
    }
}
