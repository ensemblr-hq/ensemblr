//! One chat tab's composer (phase 8, Builder C; the plan's §3.6): a
//! multiline `gpui-component` field with `submit_on_enter(false)`, Enter
//! taken in a capture as config.json's send key says, attachments as
//! inline tokens and stored text in a tray, the `@`, `/` and `#` popups,
//! paste caught before the field, attaching through the daemon's store at
//! once, and sending, steering and queueing. Its draft lives in
//! `AppState`'s `ChatTabs`; nothing heavy runs on a keystroke.
//!
//! The field itself is the view's (`ui::chat::composer`): it hands every
//! change here ([`ComposerState::edited`]), which saves the draft without
//! a notify and works out the popup, and it applies what this state asks
//! of the field through [`ComposerEvent`]s.
//!
//! - `attach`: storing attachments, from a drop, a pick, a paste, a pick
//!   in `@`, or review's Add to chat;
//! - `popup`: the `@` search (after 80 ms, stale answers dropped), `/`
//!   and `#`;
//! - `issues`: the `#` rows: the Backlog at once, then the daemon's lists
//!   of Linear and GitHub issues and pull requests, and its searches;
//! - `send`: Send, Send now and Queue, Stop, a draft tab's first message,
//!   a refusal given back, the recoveries;
//! - `queue`: the queue's strip;
//! - `model_pick`: the model and thinking picker;
//! - `summaries`: the Workspace's saved Session summaries, which the
//!   attach menu and an empty chat offer to attach.

mod attach;
mod issues;
mod model_pick;
mod popup;
mod queue;
mod send;
mod summaries;

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::SlashCommandInfo;
use ensemblr_core::attachment::Attachment;
use ensemblr_core::catalogue::Catalogue;
use ensemblr_core::message::Message;
use ensemblr_core::{HarnessId, WorkspaceId};
use gpui::{App, Context, Entity, EventEmitter, SharedString, Task};
use gpui_component::input::{InlineToken, InputContent};

use crate::model::chat::composer::message;
use crate::model::chat::draft::Draft;
use crate::model::chat::{TabKey, Unwanted};
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;

pub(crate) use popup::{Popup, PopupItem, label as popup_label};
pub(crate) use queue::QueuedRow;

/// What the composer asks of its field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ComposerEvent {
    /// Puts `token` over `range` (`None`: at the caret), a space after it.
    Token {
        /// The bytes it replaces.
        range: Option<Range<usize>>,
        /// It.
        token: InlineToken,
    },
    /// Puts `text` over `range`: a slash command picked.
    Text {
        /// The bytes it replaces.
        range: Range<usize>,
        /// What goes there.
        text: String,
    },
    /// Takes the token `id` out of the field: it couldn't be stored.
    Untoken(SharedString),
    /// An attachment on its way was stored: the draft is saved again with
    /// it.
    Stored,
    /// Puts `message` in the field after what it holds: a refusal, or a
    /// prompt taken back to edit.
    GiveBack(Message),
    /// The message left: empties the field.
    Sent,
    /// A menu of the composer's closed: the keyboard goes back to the
    /// field, as the model picker gives it back.
    Refocus,
}

/// One item of the tray: stored text, `attachment` once the daemon has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrayItem {
    /// Its id while it is stored, and after.
    pub(crate) id: SharedString,
    /// What it is called while it is stored.
    pub(crate) name: SharedString,
    /// Its first lines, shown under the name.
    pub(crate) preview: SharedString,
    /// It, once stored.
    pub(crate) attachment: Option<Attachment>,
}

/// One tab's composer.
pub(crate) struct ComposerState {
    app: Entity<AppState>,
    workspace: WorkspaceId,
    tab: TabKey,
    timeline: Option<Entity<SessionTimeline>>,
    /// Each token's attachment by the token's id; `None` while it is
    /// stored. A lookup, never pruned: what the field holds is the draft's.
    attached: HashMap<SharedString, Option<Attachment>>,
    /// Each saved summary on its way to the store, its path by its token's
    /// id: it counts as attached, so a second click adds no second token.
    summaries_storing: HashMap<SharedString, PathBuf>,
    tray: Vec<TrayItem>,
    /// The tray items taken out while still being stored, shared with
    /// their stores, which outlive this composer: one of these is never
    /// handed to the tab's next composer.
    unwanted: Unwanted,
    next: u32,
    popup: Option<Popup>,
    /// Where the word whose popup Escape closed starts.
    dismissed: Option<usize>,
    /// Counts the `@` searches, so a stale answer is dropped.
    searches: u64,
    search: Option<Task<()>>,
    /// Why the last thing asked of it didn't happen, for the error strip.
    problem: Option<SharedString>,
    /// What the strip adds when the problem is a refused change: the
    /// Harness's words and whether the model picker is the way out.
    refusal: Option<Refusal>,
    /// A message is on its way.
    sending: bool,
    catalogue: Option<Catalogue>,
    /// The catalogue on its way, if it was asked for.
    listing: Option<Task<()>>,
    /// The app's `models_revision` the catalogue was last asked for at.
    models_revision: u64,
    /// The Workspace's saved Session summaries, newest first, as the
    /// daemon last listed them.
    summaries: Vec<ensemblr_client::SavedSummary>,
    /// The slash commands the daemon says the tab's Harness offers here
    /// before its Session lists its own, and the Harness it was asked
    /// for (`None`: the one a new Session opens on).
    offered_commands: Option<(Option<HarnessId>, Vec<SlashCommandInfo>)>,
    /// Counts the `/` lists asked for, so a stale answer is dropped.
    command_lists: u64,
    /// A `/` list is on its way.
    listing_commands: bool,
    /// What `#` found and is asking for.
    lookup: issues::IssueLookup,
}

/// What the problem strip adds to a refused change of a Session's model,
/// Thinking level or Permission mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refusal {
    /// The Harness's own words, for the strip's tooltip.
    pub(crate) detail: Option<SharedString>,
    /// Whether the strip offers Pick another model.
    pub(crate) picks_model: bool,
}

impl std::fmt::Debug for ComposerState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComposerState")
            .field("tab", &self.tab)
            .field("tray", &self.tray.len())
            .field("sending", &self.sending)
            .finish_non_exhaustive()
    }
}

impl EventEmitter<ComposerEvent> for ComposerState {}

impl ComposerState {
    /// Whether Send is paused while this app waits on its local restart request.
    pub(crate) fn update_restart_pending(&self, cx: &App) -> bool {
        self.app.read(cx).update_restart_pending(cx)
    }

    /// The composer of `workspace`'s tab `tab`, with its draft from `app`; a
    /// message refused while the tab had no composer waits in it. It watches
    /// `app` for the Backlog its `#` popup reads.
    pub(crate) fn new(
        app: Entity<AppState>,
        workspace: WorkspaceId,
        tab: TabKey,
        timeline: Option<Entity<SessionTimeline>>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let (given, problem) = app.update(cx, |app, _| {
            let chat = app.chat_mut();
            let given = chat.given_back.remove(&tab);
            let unstored = chat.unstored.remove(&tab);
            let mut draft = chat.drafts.get(&tab).cloned().unwrap_or_default();
            let mut problem = None;
            for (message, why) in given.into_iter().chain(unstored) {
                if !message.is_blank() {
                    let held = std::mem::take(&mut draft.message);
                    draft.message = crate::model::chat::composer::appended(held, message);
                    draft.cursor = draft.message.text.len();
                }
                problem = Some(SharedString::from(why));
            }
            if problem.is_some() {
                chat.drafts.insert(tab, draft.clone());
            }
            (draft, problem.filter(|why| !why.is_empty()))
        });
        let draft = given;
        cx.observe(&app, |this, _, cx| {
            this.backlog_changed(cx);
            this.follow_models(cx);
        })
        .detach();
        let mut this = Self {
            app,
            workspace,
            tab,
            timeline,
            attached: HashMap::new(),
            summaries_storing: HashMap::new(),
            tray: Vec::new(),
            unwanted: Rc::default(),
            next: 0,
            popup: None,
            dismissed: None,
            searches: 0,
            search: None,
            problem,
            refusal: None,
            sending: false,
            catalogue: None,
            listing: None,
            models_revision: 0,
            summaries: Vec::new(),
            offered_commands: None,
            command_lists: 0,
            listing_commands: false,
            lookup: issues::IssueLookup::default(),
        };
        for attachment in draft.message.tray {
            let item = this.stored_item(attachment);
            this.tray.push(item);
        }
        this.load_catalogue(cx);
        this.load_summaries(cx, |_| {});
        this
    }

    /// Its tab's Workspace.
    pub(crate) const fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    /// Its tab's Workspace was made again under `workspace` (an
    /// Environment switch): the composer, its draft and its field stay. The
    /// files it knew were in the first worktree, which is gone, so an undo
    /// brings none of them back. What it knew of the first Machine (its models, the Workspace's saved
    /// summaries, the Harness's slash commands) is asked of the new one;
    /// each answer replaces the old as it lands, so nothing blanks.
    pub(crate) fn rekey(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        self.workspace = workspace;
        self.attached.retain(|_, attached| {
            attached
                .as_ref()
                .is_none_or(|held| held.kind.is_reference())
        });
        self.offered_commands = None;
        self.load_catalogue(cx);
        self.load_summaries(cx, |_| {});
    }

    /// Its tab.
    pub(crate) const fn tab(&self) -> TabKey {
        self.tab
    }

    /// The state it writes its draft to.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// The tab's timeline, while it has a Session.
    pub(crate) const fn timeline(&self) -> Option<&Entity<SessionTimeline>> {
        self.timeline.as_ref()
    }

    /// Whether the tab's plan waits for a decision: the draft goes with
    /// Approve, so nothing sends meanwhile.
    pub(crate) fn plan_waits(&self, cx: &App) -> bool {
        let app = self.app.read(cx);
        let detail = self
            .timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).detail());
        matches!(
            crate::model::agent::modes::ComposerModes::of(
                self.tab,
                app.store(),
                &app.chat().drafts,
                detail
            )
            .review,
            Some(crate::model::agent::modes::Review::Pending { .. })
        )
    }

    /// The tab's draft as `AppState` keeps it.
    pub(crate) fn draft(&self, cx: &App) -> Draft {
        self.app
            .read(cx)
            .chat()
            .drafts
            .get(&self.tab)
            .cloned()
            .unwrap_or_default()
    }

    /// The tray, in order.
    pub(crate) fn tray(&self) -> &[TrayItem] {
        &self.tray
    }

    /// The token `id`'s attachment, once stored.
    pub(crate) fn attachment(&self, id: &str) -> Option<&Attachment> {
        self.attached.get(id).and_then(Option::as_ref)
    }

    /// Whether the token `id` is still being stored.
    pub(crate) fn is_storing(&self, id: &str) -> bool {
        matches!(self.attached.get(id), Some(None))
    }

    /// Whether anything, a token or the tray's, is still being stored.
    pub(crate) fn any_storing(&self) -> bool {
        self.attached.values().any(Option::is_none)
            || self.tray.iter().any(|item| item.attachment.is_none())
    }

    /// The popup, while one is open.
    pub(crate) const fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    /// Why the last thing asked didn't happen.
    pub(crate) const fn problem(&self) -> Option<&SharedString> {
        self.problem.as_ref()
    }

    /// A message is on its way.
    pub(crate) const fn is_sending(&self) -> bool {
        self.sending
    }

    /// The models the picker offers, once the daemon answered.
    pub(crate) const fn catalogue(&self) -> Option<&Catalogue> {
        self.catalogue.as_ref()
    }

    /// The Harness of the model the picker's button shows, its default
    /// model's until one is picked; `None` until the catalogue names it.
    /// What a draft tab's heading says it talks to.
    pub(crate) fn picked_harness(&self, cx: &App) -> Option<HarnessId> {
        let (model, _) = self.model(cx);
        self.catalogue()
            .and_then(|catalogue| {
                crate::model::chat::composer::find_model(catalogue, model.as_deref())
            })
            .map(|entry| entry.harness)
    }

    /// A tray item for the stored `attachment`.
    fn stored_item(&mut self, attachment: Attachment) -> TrayItem {
        TrayItem {
            id: self.next_id(),
            name: attachment.name.clone().into(),
            preview: attachment.preview.clone().unwrap_or_default().into(),
            attachment: Some(attachment),
        }
    }

    /// Whether the tray holds the stored `attachment`.
    fn holds(&self, attachment: &Attachment) -> bool {
        self.tray
            .iter()
            .any(|item| item.attachment.as_ref() == Some(attachment))
    }

    /// Puts `attachment` in the tray and saves it, unless the tray holds it.
    pub(crate) fn adopt_stored(&mut self, attachment: Attachment, cx: &mut Context<'_, Self>) {
        if self.holds(&attachment) {
            return;
        }
        let item = self.stored_item(attachment);
        self.tray.push(item);
        self.save_tray(cx);
        cx.notify();
    }

    /// Whether an attachment is still being stored, the strip saying so:
    /// what carries the draft (a plan's approval) or rebuilds the field
    /// from what is stored (an Edit prompt) waits as Send does.
    pub(crate) fn waits_for_storing(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let waits = self.any_storing();
        if waits {
            self.say(crate::strings::chat::composer::STILL_STORING, cx);
        }
        waits
    }

    /// The plan's approval took `carried`, the draft it carried: when the
    /// draft still holds just that, it and the tray's stored items are
    /// emptied and the field told; a draft edited meanwhile is left alone,
    /// and so is a tray item added since and still being stored.
    pub(crate) fn settle_approved(&mut self, carried: &Message, cx: &mut Context<'_, Self>) {
        if self.draft(cx).message != *carried {
            return;
        }
        let tab = self.tab;
        self.tray.retain(|item| item.attachment.is_none());
        self.app.update(cx, |app, _| {
            app.chat_mut().drafts.entry(tab).or_default().message = Message::default();
        });
        cx.emit(ComposerEvent::Sent);
        cx.notify();
    }

    /// The field's content for `message`: its text, each token adopted,
    /// its tray's attachments added to the tray.
    pub(crate) fn content_of(&mut self, message: &Message) -> InputContent {
        for attachment in &message.tray {
            if !self.holds(attachment) {
                let item = self.stored_item(attachment.clone());
                self.tray.push(item);
            }
        }
        let mut content = InputContent::new(message.text.clone());
        for token in &message.tokens {
            let range = token.range.start as usize..token.range.end as usize;
            let Some(own) = message.text.get(range.clone()) else {
                continue;
            };
            let id = self.next_id();
            let inline = InlineToken::new(id.clone(), own.to_owned())
                .with_label(token.attachment.name.clone());
            if let Ok(with) = content.clone().with_token(range, inline) {
                self.attached.insert(id, Some(token.attachment.clone()));
                content = with;
            }
        }
        content
    }

    /// The field's content once `back` is given back to it: after what it
    /// holds, `live`, a blank line between. `live`'s tokens keep their ids,
    /// so one still being stored stays in the field. Returns that content.
    pub(crate) fn content_after(&mut self, live: &InputContent, back: &Message) -> InputContent {
        let back = self.content_of(back);
        if live.text().trim().is_empty() && live.tokens().is_empty() {
            return back;
        }
        let held = Message::text(live.text().to_string());
        let added = Message::text(back.text().to_string());
        let joined = crate::model::chat::composer::appended(held, added).text;
        let shift = joined.len() - back.text().len();
        let spans = live
            .tokens()
            .iter()
            .map(|span| (span.range(), span.token()))
            .chain(back.tokens().iter().map(|span| {
                let range = span.range();
                (range.start + shift..range.end + shift, span.token())
            }));
        let mut content = InputContent::new(joined);
        for (range, token) in spans {
            if let Ok(with) = content.clone().with_token(range, token.clone()) {
                content = with;
            }
        }
        content
    }

    /// The user acted in this composer: an automatic draft tab is theirs now
    /// (`ChatTabs::claim`). `cx` reaches the app.
    pub(crate) fn claim(&mut self, cx: &mut Context<'_, Self>) {
        let tab = self.tab;
        self.app.update(cx, |app, _| app.chat_mut().claim(tab));
    }

    /// The field changed to `content`, the caret at byte `cursor`: the
    /// draft is saved, telling nobody through `cx`, and the popup follows the
    /// caret. A token whose file the draft can't keep is taken out of the field
    /// first, and the change that makes is the one saved.
    pub(crate) fn edited(
        &mut self,
        content: &InputContent,
        cursor: usize,
        cx: &mut Context<'_, Self>,
    ) {
        if self.drop_lost_files(content, cx) {
            return;
        }
        let message = self.message(content);
        self.disown_deleted(content);
        let tab = self.tab;
        self.app.update(cx, |app, _| {
            let chat = app.chat_mut();
            let draft = chat.drafts.entry(tab).or_default();
            let typed = draft.message != message;
            draft.message = message;
            draft.cursor = cursor;
            if typed {
                chat.claim(tab);
            }
        });
        let tokens: Vec<Range<usize>> = content
            .tokens()
            .iter()
            .map(gpui_component::input::InlineTokenSpan::range)
            .collect();
        self.follow_caret(content.text(), cursor, &tokens, cx);
    }

    /// Asks the field through `cx` to take out each token of `content` whose
    /// file is gone or may go: one this composer no longer knows, and any file
    /// while an Environment switch works on the Workspace, which the strip then
    /// says. Returns whether there was one.
    ///
    /// A switch starts only from drafts without files and nothing is stored
    /// while it works, so such a token is a deleted one an undo, a redo or a
    /// paste brought back.
    fn drop_lost_files(&mut self, content: &InputContent, cx: &mut Context<'_, Self>) -> bool {
        let switching = self.app.read(cx).switch_works(self.workspace);
        let is_file = |id: &str| {
            self.attachment(id)
                .is_some_and(|held| !held.kind.is_reference())
        };
        let lost: Vec<SharedString> = content
            .tokens()
            .iter()
            .map(|span| span.token().id())
            .filter(|id| !self.attached.contains_key(*id) || (switching && is_file(id)))
            .cloned()
            .collect();
        if lost.is_empty() {
            return false;
        }
        if switching {
            self.say(crate::strings::chat::composer::SWITCHING, cx);
        }
        for id in lost {
            cx.emit(ComposerEvent::Untoken(id));
        }
        true
    }

    /// Each field token still being stored that `content` no longer holds
    /// is unwanted, so its store, which outlives this composer, hands
    /// nothing on; one it holds again (an undo) is wanted again.
    fn disown_deleted(&self, content: &InputContent) {
        let held: HashSet<String> = content
            .tokens()
            .iter()
            .map(|span| span.token().id().to_string())
            .collect();
        let mut unwanted = self.unwanted.borrow_mut();
        unwanted.retain(|id| !held.contains(id.as_ref()));
        let deleted = self
            .attached
            .iter()
            .filter(|(id, stored)| stored.is_none() && !held.contains(id.as_ref()))
            .map(|(id, _)| id.clone());
        unwanted.extend(deleted);
    }

    /// The message `content` and the tray make: what is still being stored
    /// left out.
    pub(crate) fn message(&self, content: &InputContent) -> Message {
        let spans = content
            .tokens()
            .iter()
            .map(|span| (span.range(), self.attachment(span.token().id())));
        let tray = self
            .tray
            .iter()
            .filter_map(|item| item.attachment.clone())
            .collect();
        message(content.text(), spans, tray)
    }

    /// Takes the tray's item `id` out.
    pub(crate) fn remove_tray(&mut self, id: &str, cx: &mut Context<'_, Self>) {
        let pending = self
            .tray
            .iter()
            .find(|item| item.id == id && item.attachment.is_none());
        if let Some(item) = pending {
            self.unwanted.borrow_mut().insert(item.id.clone());
        }
        self.tray.retain(|item| item.id != id);
        self.save_tray(cx);
        cx.notify();
    }

    /// What the strip adds to a refused change, if that is the problem.
    pub(crate) const fn refusal(&self) -> Option<&Refusal> {
        self.refusal.as_ref()
    }

    /// Forgets the problem the strip shows.
    pub(crate) fn clear_problem(&mut self, cx: &mut Context<'_, Self>) {
        self.refusal = None;
        if self.problem.take().is_some() {
            cx.notify();
        }
    }

    /// Says `problem` in the strip.
    fn say(&mut self, problem: impl Into<SharedString>, cx: &mut Context<'_, Self>) {
        self.refusal = None;
        self.problem = Some(problem.into());
        cx.notify();
    }

    /// Keeps the tray in the draft.
    fn save_tray(&self, cx: &mut Context<'_, Self>) {
        let tray: Vec<Attachment> = self
            .tray
            .iter()
            .filter_map(|item| item.attachment.clone())
            .collect();
        let tab = self.tab;
        self.app.update(cx, |app, _| {
            app.chat_mut().drafts.entry(tab).or_default().message.tray = tray;
        });
    }

    /// A fresh id for a token or a tray item.
    fn next_id(&mut self) -> SharedString {
        self.next += 1;
        format!("a{}", self.next).into()
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl ComposerState {
    /// Says `problem` in the strip above the field, for the snapshots.
    pub(crate) fn show_problem(&mut self, problem: &'static str, cx: &mut Context<'_, Self>) {
        self.say(problem, cx);
    }

    /// Says a refused change in the strip as the daemon's refusal would,
    /// for the snapshots.
    pub(crate) fn show_refusal(
        &mut self,
        (problem, detail): (&'static str, Option<&'static str>),
        picks_model: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.say(problem, cx);
        self.refusal = Some(Refusal {
            detail: detail.map(SharedString::from),
            picks_model,
        });
    }

    /// Opens `popup` as it is, for the snapshots, which have no daemon to
    /// search.
    pub(crate) fn show_popup(&mut self, popup: Popup, cx: &mut Context<'_, Self>) {
        self.popup = Some(popup);
        cx.notify();
    }

    /// A token for `attachment`, stored, for the snapshots.
    pub(crate) fn attached_token(&mut self, attachment: Attachment) -> InlineToken {
        let id = self.next_id();
        let text = crate::model::chat::composer::token_text(&attachment.name);
        self.attached.insert(id.clone(), Some(attachment));
        InlineToken::new(id, text)
    }

    /// A token named `name` still being stored, for the snapshots.
    pub(crate) fn storing_token(&mut self, name: &str) -> InlineToken {
        let id = self.next_id();
        self.attached.insert(id.clone(), None);
        InlineToken::new(id, crate::model::chat::composer::token_text(name))
    }

    /// The models the picker offers, for the snapshots.
    pub(crate) fn set_catalogue(&mut self, catalogue: Catalogue) {
        self.catalogue = Some(catalogue);
    }

    /// The Workspace's saved summaries, for the snapshots, which have no
    /// daemon to list them.
    pub(crate) fn set_summaries(
        &mut self,
        summaries: Vec<ensemblr_client::SavedSummary>,
        cx: &mut Context<'_, Self>,
    ) {
        self.summaries = summaries;
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
