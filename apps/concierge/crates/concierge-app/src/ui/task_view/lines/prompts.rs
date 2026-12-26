//! The user's messages as prompts: those in the history, the one on its
//! way, those the daemon refused with the ways to get them out again, and
//! those held for another Machine's turn (ADR 0052, 0077).

use crate::model::rows::Fold;
use std::path::PathBuf;

use ensemblr_ui::file_icon::file_at;
use ensemblr_ui::timeline::{
    Attachment, ChoiceStyle, Entry, Id, Line, Prompt, PromptState, Recovery,
};
use gpui::{App, Entity};

use crate::model::harness::wont_reach_unmapped;
use crate::model::previews::PreviewKind;
use crate::model::sharing::sender_label;
use crate::state::previews::Content;
use crate::ui::task_view::TaskView;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// What a held message says it waits for.
pub(crate) fn held_label(machine: &str) -> String {
    tr_with("timeline-held-for-machine", &[("machine", machine.into())])
}

/// What a message held for this Task's own turn says.
pub(crate) const HELD_HERE: Msg = msg("timeline-held-here");

/// A refused message's recoveries, by the id the callback gets.
pub(in crate::ui::task_view) const RETRY: &str = "retry";
/// See [`RETRY`].
pub(in crate::ui::task_view) const WITHOUT_UNMAPPED: &str = "resend-without-unmapped";
/// See [`RETRY`].
pub(in crate::ui::task_view) const TAKE_BACK: &str = "take-back";

/// A message of the user's in the history, `id`.
pub(super) fn sent(
    view: &Entity<TaskView>,
    id: Id,
    (text, sender): (&str, Option<&str>),
    (attachments, mentions): (&[PathBuf], &[PathBuf]),
    cx: &mut App,
) -> Line {
    let shared = view.read(cx).model.read(cx).sharing().is_shared();
    let expanded = id
        .key
        .parse()
        .is_ok_and(|item| view.read(cx).history.is_open(&Fold::Message(item)));
    let files = files(view, attachments, mentions, cx);
    Line::new(
        id,
        Entry::Prompt(Prompt {
            text: text.to_owned().into(),
            attachments: files,
            sender: sender_label(shared, sender).map(Into::into),
            expanded,
            ..Prompt::default()
        }),
    )
}

/// The user's message `pending`, which the history doesn't have yet, drawn
/// as its copy will be. Its key is the item that copy most likely becomes,
/// the next one, so the copy takes its text over and nothing moves when it
/// takes its place.
pub(super) fn pending(view: &Entity<TaskView>, index: usize, pending: u64, cx: &mut App) -> Line {
    let (key, message, sending, harness) = {
        let model = view.read(cx).model.read(cx);
        let timeline = model.timeline();
        let found = timeline
            .pending()
            .iter()
            .enumerate()
            .find(|(_, message)| message.id == pending);
        let Some((at, message)) = found else {
            return Line::new(Id::new(format!("pending-{pending}"), index), Entry::Slot);
        };
        (
            timeline.items().len() + at,
            message.clone(),
            model.is_sending(),
            model.harness(),
        )
    };
    let files = files(view, &message.attachments, &[], cx);
    let state = match message.failed {
        None => PromptState::Sending,
        Some(reason) => PromptState::Refused {
            reason: tr_with("timeline-not-sent", &[("reason", reason.as_str().into())]).into(),
            recoveries: recoveries(sending, message.unmapped, wont_reach_unmapped(harness)),
        },
    };
    Line::new(
        Id::new(key.to_string(), index),
        Entry::Prompt(Prompt {
            text: message.text.into(),
            attachments: files,
            state,
            ..Prompt::default()
        }),
    )
}

/// Retry, unless another message is on its way; Send without it, when the
/// Folders this Machine hasn't mapped kept it back; and Edit, which puts it
/// back in the message box.
fn recoveries(sending: bool, unmapped: bool, unmapped_note: String) -> Vec<Recovery> {
    let recovery = |id: &str, label: &str, style, tooltip: Option<String>, disabled| Recovery {
        id: id.to_owned().into(),
        label: label.to_owned().into(),
        tooltip: tooltip.map(Into::into),
        style,
        disabled,
        menu: Vec::new(),
    };
    [
        Some(recovery(
            RETRY,
            tr("timeline-retry"),
            ChoiceStyle::Outline,
            None,
            sending,
        )),
        unmapped.then(|| {
            recovery(
                WITHOUT_UNMAPPED,
                tr("timeline-send-without-it"),
                ChoiceStyle::Ghost,
                Some(unmapped_note),
                sending,
            )
        }),
        Some(recovery(
            TAKE_BACK,
            tr("timeline-edit"),
            ChoiceStyle::Ghost,
            Some(tr("timeline-edit-tip").to_owned()),
            false,
        )),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A message that waits for the Machine at work to finish, or one of an
/// Ensemblr agent's that waits for this Task's own turn (ADR 0124). Its
/// key is its own, away from the items' and the pending messages'.
pub(super) fn held(
    view: &Entity<TaskView>,
    index: usize,
    (text, attachments): (&str, &[PathBuf]),
    cx: &mut App,
) -> Line {
    let wait = held_wait(view, cx);
    let files = files(view, attachments, &[], cx);
    Line::new(
        Id::new((usize::MAX - index).to_string(), index),
        Entry::Prompt(Prompt {
            text: text.to_owned().into(),
            attachments: files,
            state: PromptState::Held(wait.into()),
            ..Prompt::default()
        }),
    )
}

/// What the held messages wait for: the Machine that runs a turn in the
/// Task, while one does; this Task's own turn; else the Machine, when the
/// daemon hasn't said.
fn held_wait(view: &Entity<TaskView>, cx: &App) -> String {
    let model = view.read(cx).model.read(cx);
    if let Some(machine) = model.timeline().elsewhere() {
        return held_label(machine);
    }
    if model.info().is_some_and(|task| task.status.is_busy()) {
        return HELD_HERE.get().to_owned();
    }
    tr("timeline-held-other-machine").to_owned()
}

/// A message's files: what was sent with it, then what it mentions with
/// "@" (ADR 0059). A picture sent shows as a thumbnail once read.
///
/// `view` and `cx` supply the previews of sent pictures.
fn files(
    view: &Entity<TaskView>,
    attachments: &[PathBuf],
    mentions: &[PathBuf],
    cx: &mut App,
) -> Vec<Attachment> {
    let previews = view.read(cx).previews.clone();
    let mut files = Vec::with_capacity(attachments.len() + mentions.len());
    for (path, mentioned) in attachments
        .iter()
        .map(|path| (path, false))
        .chain(mentions.iter().map(|path| (path, true)))
    {
        let is_picture = PreviewKind::of(path) == PreviewKind::Image;
        let picture = (is_picture && !mentioned)
            .then(|| previews.update(cx, |previews, cx| previews.latest(path, cx)))
            .flatten()
            .and_then(|preview| match preview.content {
                Content::Image(image) => Some(image),
                _ => None,
            });
        files.push(Attachment {
            path: path.clone(),
            picture,
            is_picture,
            mentioned,
            icon: file_at(path).into(),
            label: None,
        });
    }
    files
}
