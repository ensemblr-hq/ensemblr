//! The user's messages before the history has them: pending from the moment
//! they're sent, until the daemon's copy takes their place or it refuses
//! them.

use std::path::PathBuf;

use concierge_client::{Author, EntryKind, TaskStatus, TurnOutcome, Update};

use super::{entry, message, state};
use crate::model::timeline::{Item, Timeline};

/// The daemon's copy of the user's message `text`, written at `sequence`
/// milliseconds, with `files` copied into the Task's Scratch.
fn copy(sequence: u64, text: &str, files: Vec<PathBuf>) -> Update {
    Update::Entry {
        entry: entry(
            sequence,
            EntryKind::Message {
                author: Author::User,
                text: text.to_owned(),
                attachments: files,
                mentions: Vec::new(),
                sender: None,
            },
        ),
    }
}

fn pending_texts(timeline: &Timeline) -> Vec<&str> {
    timeline
        .pending()
        .iter()
        .map(|pending| pending.text.as_str())
        .collect()
}

#[test]
fn a_sent_message_is_pending_until_its_copy_takes_its_place_once() {
    let mut timeline = Timeline::new(
        vec![
            message(1, Author::User, "hi"),
            message(2, Author::Claude, "Hello"),
        ],
        &state(None, vec![]),
    );
    assert!(!timeline.awaits_claude());

    let id = timeline.post("  Plan my week\n", Vec::new(), 10);

    // Trimmed, as the daemon keeps it.
    assert_eq!(pending_texts(&timeline), ["Plan my week"]);
    assert_eq!(timeline.items().len(), 2);
    assert!(timeline.is_posting());
    assert!(timeline.awaits_claude());

    timeline.apply(copy(11, "Plan my week", Vec::new()));

    assert_eq!(pending_texts(&timeline), Vec::<&str>::new());
    assert_eq!(timeline.pending_message(id), None);
    assert_eq!(
        timeline.items().last(),
        Some(&Item::Message {
            author: Author::User,
            text: "Plan my week".to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        })
    );
    assert_eq!(timeline.items().len(), 3);
    // In the history and not yet answered: Claude is still awaited, before
    // the daemon even says the Task works.
    assert!(!timeline.is_posting());
    assert!(timeline.awaits_claude());

    timeline.apply(Update::Status {
        status: TaskStatus::Working,
    });
    assert!(timeline.awaits_claude());
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Completed,
    });
    assert!(!timeline.awaits_claude());
}

#[test]
fn only_a_copy_written_after_the_message_went_with_the_same_text_takes_its_place() {
    let mut timeline = Timeline::default();
    timeline.post("Yes", Vec::new(), 10);

    // The same words, written before it went: another client's.
    timeline.apply(copy(5, "Yes", Vec::new()));
    // Other words, written after.
    timeline.apply(copy(12, "No", Vec::new()));
    assert_eq!(pending_texts(&timeline), ["Yes"]);

    timeline.apply(copy(13, "Yes", Vec::new()));
    assert_eq!(pending_texts(&timeline), Vec::<&str>::new());
    assert_eq!(timeline.items().len(), 3);
}

#[test]
fn a_collaborators_message_with_the_same_words_never_takes_a_pending_ones_place() {
    let mut timeline = Timeline::default();
    timeline.post("Yes", Vec::new(), 10);

    timeline.apply(Update::Entry {
        entry: entry(
            12,
            EntryKind::Message {
                author: Author::User,
                text: "Yes".to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: Some("grace@example.com".to_owned()),
            },
        ),
    });

    assert_eq!(pending_texts(&timeline), ["Yes"]);
}

#[test]
fn a_copy_must_carry_as_many_files_as_the_message_did() {
    let mut timeline = Timeline::default();
    timeline.post("The report", vec![PathBuf::from("/home/me/report.pdf")], 10);

    timeline.apply(copy(11, "The report", Vec::new()));
    assert_eq!(pending_texts(&timeline), ["The report"]);

    // The copy's file is in the Scratch, not where the user picked it.
    timeline.apply(copy(
        12,
        "The report",
        vec![PathBuf::from("/scratch/attachments/report.pdf")],
    ));
    assert_eq!(pending_texts(&timeline), Vec::<&str>::new());
}

#[test]
fn a_refused_message_stays_until_it_goes_again_or_is_withdrawn() {
    let mut timeline = Timeline::default();
    let id = timeline.post("Plan my week", Vec::new(), 10);

    timeline.refuse(id, "The Task is archived.".to_owned());

    let refused = timeline.pending_message(id).unwrap();
    assert_eq!(refused.failed.as_deref(), Some("The Task is archived."));
    assert!(!timeline.is_posting());
    assert!(!timeline.awaits_claude());

    let again = timeline.resend(id).unwrap();
    assert_eq!(again.failed, None);
    assert!(timeline.is_posting());
    // Already on its way: nothing to send again.
    assert!(timeline.resend(id).is_none());

    timeline.refuse(id, "The Task is archived.".to_owned());
    let withdrawn = timeline.withdraw(id).unwrap();
    assert_eq!(withdrawn.text, "Plan my week");
    assert_eq!(pending_texts(&timeline), Vec::<&str>::new());
}

#[test]
fn a_copy_that_comes_after_a_refusal_takes_the_refused_message_away() {
    // The connection broke after the daemon wrote the message: the client
    // says it failed, and the copy still comes.
    let mut timeline = Timeline::default();
    let id = timeline.post("Plan my week", Vec::new(), 10);
    timeline.refuse(id, "lost the connection to the Concierge daemon".to_owned());

    timeline.apply(copy(11, "Plan my week", Vec::new()));

    assert_eq!(pending_texts(&timeline), Vec::<&str>::new());
    assert_eq!(timeline.items().len(), 1);
}

#[test]
fn a_copy_takes_the_place_of_the_message_on_its_way_before_a_refused_one() {
    let mut timeline = Timeline::default();
    let refused = timeline.post("Yes", Vec::new(), 10);
    timeline.refuse(refused, "The Task is archived.".to_owned());
    timeline.post("Yes", Vec::new(), 20);

    timeline.apply(copy(21, "Yes", Vec::new()));

    let left: Vec<u64> = timeline
        .pending()
        .iter()
        .map(|pending| pending.id)
        .collect();
    assert_eq!(left, [refused]);
}

#[test]
fn reading_the_history_again_keeps_the_pending_messages_it_has_no_copy_of() {
    let mut timeline = Timeline::new(vec![message(1, Author::User, "hi")], &state(None, vec![]));
    let refused = timeline.post("Draft a reply", Vec::new(), 10);
    timeline.refuse(refused, "The Task is archived.".to_owned());
    let copied = timeline.post("Plan my week", Vec::new(), 20);

    // The connection dropped; the daemon wrote the message meanwhile.
    timeline.reread(
        vec![
            message(1, Author::User, "hi"),
            message(21, Author::User, "Plan my week"),
        ],
        &state(None, vec![]),
    );

    let left: Vec<u64> = timeline
        .pending()
        .iter()
        .map(|pending| pending.id)
        .collect();
    assert_eq!(left, [refused]);
    assert_eq!(timeline.items().len(), 2);
    // Ids go on counting, so none is given twice.
    assert!(timeline.post("Thanks", Vec::new(), 30) > copied);
}

#[test]
fn the_refused_messages_are_withdrawn_together_and_one_on_its_way_stays() {
    let mut timeline = Timeline::default();
    let refused = timeline.post("Draft a reply", Vec::new(), 10);
    timeline.refuse(refused, "The Task is archived.".to_owned());
    timeline.post("Plan my week", Vec::new(), 20);

    let withdrawn = timeline.withdraw_refused();

    assert_eq!(withdrawn.len(), 1);
    assert_eq!(withdrawn[0].text, "Draft a reply");
    assert_eq!(pending_texts(&timeline), ["Plan my week"]);
}

#[test]
fn a_copy_written_for_an_earlier_try_still_takes_the_refused_message_away() {
    // The first try was written, but the connection broke before its answer
    // came; the retry, made while it was down, failed too.
    let mut timeline = Timeline::default();
    let id = timeline.post("Plan my week", Vec::new(), 10);
    timeline.refuse(id, "lost the connection to the Concierge daemon".to_owned());
    timeline.resend(id);
    timeline.refuse(id, "Can't reach Concierge in the background.".to_owned());

    timeline.reread(
        vec![message(11, Author::User, "Plan my week")],
        &state(None, vec![]),
    );

    assert_eq!(pending_texts(&timeline), Vec::<&str>::new());
    assert_eq!(timeline.items().len(), 1);
}

#[test]
fn the_message_on_its_way_comes_before_the_refused_ones() {
    let mut timeline = Timeline::default();
    let first = timeline.post("Draft a reply", Vec::new(), 10);
    timeline.refuse(first, "The Task is archived.".to_owned());
    let second = timeline.post("Plan my week", Vec::new(), 20);
    timeline.refuse(second, "The Task is archived.".to_owned());
    assert_eq!(pending_texts(&timeline), ["Draft a reply", "Plan my week"]);

    // Sent again, the second goes first; the first keeps its place.
    timeline.resend(second);
    assert_eq!(pending_texts(&timeline), ["Plan my week", "Draft a reply"]);
    timeline.post("Thanks", Vec::new(), 30);
    timeline.refuse(second, "The Task is archived.".to_owned());
    assert_eq!(
        pending_texts(&timeline),
        ["Thanks", "Draft a reply", "Plan my week"]
    );
}
