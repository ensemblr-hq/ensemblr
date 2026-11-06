//! The user's prompts among the history's rows, as the timeline's rail
//! ticks them: each with its row, and the start of Claude's reply to it.

use concierge_client::Author;
use ensemblr_ui::timeline::rail::RailPrompt;

use super::Row;
use crate::model::timeline::{Item, Timeline};

/// Every prompt in `rows`, in order: the user's messages, those on their
/// way and those held for another Machine's turn. A prompt's reply is
/// Claude's first message after it, before the next prompt.
pub(crate) fn rail_prompts(rows: &[Row], timeline: &Timeline) -> Vec<RailPrompt> {
    let mut prompts: Vec<(usize, &str, Option<&str>)> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let item = match row {
            Row::Item { item, .. } => timeline.items().get(*item),
            Row::Pending { id, .. } => {
                if let Some(pending) = timeline.pending().iter().find(|pending| pending.id == *id) {
                    prompts.push((index, &pending.text, None));
                }
                continue;
            }
            Row::Held { text, .. } => {
                prompts.push((index, text, None));
                continue;
            }
            _ => continue,
        };
        match item {
            Some(Item::Message {
                author: Author::User,
                text,
                ..
            }) => prompts.push((index, text, None)),
            Some(Item::Message {
                author: Author::Claude,
                text,
                ..
            }) => {
                if let Some(last) = prompts.last_mut().filter(|last| last.2.is_none()) {
                    last.2 = Some(text);
                }
            }
            _ => {}
        }
    }
    prompts
        .into_iter()
        .map(|(row, prompt, reply)| RailPrompt::new(row, prompt, reply.unwrap_or_default()))
        .collect()
}
