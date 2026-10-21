//! The files a user's message mentions with "@" show under it as chips,
//! after its Attachments, the way the daemon recorded them (ADR 0059).

use concierge_client::{Author, EntryKind, TaskStatus};
use gpui::TestAppContext;

use super::{attach, draw, entry, task_view};
use crate::model::timeline::Item;

#[gpui::test]
fn a_users_message_shows_what_it_mentions_as_chips_after_its_attachments(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    let files = kept.files.path();
    let receipt = files.join("receipt.pdf");
    let notes = files.join("notes.md");
    std::fs::write(&receipt, "%PDF").unwrap();
    std::fs::write(&notes, "# Notes").unwrap();
    let gone = files.join("gone.csv");
    let history = vec![entry(
        1,
        EntryKind::Message {
            author: Author::User,
            text: "File this with @notes.md and @gone.csv".to_owned(),
            attachments: vec![receipt],
            mentions: vec![notes.clone(), gone.clone()],
            sender: None,
        },
    )];

    attach(&model, history, TaskStatus::Idle, cx);
    draw(cx);

    let mentions = model.read_with(cx, |model, _| match model.timeline().items().first() {
        Some(Item::Message { mentions, .. }) => mentions.clone(),
        _ => Vec::new(),
    });
    assert_eq!(mentions, [notes, gone]);
    let bubble = cx.debug_bounds("user-message-0").unwrap();
    let attachment = cx.debug_bounds("sent-0-0").unwrap();
    let first = cx.debug_bounds("mentioned-0-0").unwrap();
    // A file gone since keeps its chip; its menu says it's gone.
    let second = cx.debug_bounds("mentioned-0-1").unwrap();
    assert!(attachment.top() >= bubble.bottom());
    assert!(first.left() >= attachment.right() || first.top() >= attachment.bottom());
    assert!(second.left() >= first.right() || second.top() >= first.bottom());
}
