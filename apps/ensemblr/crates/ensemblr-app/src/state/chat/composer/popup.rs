//! The composer's popups: `@` lists the Workspace's other Sessions that
//! match, then searches the daemon's file index after 80 ms of no typing
//! and drops answers to an older query; `/` lists the
//! Session's slash commands, or before it lists any (a draft's), the ones
//! the daemon says its Harness offers in the Workspace; `#` lists Tracker
//! issues and the Project's pull requests (`issues`). ↑ ↓ move, ↵ or ⇥
//! pick, ⎋ closes (the view takes those keys first while a popup is open).

use std::ops::Range;
use std::time::Duration;

use ensemblr_client::{
    ClientError, FileMatch, FileMatches, IndexState, SEARCH_MAX, SessionDetail, SlashCommandInfo,
};
use ensemblr_core::HarnessId;
use ensemblr_lang::Msg;
use gpui::{Context, SharedString};

use super::{ComposerEvent, ComposerState};
use crate::model::chat::TabKey;
use crate::model::chat::composer::{self, ChatRef, Reference, Sigil, Trigger};
use crate::strings::chat::composer as words;

/// How long the `@` popup waits for the typing to stop before it asks.
const SEARCH_DELAY: Duration = Duration::from_millis(80);

/// An open popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Popup {
    /// What opened it.
    pub(crate) trigger: Trigger,
    /// Its rows.
    pub(crate) items: Vec<PopupItem>,
    /// The row ↵ picks.
    pub(crate) selected: usize,
    /// How far the file index is, for `@`.
    pub(crate) index: Option<IndexState>,
}

/// One row of a popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PopupItem {
    /// Another Session of the Workspace, a sub-agent's included.
    Chat(ChatRef),
    /// A file or folder of the Workspace.
    File(FileMatch),
    /// A slash command.
    Command(SlashCommandInfo),
    /// A Tracker issue or a pull request.
    Reference(Reference),
    /// A sentence in place of rows, which nothing picks.
    Note(Msg),
    /// A [`PopupItem::Note`] that names a Machine.
    HeldBack(String),
}

impl Popup {
    /// Whether ↵ picks something.
    pub(crate) fn has_items(&self) -> bool {
        self.items
            .iter()
            .any(|item| !matches!(item, PopupItem::Note(_) | PopupItem::HeldBack(_)))
    }
}

impl ComposerState {
    /// Opens, moves or closes the popup for the word at `cursor` of `text`,
    /// outside the attachments' `tokens`, telling `cx`.
    ///
    /// The `@` rows the last query found stay until the next answer, and with no
    /// daemon to ask it says so rather than draw nothing. `/` lists commands again
    /// when the picked Harness changed since the last answer, as when the catalogue
    /// lands or the user picks another model.
    pub(super) fn follow_caret(
        &mut self,
        text: &str,
        cursor: usize,
        tokens: &[Range<usize>],
        cx: &mut Context<'_, Self>,
    ) {
        let Some(trigger) = composer::trigger_at(text, cursor, tokens, self.tray.is_empty()) else {
            self.close_popup(cx);
            return;
        };
        if self.dismissed == Some(trigger.at) {
            self.search = None;
            if self.popup.take().is_some() {
                cx.notify();
            }
            return;
        }
        if self
            .popup
            .as_ref()
            .is_some_and(|popup| popup.trigger == trigger)
        {
            return;
        }
        let (items, index) = match trigger.sigil {
            Sigil::Files => {
                let kept = self
                    .popup
                    .as_ref()
                    .filter(|popup| popup.trigger.sigil == Sigil::Files)
                    .map(|popup| (files_of(&popup.items), popup.index));
                let chats = self.chat_rows(&trigger.query, cx);
                if self.search(trigger.query.clone(), cx) {
                    let (files, index) = kept.unwrap_or_default();
                    (with_chats(chats, files), index)
                } else {
                    let failed = vec![PopupItem::Note(words::SEARCH_FAILED)];
                    (with_chats(chats, failed), None)
                }
            }
            Sigil::Commands => {
                let opening = self
                    .popup
                    .as_ref()
                    .is_none_or(|popup| popup.trigger.sigil != Sigil::Commands);
                let harness = self.commands_harness(cx);
                let other = self
                    .offered_commands
                    .as_ref()
                    .is_some_and(|(asked, _)| *asked != harness);
                if opening || (other && !self.listing_commands) {
                    self.list_commands(cx);
                }
                (self.commands(&trigger.query, cx), None)
            }
            Sigil::Issues => {
                let opening = self
                    .popup
                    .as_ref()
                    .is_none_or(|popup| popup.trigger.sigil != Sigil::Issues);
                (self.issue_rows(opening, &trigger.query, cx), None)
            }
        };
        self.popup = Some(Popup {
            trigger,
            items,
            selected: 0,
            index,
        });
        cx.notify();
    }

    /// Moves the popup's selection `delta` rows, round the ends.
    pub(crate) fn move_selection(&mut self, delta: isize, cx: &mut Context<'_, Self>) {
        let Some(popup) = self.popup.as_mut().filter(|popup| popup.has_items()) else {
            return;
        };
        let count = isize::try_from(popup.items.len()).unwrap_or(isize::MAX);
        let at = isize::try_from(popup.selected).unwrap_or(0);
        popup.selected = usize::try_from((at + delta).rem_euclid(count)).unwrap_or(0);
        cx.notify();
    }

    /// Picks the selected row.
    pub(crate) fn pick_selected(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let selected = self.popup.as_ref().map(|popup| popup.selected);
        selected.is_some_and(|selected| self.pick(selected, cx))
    }

    /// Picks row `index`: a Session, a file, an issue or a pull request
    /// becomes a token in place of the query, a command replaces it with
    /// its name.
    pub(crate) fn pick(&mut self, index: usize, cx: &mut Context<'_, Self>) -> bool {
        let Some(popup) = self.popup.take() else {
            return false;
        };
        let range = popup.trigger.range();
        match popup.items.get(index).cloned() {
            Some(PopupItem::Chat(chat)) => self.attach_ready(chat.attachment(), range, cx),
            Some(PopupItem::File(found)) => self.attach_found(found, range, cx),
            Some(PopupItem::Command(command)) => cx.emit(ComposerEvent::Text {
                range,
                text: format!("/{} ", command.name),
            }),
            Some(PopupItem::Reference(reference)) => {
                self.attach_ready(reference.attachment(), range, cx);
            }
            Some(PopupItem::Note(_) | PopupItem::HeldBack(_)) | None => {
                self.popup = Some(popup);
                return false;
            }
        }
        self.search = None;
        cx.notify();
        true
    }

    /// Escape: closes the popup, which stays closed for this word.
    pub(crate) fn dismiss(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let Some(at) = self.popup.as_ref().map(|popup| popup.trigger.at) else {
            return false;
        };
        self.close_popup(cx);
        self.dismissed = Some(at);
        true
    }

    /// Forgets the word Escape closed and closes the popup, telling `cx`.
    fn close_popup(&mut self, cx: &mut Context<'_, Self>) {
        self.dismissed = None;
        self.search = None;
        if self.popup.take().is_some() {
            cx.notify();
        }
    }

    /// The slash commands matching `query`: the Session's, else the ones
    /// the daemon says its Harness offers here, so a draft lists them too.
    fn commands(&self, query: &str, cx: &Context<'_, Self>) -> Vec<PopupItem> {
        let own = self
            .detail(cx)
            .map(|detail| detail.commands.clone())
            .unwrap_or_default();
        let commands = if own.is_empty() {
            let harness = self.commands_harness(cx);
            self.offered_commands
                .as_ref()
                .filter(|(asked, _)| *asked == harness)
                .map(|(_, offered)| offered.clone())
                .unwrap_or_default()
        } else {
            own
        };
        let matched: Vec<PopupItem> = composer::commands(&commands, query)
            .into_iter()
            .filter_map(|index| commands.get(index).cloned().map(PopupItem::Command))
            .collect();
        if commands.is_empty() && self.listing_commands {
            vec![PopupItem::Note(words::LISTING_COMMANDS)]
        } else if commands.is_empty() {
            vec![PopupItem::Note(words::NONE_LISTED)]
        } else if matched.is_empty() {
            vec![PopupItem::Note(words::NO_COMMANDS)]
        } else {
            matched
        }
    }

    /// Returns what the tab's Session waits on and offers, once `cx` has it.
    pub(super) fn detail<'cx>(&self, cx: &'cx gpui::App) -> Option<&'cx SessionDetail> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).detail())
    }

    /// The Harness whose commands the tab lists: its Session's, else the
    /// one its model picker shows; `None` until the catalogue names it,
    /// which the daemon reads as the one a new Session opens on.
    fn commands_harness(&self, cx: &gpui::App) -> Option<HarnessId> {
        match self.tab {
            TabKey::Session(session) => self
                .app
                .read(cx)
                .store()
                .sessions
                .get(&session)
                .map(|summary| summary.harness),
            TabKey::Draft(_) => self.picked_harness(cx),
        }
    }

    /// Asks the daemon which slash commands the tab's Harness offers in
    /// this Workspace, unless its Session listed its own. Nothing happens
    /// offline.
    fn list_commands(&mut self, cx: &mut Context<'_, Self>) {
        let listed = self
            .detail(cx)
            .is_some_and(|detail| !detail.commands.is_empty());
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (
            app.client_of_workspace(self.workspace).cloned(),
            app.io().cloned(),
        ) else {
            return;
        };
        if listed {
            return;
        }
        let (workspace, harness) = (self.workspace, self.commands_harness(cx));
        self.command_lists += 1;
        let generation = self.command_lists;
        self.listing_commands = true;
        let listing = io.run(async move { client.list_commands(workspace, harness).await });
        cx.spawn(async move |this, cx| {
            let answer = listing.await;
            let _closed = this.update(cx, |this, cx| {
                if this.command_lists != generation {
                    return;
                }
                match answer {
                    Some(Ok(commands)) => this.commands_listed(harness, commands, cx),
                    Some(Err(error)) => {
                        tracing::debug!(?error, "couldn't list the Harness's slash commands");
                        this.commands_listed(harness, Vec::new(), cx);
                    }
                    None => this.commands_listed(harness, Vec::new(), cx),
                }
            });
        })
        .detach();
    }

    /// The daemon listed `commands` for `harness`: an open `/` popup shows
    /// them.
    pub(super) fn commands_listed(
        &mut self,
        harness: Option<HarnessId>,
        commands: Vec<SlashCommandInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        self.listing_commands = false;
        self.offered_commands = Some((harness, commands));
        let query = self
            .popup
            .as_ref()
            .filter(|popup| popup.trigger.sigil == Sigil::Commands)
            .map(|popup| popup.trigger.query.clone());
        if let Some(query) = query {
            let items = self.commands(&query, cx);
            if let Some(popup) = self.popup.as_mut() {
                popup.items = items;
                popup.selected = 0;
            }
        }
        cx.notify();
    }

    /// Asks the daemon's index for `query` once the typing pauses; an
    /// answer to an older query is dropped. False when there is no daemon
    /// to ask.
    fn search(&mut self, query: String, cx: &mut Context<'_, Self>) -> bool {
        self.searches += 1;
        let generation = self.searches;
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (
            app.client_of_workspace(self.workspace).cloned(),
            app.io().cloned(),
        ) else {
            self.search = None;
            return false;
        };
        let workspace = self.workspace;
        self.search = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let found = io
                .run(async move { client.search_files(workspace, query, SEARCH_MAX).await })
                .await;
            let _closed = this.update(cx, |this, cx| {
                if this.searches == generation {
                    this.files_searched(found, cx);
                }
            });
        }));
        true
    }

    /// The file index answered the latest `@` search with `found` (`None`:
    /// it couldn't be asked): an open `@` popup shows it, telling `cx`.
    ///
    /// # Remarks
    ///
    /// The sigil is checked because moving the caret into a `#` or `/` word
    /// starts no new `@` search, so the old one is still the latest.
    pub(crate) fn files_searched(
        &mut self,
        found: Option<Result<FileMatches, ClientError>>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(query) = self
            .popup
            .as_ref()
            .filter(|popup| popup.trigger.sigil == Sigil::Files)
            .map(|popup| popup.trigger.query.clone())
        else {
            return;
        };
        let chats = self.chat_rows(&query, cx);
        let Some(popup) = self.popup.as_mut() else {
            return;
        };
        let (files, index) = match found {
            Some(Ok(found)) => files_found(found),
            Some(Err(error)) => {
                tracing::warn!(%error, "couldn't search the Workspace's files");
                (vec![PopupItem::Note(words::SEARCH_FAILED)], popup.index)
            }
            None => (vec![PopupItem::Note(words::SEARCH_FAILED)], popup.index),
        };
        popup.items = with_chats(chats, files);
        popup.index = index;
        popup.selected = 0;
        cx.notify();
    }

    /// The Workspace's other Sessions `@` lists for `query`: all but the
    /// tab's own.
    fn chat_rows(&self, query: &str, cx: &gpui::App) -> Vec<PopupItem> {
        let own = match self.tab {
            TabKey::Session(session) => Some(session),
            TabKey::Draft(_) => None,
        };
        let sessions = self.app.read(cx).store().sessions_of(self.workspace);
        composer::chats(sessions, own, query)
            .into_iter()
            .map(PopupItem::Chat)
            .collect()
    }
}

/// The rows of `items` the file index found, or its note: the `@` popup's
/// without its chats, which are listed again for each query.
fn files_of(items: &[PopupItem]) -> Vec<PopupItem> {
    items
        .iter()
        .filter(|item| !matches!(item, PopupItem::Chat(_)))
        .cloned()
        .collect()
}

/// The `@` popup's rows: `chats` above `files`. While a chat matches, a
/// note that no file does is left out, so ↵ always has a row to pick.
fn with_chats(chats: Vec<PopupItem>, files: Vec<PopupItem>) -> Vec<PopupItem> {
    if chats.is_empty() {
        return files;
    }
    let files = files
        .into_iter()
        .filter(|item| !matches!(item, PopupItem::Note(_) | PopupItem::HeldBack(_)));
    chats.into_iter().chain(files).collect()
}

/// A popup row's words, for the view and its accessible name.
pub(crate) fn label(item: &PopupItem) -> SharedString {
    match item {
        PopupItem::Chat(chat) => chat.name.clone().into(),
        PopupItem::File(found) => found.path.to_string_lossy().into_owned().into(),
        PopupItem::Command(command) => format!("/{}", command.name).into(),
        PopupItem::Reference(reference) => {
            format!("{} {}", reference.identifier, reference.title).into()
        }
        PopupItem::Note(note) => (*note).into(),
        PopupItem::HeldBack(note) => note.clone().into(),
    }
}

/// What a file search's answer shows: its matches and the index's state
/// for the footer, or one note that says why there are none. While the
/// index is still being built, an empty answer says so, not "No files
/// match", and the footer doesn't say it again.
fn files_found(found: FileMatches) -> (Vec<PopupItem>, Option<IndexState>) {
    match (found.matches.is_empty(), found.state) {
        (true, IndexState::Building) => (vec![PopupItem::Note(words::INDEXING_NONE)], None),
        (true, state) => (vec![PopupItem::Note(words::NO_FILES)], Some(state)),
        (false, state) => (
            found.matches.into_iter().map(PopupItem::File).collect(),
            Some(state),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_search_while_indexing_says_it_is_indexing_once() {
        let (items, index) = files_found(FileMatches {
            matches: Vec::new(),
            state: IndexState::Building,
        });
        assert!(
            matches!(items.as_slice(), [PopupItem::Note(note)] if *note == words::INDEXING_NONE)
        );
        assert_eq!(index, None);
        let (items, index) = files_found(FileMatches {
            matches: Vec::new(),
            state: IndexState::Ready,
        });
        assert!(matches!(items.as_slice(), [PopupItem::Note(note)] if *note == words::NO_FILES));
        assert_eq!(index, Some(IndexState::Ready));
    }

    #[test]
    fn chats_come_before_files_and_hide_a_note_that_no_file_matches() {
        let chat = PopupItem::Chat(ChatRef {
            session: ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(1)),
            name: "Explore".to_owned(),
            kind: crate::model::chat::sub_agent::Kind::Leaf,
            closed: false,
        });
        let file = PopupItem::File(FileMatch {
            path: "src/lib.rs".into(),
            dir: false,
            positions: Vec::new(),
        });
        let none = PopupItem::Note(words::NO_FILES);

        let rows = with_chats(vec![chat.clone()], vec![file.clone()]);
        assert_eq!(rows, [chat.clone(), file.clone()]);
        assert_eq!(with_chats(vec![chat.clone()], vec![none.clone()]), [chat]);
        assert_eq!(with_chats(Vec::new(), vec![none.clone()]), [none]);
        assert_eq!(files_of(&rows), [file]);
    }
}
