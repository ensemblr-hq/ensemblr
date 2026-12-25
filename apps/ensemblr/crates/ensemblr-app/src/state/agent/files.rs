//! Builder C's entities (phase 11): the checkpoint picker's list and the
//! restore dialog's preview, each asked of the daemon when it opens; and
//! [`Files`], the few facts the composer's seams read while they draw
//! (the attach menu while it is open, the offer to link a folder the
//! Workspace doesn't hold, the recent directories, the checkpoints each
//! Workspace still has), changed only by what the user does.
//!
//! Linking goes through the daemon for a Session's tab and into the draft
//! for a draft's (`Draft.linked`, which its first message opens the
//! Session with).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ensemblr_client::{AttachmentSource, CheckpointInfo, CheckpointPreview, Client, ClientError};
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::{SessionId, WorkspaceId};
use gpui::{
    AnyWindowHandle, App, AsyncApp, Context, Entity, FocusHandle, Global, PathPromptOptions,
    ScrollStrategy, SharedString, Task, UniformListScrollHandle, Window,
};
use ensemblr_ui::dialog;
use gpui_component::WindowExt as _;
use gpui_component::menu::PopupMenu;
use gpui_component::notification::Notification;

use crate::model::agent::files::{outside_folder, with_links, without_link};
use crate::model::chat::TabKey;
use crate::runtime::Io;
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::state::folders::{self, Pick};
use crate::strings::agent::files as words;
use crate::strings::chat::composer as composer_words;
use crate::strings::failures;

/// What the composer's seams read while they draw.
#[derive(Default)]
pub(crate) struct Files {
    /// The attach menu, while it is open, and its tab.
    menu: Option<(TabKey, Entity<PopupMenu>)>,
    /// A folder each tab tried to attach that the Workspace doesn't hold.
    offers: HashMap<TabKey, PathBuf>,
    /// The directories linked most recently, newest first, as last asked.
    recents: Vec<PathBuf>,
    /// Each Workspace's checkpoints, as a picker or a dialog last listed
    /// them.
    listed: HashMap<WorkspaceId, Vec<TurnId>>,
    /// The prompt whose Restore item was picked, for the command it runs.
    pending: Option<(WorkspaceId, TurnId)>,
}

impl Global for Files {}

impl Files {
    /// The attach menu of `tab`, while it is open.
    pub(crate) fn menu(&self, tab: TabKey) -> Option<&Entity<PopupMenu>> {
        self.menu
            .as_ref()
            .filter(|(open, _)| *open == tab)
            .map(|(_, menu)| menu)
    }

    /// The folder `tab` is offered to link.
    pub(crate) fn offer(&self, tab: TabKey) -> Option<&PathBuf> {
        self.offers.get(&tab)
    }

    /// The recent directories, newest first.
    pub(crate) fn recents(&self) -> &[PathBuf] {
        &self.recents
    }

    /// Whether `workspace`'s last list lacks `turn`: it was pruned.
    pub(crate) fn pruned(&self, workspace: WorkspaceId, turn: TurnId) -> bool {
        self.listed
            .get(&workspace)
            .is_some_and(|turns| !turns.contains(&turn))
    }
}

/// The facts kept, if any were yet.
pub(crate) fn files(cx: &App) -> Option<&Files> {
    cx.try_global::<Files>()
}

/// Changes the facts, then has `composer` draw again.
fn change(composer: &Entity<ComposerState>, cx: &mut App, change: impl FnOnce(&mut Files)) {
    change(cx.default_global::<Files>());
    composer.update(cx, |_, cx| cx.notify());
}

/// The attach menu `menu` opened on `composer`'s tab.
pub(crate) fn menu_opened(composer: &Entity<ComposerState>, menu: Entity<PopupMenu>, cx: &mut App) {
    let tab = composer.read(cx).tab();
    change(composer, cx, |files| files.menu = Some((tab, menu)));
}

/// The attach menu closed.
pub(crate) fn menu_closed(composer: &Entity<ComposerState>, cx: &mut App) {
    change(composer, cx, |files| files.menu = None);
}

/// Keeps `recents` as the last answer.
pub(crate) fn set_recents(recents: Vec<PathBuf>, cx: &mut App) {
    cx.default_global::<Files>().recents = recents;
}

/// Keeps `workspace`'s checkpoints as `listed`.
fn set_listed(workspace: WorkspaceId, listed: &[CheckpointInfo], cx: &mut App) {
    let turns = listed.iter().map(|info| info.turn).collect();
    cx.default_global::<Files>().listed.insert(workspace, turns);
}

/// Offers `composer`'s tab to link `folder`, which the Workspace doesn't
/// hold.
pub(crate) fn offer_link(composer: &Entity<ComposerState>, folder: PathBuf, cx: &mut App) {
    let tab = composer.read(cx).tab();
    change(composer, cx, |files| {
        files.offers.insert(tab, folder);
    });
}

/// Drops `composer`'s offer.
pub(crate) fn dismiss_offer(composer: &Entity<ComposerState>, cx: &mut App) {
    let tab = composer.read(cx).tab();
    change(composer, cx, |files| {
        files.offers.remove(&tab);
    });
}

/// Keeps the prompt whose Restore item was picked, for the command it
/// dispatches; `None` once that ran or found no handler.
pub(crate) fn set_pending(point: Option<(WorkspaceId, TurnId)>, cx: &mut App) {
    cx.default_global::<Files>().pending = point;
}

/// Takes the prompt whose Restore item was picked, if one was.
pub(crate) fn take_pending(cx: &mut App) -> Option<(WorkspaceId, TurnId)> {
    cx.default_global::<Files>().pending.take()
}

/// The client of the Environment that holds `workspace` and its runtime,
/// once connected.
fn client(app: &Entity<AppState>, workspace: WorkspaceId, cx: &App) -> Option<(Client, Io)> {
    let app = app.read(cx);
    Some((
        app.client_of_workspace(workspace)?.clone(),
        app.io()?.clone(),
    ))
}

/// [`client`] for the selected Workspace, or the own before one is.
fn selected_client(app: &Entity<AppState>, cx: &App) -> Option<(Client, Io)> {
    let state = app.read(cx);
    match state.selected() {
        Some(workspace) => client(app, workspace, cx),
        None => Some((state.client()?.clone(), state.io()?.clone())),
    }
}

/// The words for what failed: `None` when no daemon answered.
fn failure(error: Option<&ClientError>) -> SharedString {
    error
        .map_or_else(
            || composer_words::NOT_CONNECTED.get().to_owned(),
            failures::of,
        )
        .into()
}

/// Says `text` in `window` as a failure.
fn say(window: AnyWindowHandle, text: SharedString, cx: &mut AsyncApp) {
    cx.update(|cx| crate::state::toast::error(window, text, cx));
}

/// The linked directories of `composer`'s tab, its Session's or its
/// draft's, and whether they wait for the next send.
pub(crate) fn linked_of(composer: &ComposerState, cx: &App) -> (Vec<PathBuf>, bool) {
    match composer.tab() {
        TabKey::Session(_) => composer
            .timeline()
            .and_then(|timeline| timeline.read(cx).detail())
            .map_or_else(Default::default, |detail| {
                (detail.linked.clone(), detail.links_pending)
            }),
        TabKey::Draft(_) => (composer.draft(cx).linked, false),
    }
}

/// Sets `composer`'s tab's linked directories to `dirs`: its Session's
/// through the daemon, whose detail brings them back, its draft's in the
/// draft. A refusal is said in `window`.
fn set_links(composer: &Entity<ComposerState>, dirs: Vec<PathBuf>, window: &Window, cx: &mut App) {
    let state = composer.read(cx);
    let (tab, app) = (state.tab(), state.app().clone());
    let TabKey::Session(session) = tab else {
        app.update(cx, |app, cx| {
            app.chat_mut().drafts.entry(tab).or_default().linked = dirs;
            cx.notify();
        });
        return;
    };
    let handle = window.window_handle();
    // The Session lives on the Environment that holds its Workspace.
    let link = {
        let state = app.read(cx);
        let held = state.client_of(state.key(composer.read(cx).workspace()));
        held.cloned().zip(state.io().cloned())
    };
    let Some((client, io)) = link else {
        window_say(window, failure(None), cx);
        return;
    };
    let asked = io.run(async move {
        let set = client.set_linked_directories(session, dirs).await;
        (set, client.linked_recents().await)
    });
    cx.spawn(async move |cx| match asked.await {
        Some((Ok(_), recents)) => {
            if let Ok(recents) = recents {
                cx.update(|cx| set_recents(recents, cx));
            }
        }
        Some((Err(error), _)) => say(handle, failure(Some(&error)), cx),
        None => say(handle, failure(None), cx),
    })
    .detach();
}

/// Says `text` in `window` now.
fn window_say(window: &Window, text: SharedString, cx: &mut App) {
    crate::state::toast::error(window.window_handle(), text, cx);
}

/// Links `dirs` to `composer`'s tab after the ones it has; an offer of
/// one of them goes.
pub(crate) fn link(
    composer: &Entity<ComposerState>,
    dirs: Vec<PathBuf>,
    window: &Window,
    cx: &mut App,
) {
    let tab = composer.read(cx).tab();
    let offered = files(cx)
        .and_then(|files| files.offer(tab))
        .is_some_and(|offered| dirs.contains(offered));
    if offered {
        dismiss_offer(composer, cx);
    }
    let (current, _) = linked_of(composer.read(cx), cx);
    set_links(composer, with_links(&current, dirs), window, cx);
}

/// Unlinks `dir` from `composer`'s tab.
pub(crate) fn unlink(composer: &Entity<ComposerState>, dir: &Path, window: &Window, cx: &mut App) {
    let (current, _) = linked_of(composer.read(cx), cx);
    set_links(composer, without_link(&current, dir), window, cx);
}

/// Asks for directories in the native picker, its accept button reading
/// `accept`; `then` gets them in `window`.
fn pick(
    accept: &'static str,
    window: &Window,
    cx: &mut App,
    then: impl FnOnce(Vec<PathBuf>, &mut Window, &mut App) + 'static,
) {
    let picked = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: true,
        prompt: Some(SharedString::new_static(accept)),
    });
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = picked.await {
            let _closed = handle.update(cx, |_, window, cx| then(paths, window, cx));
        }
    })
    .detach();
}

/// Link Directory…: asks for directories, then links them to
/// `composer`'s tab.
pub(crate) fn pick_to_link(composer: &Entity<ComposerState>, window: &mut Window, cx: &mut App) {
    let (app, workspace) = {
        let state = composer.read(cx);
        (state.app().clone(), state.workspace())
    };
    // Linked directories are on the disk of the Environment that holds the
    // Workspace, so the picker shows that one's.
    let env = app.read(cx).key(workspace).env;
    let what = Pick {
        folders: true,
        files: false,
        multiple: true,
        accept: words::PICK_LINK.get(),
        pinned: true,
    };
    let picked = folders::pick(&app, env, what, window, cx);
    let (composer, handle) = (composer.clone(), window.window_handle());
    cx.spawn(async move |cx| {
        if let Some(picked) = picked.await {
            let _closed = handle.update(cx, |_, window, cx| {
                link(&composer, picked.paths, window, cx);
            });
        }
    })
    .detach();
}

/// Attach Folder…: asks for folders, then attaches them to `composer`.
pub(crate) fn pick_to_attach(composer: &Entity<ComposerState>, window: &Window, cx: &mut App) {
    let composer = composer.clone();
    pick(
        words::PICK_ATTACH.get(),
        window,
        cx,
        move |dirs, window, cx| {
            attach_folders(&composer, dirs, window, cx);
        },
    );
}

/// Attaches `dirs` to `composer`: a folder of the Workspace as a token, as
/// a drop would; one outside it is offered to link instead
/// (`folder_outside_workspace`).
pub(crate) fn attach_folders(
    composer: &Entity<ComposerState>,
    dirs: Vec<PathBuf>,
    window: &Window,
    cx: &mut App,
) {
    let app = composer.read(cx).app().clone();
    let remote = {
        let state = app.read(cx);
        state
            .selected()
            .and_then(|workspace| state.client_of(state.key(workspace)))
            .is_some_and(|client| client.socket().is_none())
    };
    if remote {
        // This computer's folders can't go to another one: its own browser
        // (Link Directory…) picks folders on that computer.
        window_say(
            window,
            crate::strings::chat::composer::FOLDER_REMOTE.into(),
            cx,
        );
        return;
    }
    let Some((client, io, workspace)) = app.read(cx).selected().and_then(|workspace| {
        client(&app, workspace, cx).map(|(client, io)| (client, io, workspace))
    }) else {
        window_say(window, failure(None), cx);
        return;
    };
    let handle = window.window_handle();
    for dir in dirs {
        let (client, composer) = (client.clone(), composer.clone());
        let source = AttachmentSource::External {
            path: dir.clone(),
            remove_after: false,
        };
        // shortcut: a folder of the Workspace is asked for twice, once here
        // to tell it from one outside and once by the composer's own
        // attach; ask once when phase 8's attach reports the refusal here.
        let asked = io.run(async move { client.store_attachment(workspace, source).await });
        cx.spawn(async move |cx| match asked.await {
            Some(Ok(_)) => cx.update(|cx| {
                composer.update(cx, |composer, cx| composer.attach_paths(vec![dir], cx));
            }),
            Some(Err(error)) => match outside_folder(&error) {
                Some(folder) => {
                    let folder = folder.to_owned();
                    cx.update(|cx| offer_link(&composer, folder, cx));
                }
                None => say(handle, failure(Some(&error)), cx),
            },
            None => say(handle, failure(None), cx),
        })
        .detach();
    }
}

/// Asks the daemon for the recent directories again; `then` runs once
/// they are kept.
pub(crate) fn refresh_recents(
    app: &Entity<AppState>,
    cx: &mut App,
    then: impl FnOnce(&mut App) + 'static,
) {
    let Some((client, io)) = selected_client(app, cx) else {
        return;
    };
    let asked = io.run(async move { client.linked_recents().await });
    cx.spawn(async move |cx| {
        if let Some(Ok(recents)) = asked.await {
            cx.update(|cx| {
                set_recents(recents, cx);
                then(cx);
            });
        }
    })
    .detach();
}

/// Something asked of the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Load<T> {
    /// On its way.
    Loading,
    /// Here.
    Ready(T),
    /// It failed, in these words.
    Failed(SharedString),
}

/// The checkpoint picker: a Workspace's checkpoints, newest first.
pub(crate) struct Picker {
    /// Where it opens the restore dialog from.
    pub(crate) app: Entity<AppState>,
    /// The Workspace.
    pub(crate) workspace: WorkspaceId,
    /// Its checkpoints.
    pub(crate) rows: Load<Vec<CheckpointInfo>>,
    /// The open tab's Session, when its Harness can branch: a checkpoint of
    /// its turn offers to branch there too.
    pub(crate) branchable: Option<SessionId>,
    /// The row the keyboard is on, which Restore and Enter open: the first
    /// until ↑ or ↓ moves it.
    pub(crate) selected: usize,
    /// The list's scroll, kept on the selected row.
    pub(crate) scroll: UniformListScrollHandle,
    /// The keyboard's place in the dialog: the list.
    pub(crate) focus: FocusHandle,
}

impl Picker {
    /// Moves the selection `by` rows, kept on the list.
    pub(crate) fn step(&mut self, by: isize) {
        let Load::Ready(rows) = &self.rows else {
            return;
        };
        self.selected = moved(self.selected, by, rows.len());
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
    }

    /// The selected checkpoint, once the list is here.
    pub(crate) fn chosen(&self) -> Option<&CheckpointInfo> {
        match &self.rows {
            Load::Ready(rows) => rows.get(self.selected),
            Load::Loading | Load::Failed(_) => None,
        }
    }

    /// `workspace`'s picker, its list asked for now.
    pub(crate) fn new(
        app: Entity<AppState>,
        workspace: WorkspaceId,
        branchable: Option<SessionId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut picker = Self::shown(app, workspace, branchable, Load::Loading, cx);
        picker.load(cx);
        picker
    }

    /// Asks for the list again: the first time, and Retry's.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = client(&self.app, self.workspace, cx) else {
            self.rows = Load::Failed(failure(None));
            cx.notify();
            return;
        };
        let workspace = self.workspace;
        let asked = io.run(async move { client.list_checkpoints(workspace, None).await });
        self.rows = Load::Loading;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let rows = asked.await;
            let _gone = this.update(cx, |this, cx| {
                this.rows = match rows {
                    Some(Ok(rows)) => {
                        set_listed(workspace, &rows, cx);
                        Load::Ready(rows)
                    }
                    Some(Err(error)) => Load::Failed(failure(Some(&error))),
                    None => Load::Failed(failure(None)),
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// A picker showing `rows` as they are: the snapshots' way, and the
    /// start of [`Picker::new`].
    pub(crate) fn shown(
        app: Entity<AppState>,
        workspace: WorkspaceId,
        branchable: Option<SessionId>,
        rows: Load<Vec<CheckpointInfo>>,
        cx: &App,
    ) -> Self {
        Self {
            app,
            workspace,
            rows,
            branchable,
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }
}

/// `at` moved `by` rows in a list of `len`, kept on it.
fn moved(at: usize, by: isize, len: usize) -> usize {
    let last = len.saturating_sub(1);
    at.saturating_add_signed(by).min(last)
}

/// What [`Restore::new`] asks: the preview, and the list when the prompt
/// isn't known.
type Answered = (
    Result<CheckpointPreview, ClientError>,
    Option<Result<Vec<CheckpointInfo>, ClientError>>,
);

/// The restore dialog: what restoring a checkpoint changes, and the
/// restore once confirmed.
pub(crate) struct Restore {
    app: Entity<AppState>,
    /// The Workspace.
    pub(crate) workspace: WorkspaceId,
    /// The checkpoint.
    pub(crate) turn: TurnId,
    /// The first line of its turn's prompt, once known.
    pub(crate) prompt: Option<String>,
    /// The checkbox to branch the conversation shows.
    pub(crate) can_branch: bool,
    /// What a restore would change.
    pub(crate) preview: Load<CheckpointPreview>,
    /// The checkbox is ticked.
    pub(crate) branch: bool,
    /// The restore is on its way.
    pub(crate) restoring: bool,
    /// Why the restore didn't happen.
    pub(crate) failure: Option<SharedString>,
}

impl Restore {
    /// The dialog for `workspace`'s checkpoint `turn`, its preview asked
    /// for now, and its prompt when the caller doesn't know it.
    pub(crate) fn new(
        app: Entity<AppState>,
        point: (WorkspaceId, TurnId),
        prompt: Option<String>,
        can_branch: bool,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut restore = Self::shown(app, point, prompt, can_branch, Load::Loading);
        restore.load(cx);
        restore
    }

    /// Asks for the preview again, and the prompt while it isn't known:
    /// the first time, and Retry's.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = client(&self.app, self.workspace, cx) else {
            self.preview = Load::Failed(failure(None));
            cx.notify();
            return;
        };
        let (workspace, turn, known) = (self.workspace, self.turn, self.prompt.is_some());
        let asked = io.run(async move {
            let preview = client.preview_checkpoint(workspace, turn).await;
            let listed = if known {
                None
            } else {
                Some(client.list_checkpoints(workspace, None).await)
            };
            (preview, listed)
        });
        self.preview = Load::Loading;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answered = asked.await;
            let _gone = this.update(cx, |this, cx| {
                this.answered(answered, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Takes in what the daemon answered for [`Restore::new`].
    fn answered(&mut self, answered: Option<Answered>, cx: &mut Context<'_, Self>) {
        let Some((preview, listed)) = answered else {
            self.preview = Load::Failed(failure(None));
            return;
        };
        if let Some(Ok(listed)) = listed {
            set_listed(self.workspace, &listed, cx);
            self.prompt = listed
                .into_iter()
                .find(|info| info.turn == self.turn)
                .map(|info| info.prompt);
        }
        self.preview = match preview {
            Ok(preview) => Load::Ready(preview),
            Err(error) => Load::Failed(failure(Some(&error))),
        };
    }

    /// A dialog showing `preview` as it is: the snapshots' way, and the
    /// start of [`Restore::new`].
    pub(crate) const fn shown(
        app: Entity<AppState>,
        (workspace, turn): (WorkspaceId, TurnId),
        prompt: Option<String>,
        can_branch: bool,
        preview: Load<CheckpointPreview>,
    ) -> Self {
        Self {
            app,
            workspace,
            turn,
            prompt,
            can_branch,
            preview,
            branch: false,
            restoring: false,
            failure: None,
        }
    }

    /// Ticks or clears the checkbox.
    pub(crate) fn set_branch(&mut self, branch: bool, cx: &mut Context<'_, Self>) {
        self.branch = branch;
        cx.notify();
    }

    /// Whether Restore files can be pressed now.
    pub(crate) const fn can_restore(&self) -> bool {
        !self.restoring && matches!(self.preview, Load::Ready(_))
    }

    /// Restores the files and says how many changed. Answers that the dialog
    /// is done; a refusal stays on it, or is handed back once it was left.
    pub(crate) fn restore(
        &mut self,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        if !self.can_restore() {
            return Task::ready(Ok(false));
        }
        let Some((client, io)) = client(&self.app, self.workspace, cx) else {
            self.failure = Some(failure(None));
            cx.notify();
            return Task::ready(Ok(false));
        };
        let (workspace, turn, branch) = (self.workspace, self.turn, self.branch);
        let asked = io.run(async move { client.restore_checkpoint(workspace, turn, branch).await });
        let (handle, view) = (window.window_handle(), cx.entity_id());
        self.restoring = true;
        self.failure = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answered = asked.await;
            let _gone = this.update(cx, |this, cx| {
                this.restoring = false;
                cx.notify();
            });
            match answered {
                Some(Ok(restored)) => {
                    let said = Notification::info(words::restored(restored.files));
                    let _closed =
                        handle.update(cx, |_, window, cx| window.push_notification(said, cx));
                    Ok(true)
                }
                refused => {
                    let why = failure(refused.and_then(Result::err).as_ref());
                    if !dialog::working(view) {
                        return Err(why);
                    }
                    let _gone = this.update(cx, |this, cx| {
                        this.failure = Some(why);
                        cx.notify();
                    });
                    Ok(false)
                }
            }
        })
    }
}

#[cfg(test)]
mod picker_tests {
    use super::moved;

    #[test]
    fn the_picker_selection_steps_by_arrows_and_stays_on_the_list() {
        assert_eq!(moved(0, 1, 7), 1);
        assert_eq!(moved(0, -1, 7), 0);
        assert_eq!(moved(6, 1, 7), 6);
        assert_eq!(moved(3, -2, 7), 1);
        assert_eq!(moved(0, 1, 0), 0);
    }
}
