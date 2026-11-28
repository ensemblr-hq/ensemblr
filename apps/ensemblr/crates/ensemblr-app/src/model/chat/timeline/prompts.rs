//! The user's prompts as the shared rail ticks them
//! (`ensemblr_ui::timeline::rail`): every one the Session has, each at its
//! row while the window holds it, else above or below the rows by its
//! `seq`, which a jump opens the window at; and the start of the agent's
//! answer to each.

use std::collections::HashSet;

use ensemblr_client::TimelinePrompt;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::timeline::rail::{Place, RailPrompt};

use super::Row;

/// A prompt among the rows: its row, its entry (none while it is on its
/// way), what it says, and the first answer after it.
type Held<'a> = (usize, Option<TimelineSeq>, &'a str, Option<&'a str>);

/// Every prompt of the Session, in order: `recorded`, the daemon's list,
/// oldest first, and those in `rows` it doesn't know yet, a Steer among
/// them, and those on their way. A prompt in `rows` ticks at its row; one
/// they don't hold, above them or below. A prompt's reply is the agent's
/// first block of text after it, before the next prompt, from the rows
/// when they hold it, else from `recorded`; a Subagent's own words are
/// never one.
pub(crate) fn rail_prompts(rows: &[Row], recorded: &[TimelinePrompt]) -> Vec<RailPrompt> {
    let held = held(rows);
    let loaded: HashSet<TimelineSeq> = held.iter().filter_map(|prompt| prompt.1).collect();
    let first = rows.iter().find_map(|row| match row {
        Row::Entry(row) => Some(row.entry.seq),
        _ => None,
    });
    let unloaded = recorded
        .iter()
        .filter(|prompt| !loaded.contains(&prompt.seq));
    let (above, below): (Vec<_>, Vec<_>) =
        unloaded.partition(|prompt| first.is_none_or(|first| prompt.seq < first));
    let tick = |place: fn(u64) -> Place, prompt: &TimelinePrompt| {
        RailPrompt::at(place(prompt.seq.0), &prompt.text, &prompt.reply)
    };
    let rows = held.into_iter().map(|(row, seq, text, reply)| {
        let reply = reply.or_else(|| {
            let seq = seq?;
            let at = recorded
                .binary_search_by_key(&seq, |prompt| prompt.seq)
                .ok()?;
            recorded.get(at).map(|prompt| prompt.reply.as_str())
        });
        RailPrompt::new(row, text, reply.unwrap_or_default())
    });
    above
        .into_iter()
        .map(|prompt| tick(Place::Above, prompt))
        .chain(rows)
        .chain(below.into_iter().map(|prompt| tick(Place::Below, prompt)))
        .collect()
}

/// The prompts `rows` hold, in order.
fn held(rows: &[Row]) -> Vec<Held<'_>> {
    let mut prompts: Vec<Held<'_>> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        match row {
            Row::Pending { message, .. } => prompts.push((index, None, &message.text, None)),
            Row::Entry(row) if row.entry.parent_call.is_none() => match &row.entry.kind {
                EntryKind::UserPrompt { text, .. } => {
                    prompts.push((index, Some(row.entry.seq), text, None));
                }
                EntryKind::Text { text, .. } => {
                    if let Some(last) = prompts.last_mut().filter(|last| last.3.is_none()) {
                        last.3 = Some(text);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    prompts
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ensemblr_client::TimelinePrompt;
    use ensemblr_core::message::Message;
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
    use ensemblr_ui::timeline::rail::Place;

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
                continued_by: None,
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

    fn recorded(seq: u64, text: &str, reply: &str) -> TimelinePrompt {
        TimelinePrompt {
            seq: TimelineSeq(seq),
            text: text.to_owned(),
            reply: reply.to_owned(),
        }
    }

    fn ticked(rows: &[Row], recorded: &[TimelinePrompt]) -> Vec<(Place, String, String)> {
        rail_prompts(rows, recorded)
            .into_iter()
            .map(|prompt| {
                (
                    prompt.place,
                    prompt.title.to_string(),
                    prompt.reply.to_string(),
                )
            })
            .collect()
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
        assert_eq!(
            ticked(&rows, &[]),
            [
                (
                    Place::Row(1),
                    "Fix the band".to_owned(),
                    "Fixed it.".to_owned()
                ),
                (Place::Row(5), "Ship it".to_owned(), String::new()),
                (Place::Row(6), "And the docs".to_owned(), String::new()),
            ]
        );
    }

    #[test]
    fn prompts_the_window_doesnt_hold_tick_above_or_below_its_rows_by_seq() {
        // The window holds entries 40 to 43: the prompt at 41 and its
        // answer's start; the answer to 43 is past its end.
        let rows = vec![
            Row::LoadingOlder,
            row(said(40, "…the end of an older turn.")),
            prompt(41, "Now the dock"),
            row(said(42, "Done.")),
            prompt(43, "And the band"),
        ];
        let all = [
            recorded(1, "Fix the bar", "On it."),
            recorded(20, "Then the tabs", ""),
            recorded(41, "Now the dock", "Done."),
            recorded(43, "And the band", "Looking."),
            recorded(60, "Ship it", "Shipped."),
        ];
        assert_eq!(
            ticked(&rows, &all),
            [
                (
                    Place::Above(1),
                    "Fix the bar".to_owned(),
                    "On it.".to_owned()
                ),
                (Place::Above(20), "Then the tabs".to_owned(), String::new()),
                (Place::Row(2), "Now the dock".to_owned(), "Done.".to_owned()),
                (
                    Place::Row(4),
                    "And the band".to_owned(),
                    "Looking.".to_owned()
                ),
                (
                    Place::Below(60),
                    "Ship it".to_owned(),
                    "Shipped.".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn before_the_window_opens_every_recorded_prompt_ticks_above() {
        let all = [recorded(1, "Fix the bar", ""), recorded(9, "Ship it", "")];
        let places: Vec<_> = ticked(&[Row::Live], &all)
            .into_iter()
            .map(|tick| tick.0)
            .collect();
        assert_eq!(places, [Place::Above(1), Place::Above(9)]);
    }
}
