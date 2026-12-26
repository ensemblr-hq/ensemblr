//! Asking for folders and files (phase 19, ADR 0193): [`pick`] is the one
//! way the app asks the user for a path. On the own Environment it is the
//! system's picker; on another Environment, whose disk this Machine can't
//! show, it is the app's folder browser over `ListFolder`, which
//! [`FolderBrowser`] keeps.

use std::path::{Path, PathBuf};

use ensemblr_client::{Client, FolderEntry, FolderListing};
use ensemblr_core::EnvironmentId;
use gpui::{App, Context, Entity, PathPromptOptions, SharedString, Task, Window};
use tokio::sync::oneshot;

use crate::model::Connection;
use crate::model::environment::UNKNOWN;
use crate::model::folder_browser::{Listing, opens};
use crate::runtime::Io;
use crate::state::app::AppState;
use crate::strings::failures;

/// What a path is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent switches of one request, not a state"
)]
pub(crate) struct Pick {
    /// Folders may be chosen.
    pub folders: bool,
    /// Files may be chosen.
    pub files: bool,
    /// More than one may be.
    pub multiple: bool,
    /// What the accept button says.
    pub accept: &'static str,
    /// The Environment is already chosen (a dialog's own selector did it):
    /// the browser doesn't offer another, and the own one uses the system's
    /// picker.
    pub pinned: bool,
}

impl Pick {
    /// One folder.
    pub(crate) const fn folder(accept: &'static str) -> Self {
        Self {
            folders: true,
            files: false,
            multiple: false,
            accept,
            pinned: false,
        }
    }

    /// One folder on an Environment already chosen.
    pub(crate) const fn folder_on(accept: &'static str) -> Self {
        Self {
            pinned: true,
            ..Self::folder(accept)
        }
    }
}

/// What the user chose, and the Environment it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picked {
    /// The Environment whose disk the paths are on.
    pub env: EnvironmentId,
    /// The paths there.
    pub paths: Vec<PathBuf>,
}

/// Asks for paths on `env`'s disk. The own Environment's is this Machine's:
/// the system's picker. Another's is shown by the folder browser, which
/// also lets the user change Environment when more than one is Ready; the
/// answer names the one chosen. `None` when the user cancels.
pub(crate) fn pick(
    app: &Entity<AppState>,
    env: EnvironmentId,
    what: Pick,
    window: &mut Window,
    cx: &mut App,
) -> Task<Option<Picked>> {
    let state = app.read(cx);
    // Another Environment with no client still gets the browser, which says
    // it isn't connected: the system's picker would show this Machine's disk.
    let remote = !is_own(state.environments.own_key(), env)
        && state
            .client_for(env)
            .is_none_or(|client| client.socket().is_none());
    let several = ready(app, cx).len() > 1 && !what.pinned;
    if !remote && !several {
        return native(app, env, what, cx);
    }
    let (send, receive) = oneshot::channel();
    crate::ui::folder_browser::open(app, env, what, send, window, cx);
    cx.spawn(async move |_| receive.await.ok().flatten())
}

/// `env`'s client and the I/O runtime, while it is connected.
pub(crate) fn link(app: &Entity<AppState>, env: EnvironmentId, cx: &App) -> Option<(Client, Io)> {
    let app = app.read(cx);
    Some((app.client_for(env)?.clone(), app.io()?.clone()))
}

/// Opens the first Workspace of `project`, a Project just made on `env`.
/// Another Environment's Project reaches the app through that
/// Environment's feed a moment after its daemon answers, and a Workspace is
/// made through the Environment that lists its Project: so this waits, for a
/// couple of seconds at most, until the app lists it there.
pub(crate) fn open_first_workspace(
    app: &Entity<AppState>,
    env: EnvironmentId,
    project: ensemblr_core::ProjectId,
    window: gpui::AnyWindowHandle,
    cx: &mut App,
) {
    let app = app.clone();
    cx.spawn(async move |cx| {
        for _ in 0..WAIT_TRIES {
            let known = cx.update(|cx| app.read(cx).project_key(project).env == env);
            if known {
                break;
            }
            cx.background_executor().timer(WAIT_STEP).await;
        }
        cx.update(|cx| {
            app.update(cx, |app, cx| {
                app.create_workspace(project, Some(window), cx).detach();
            });
        });
    })
    .detach();
}

/// How long [`open_first_workspace`] waits for the Project, in steps.
const WAIT_STEP: std::time::Duration = std::time::Duration::from_millis(100);
const WAIT_TRIES: u32 = 20;

/// The own Environment's id, as the app keys it.
pub(crate) fn own(app: &Entity<AppState>, cx: &App) -> EnvironmentId {
    app.read(cx).environments.own_key()
}

/// Whether `env` is this Machine's, `own` its key now. [`UNKNOWN`] is too:
/// only the own Environment goes unidentified (saved ones carry their id),
/// and a pick that began before it identified still carries it.
fn is_own(own: EnvironmentId, env: EnvironmentId) -> bool {
    env == own || env == UNKNOWN
}

/// Asks in `window` for a folder under `prompt`, on the own Environment or
/// another the folder browser offers, and adds it as a Project of `app`;
/// nothing when the user picks none.
pub(crate) fn pick_project(
    app: &Entity<AppState>,
    prompt: &'static str,
    window: &mut Window,
    cx: &mut App,
) {
    let picked = pick(app, own(app, cx), Pick::folder(prompt), window, cx);
    let (app, handle) = (app.clone(), window.window_handle());
    cx.spawn(async move |cx| {
        let Some(picked) = picked.await else {
            return;
        };
        let Some(path) = picked.paths.into_iter().next() else {
            return;
        };
        cx.update(|cx| add_project_at(&app, picked.env, path, Some(handle), cx));
    })
    .detach();
}

/// Adds `path`, a folder on `env`'s disk, as a Project of that Environment.
/// The own Environment's goes through the app's own path (it selects what
/// it adds); another's is asked of its daemon, and its Project arrives
/// through that Environment's feed. A refusal is said in `window`.
pub(crate) fn add_project_at(
    app: &Entity<AppState>,
    env: EnvironmentId,
    path: PathBuf,
    window: Option<gpui::AnyWindowHandle>,
    cx: &mut App,
) {
    let state = app.read(cx);
    if is_own(state.environments.own_key(), env) {
        app.update(cx, |app, cx| app.add_project(path, window, cx).detach());
        return;
    }
    // Another Environment's path never goes to this Machine's daemon, even
    // when that Environment dropped out while its folder was picked.
    let (Some(client), Some(io)) = (state.client_for(env).cloned(), state.io().cloned()) else {
        if let Some(window) = window {
            crate::state::toast::error(window, crate::strings::folders::NOT_CONNECTED, cx);
        }
        return;
    };
    let added = io.run(async move { client.add_project(path).await });
    cx.spawn(async move |cx| {
        let Some(Err(error)) = added.await else {
            return;
        };
        if let Some(window) = window {
            cx.update(|cx| crate::state::toast::error(window, failures::of(&error), cx));
        }
    })
    .detach();
}

/// The system's picker. The own Environment's answer names its id as it is
/// when the user chooses: the daemon may have identified meanwhile.
fn native(
    app: &Entity<AppState>,
    env: EnvironmentId,
    what: Pick,
    cx: &mut App,
) -> Task<Option<Picked>> {
    let picked = cx.prompt_for_paths(PathPromptOptions {
        files: what.files,
        directories: what.folders,
        multiple: what.multiple,
        prompt: Some(SharedString::new_static(what.accept)),
    });
    let app = app.clone();
    cx.spawn(async move |cx| {
        let paths = picked.await.ok()?.ok()??;
        let now = cx.update(|cx| own(&app, cx));
        let env = if is_own(now, env) { now } else { env };
        Some(Picked { env, paths })
    })
}

/// A Ready Environment the user may choose among.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EnvChoice {
    /// Its id.
    pub id: EnvironmentId,
    /// Its Machine's name.
    pub name: SharedString,
}

/// The Environments that follow their daemons, the own one first.
pub(crate) fn ready(app: &Entity<AppState>, cx: &App) -> Vec<EnvChoice> {
    app.read(cx)
        .environments
        .all()
        .filter(|(_, conn)| conn.connection == Connection::Ready && conn.duplicate_of.is_none())
        .map(|(_, conn)| EnvChoice {
            id: conn.id.unwrap_or(UNKNOWN),
            name: conn.name.clone().unwrap_or_default().into(),
        })
        .collect()
}

/// The folder browser's state: where it is on one Environment's disk and
/// what is chosen.
pub(crate) struct FolderBrowser {
    app: Option<Entity<AppState>>,
    /// The Environments to choose among; one means no choice is shown.
    pub(crate) envs: Vec<EnvChoice>,
    /// The Environment it browses.
    pub(crate) env: EnvironmentId,
    link: Option<(Client, Io)>,
    /// The Environment's home folder, which the first listing names.
    pub(crate) home: PathBuf,
    /// What is asked for.
    pub(crate) what: Pick,
    /// The folder shown.
    pub(crate) listing: Listing,
    /// The last folder that listed: the trail and Up stay usable when the
    /// next one can't be read.
    pub(crate) anchor: Option<FolderListing>,
    /// What is chosen.
    pub(crate) chosen: Vec<PathBuf>,
    /// Whether names starting with a dot are listed.
    pub(crate) hidden: bool,
    asks: u32,
    load: Option<Task<()>>,
    answer: Option<oneshot::Sender<Option<Picked>>>,
}

impl FolderBrowser {
    /// Browses `env`'s disk from its home folder, answering `answer`.
    pub(crate) fn new(
        app: &Entity<AppState>,
        env: EnvironmentId,
        what: Pick,
        answer: oneshot::Sender<Option<Picked>>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut envs = ready(app, cx);
        if what.pinned {
            envs.retain(|choice| choice.id == env);
        }
        let mut this = Self::bare(Some(app.clone()), env, what, envs);
        this.answer = Some(answer);
        this.attach(cx);
        this.go(None, cx);
        this
    }

    fn bare(
        app: Option<Entity<AppState>>,
        env: EnvironmentId,
        what: Pick,
        envs: Vec<EnvChoice>,
    ) -> Self {
        Self {
            app,
            envs,
            env,
            link: None,
            home: PathBuf::from("/"),
            what,
            listing: Listing::Loading,
            anchor: None,
            chosen: Vec::new(),
            hidden: false,
            asks: 0,
            load: None,
            answer: None,
        }
    }

    /// A browser showing `listing` with no daemon behind it, for scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fixture(
        env: EnvironmentId,
        envs: Vec<EnvChoice>,
        what: Pick,
        home: PathBuf,
        listing: Listing,
    ) -> Self {
        let mut this = Self::bare(None, env, what, envs);
        this.home = home;
        if let Listing::Ready(ready) = &listing {
            this.anchor = Some(ready.clone());
        }
        this.listing = listing;
        this
    }

    /// Takes the client of the Environment browsed.
    fn attach(&mut self, cx: &Context<'_, Self>) {
        self.link = self.app.as_ref().and_then(|app| {
            let app = app.read(cx);
            Some((app.client_for(self.env)?.clone(), app.io()?.clone()))
        });
    }

    /// The folder shown, once it has been listed.
    pub(crate) fn here(&self) -> Option<&Path> {
        match &self.listing {
            Listing::Ready(listing) => Some(&listing.path),
            Listing::Loading | Listing::Failed(_) => None,
        }
    }

    /// Lists `path`, the home folder when it is `None`.
    pub(crate) fn go(&mut self, path: Option<PathBuf>, cx: &mut Context<'_, Self>) {
        // Before the link check: a choice made on another Environment must
        // not be answered under this one's id.
        self.chosen.clear();
        let Some((client, io)) = self.link.clone() else {
            self.listing =
                Listing::Failed(failures::of(&ensemblr_client::ClientError::Disconnected));
            cx.notify();
            return;
        };
        self.asks += 1;
        let ask = self.asks;
        self.listing = Listing::Loading;
        let files = self.what.files;
        let is_home = path.is_none();
        let listed = io.run(async move { client.list_folder(path, files).await });
        self.load = Some(cx.spawn(async move |this, cx| {
            let listed = listed.await;
            let _closed = this.update(cx, |this, cx| {
                if this.asks != ask {
                    return;
                }
                this.listing = match listed {
                    Some(Ok(listing)) => {
                        if is_home {
                            this.home.clone_from(&listing.path);
                        }
                        this.anchor = Some(listing.clone());
                        Listing::Ready(listing)
                    }
                    Some(Err(error)) => Listing::Failed(failures::of(&error)),
                    None => {
                        Listing::Failed(failures::of(&ensemblr_client::ClientError::Disconnected))
                    }
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Browses `env` instead, from its home folder.
    pub(crate) fn switch(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if env == self.env {
            return;
        }
        self.env = env;
        self.home = PathBuf::from("/");
        self.anchor = None;
        self.asks = 0;
        self.attach(cx);
        self.go(None, cx);
    }

    /// Shows or hides the names that start with a dot.
    pub(crate) fn toggle_hidden(&mut self, cx: &mut Context<'_, Self>) {
        self.hidden = !self.hidden;
        cx.notify();
    }

    /// Chooses `entry` of the folder shown, or unchooses it when it is
    /// chosen; without `multiple`, it replaces what was chosen.
    pub(crate) fn select(&mut self, entry: &FolderEntry, cx: &mut Context<'_, Self>) {
        let Some(path) = self.here().map(|here| here.join(&entry.name)) else {
            return;
        };
        let wanted = if opens(entry) {
            self.what.folders
        } else {
            self.what.files
        };
        if !wanted {
            return;
        }
        if let Some(at) = self.chosen.iter().position(|chosen| *chosen == path) {
            self.chosen.remove(at);
        } else if self.what.multiple {
            self.chosen.push(path);
        } else {
            self.chosen = vec![path];
        }
        cx.notify();
    }

    /// Goes into `entry`.
    pub(crate) fn open(&mut self, entry: &FolderEntry, cx: &mut Context<'_, Self>) {
        if !opens(entry) {
            return;
        }
        if let Some(path) = self.here().map(|here| here.join(&entry.name)) {
            self.go(Some(path), cx);
        }
    }

    /// Whether Choose has something to take: a chosen path, or the folder
    /// shown when folders are asked for.
    pub(crate) fn can_choose(&self) -> bool {
        !self.chosen.is_empty() || (self.what.folders && self.here().is_some())
    }

    /// What Choose would answer.
    pub(crate) fn choice(&self) -> Vec<PathBuf> {
        if self.chosen.is_empty() {
            self.here()
                .filter(|_| self.what.folders)
                .map(Path::to_path_buf)
                .into_iter()
                .collect()
        } else {
            self.chosen.clone()
        }
    }

    /// Answers with the choice.
    pub(crate) fn choose(&mut self) {
        let paths = self.choice();
        if paths.is_empty() {
            return;
        }
        if let Some(answer) = self.answer.take() {
            let _sent = answer.send(Some(Picked {
                env: self.env,
                paths,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{FolderEntryKind, FolderListing};
    use gpui::AppContext as _;

    use super::*;

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn entry(name: &str, kind: FolderEntryKind) -> FolderEntry {
        FolderEntry {
            name: name.to_owned(),
            kind,
            hidden: false,
        }
    }

    fn browser(what: Pick) -> FolderBrowser {
        FolderBrowser::fixture(
            env(2),
            Vec::new(),
            what,
            "/home/sam".into(),
            Listing::Ready(FolderListing {
                path: "/home/sam/code".into(),
                parent: Some("/home/sam".into()),
                entries: vec![
                    entry("app", FolderEntryKind::Folder),
                    entry("notes.md", FolderEntryKind::File),
                ],
            }),
        )
    }

    #[gpui::test]
    fn choosing_with_nothing_picked_takes_the_folder_shown(cx: &mut gpui::TestAppContext) {
        let browser = cx.new(|_| browser(Pick::folder("Choose")));
        browser.read_with(cx, |browser, _| {
            assert!(browser.can_choose());
            assert_eq!(browser.choice(), [PathBuf::from("/home/sam/code")]);
        });
    }

    #[gpui::test]
    fn a_folder_is_chosen_and_a_file_is_not_when_only_folders_are_asked_for(
        cx: &mut gpui::TestAppContext,
    ) {
        let browser = cx.new(|_| browser(Pick::folder("Choose")));
        browser.update(cx, |browser, cx| {
            browser.select(&entry("notes.md", FolderEntryKind::File), cx);
            assert_eq!(browser.chosen, Vec::<PathBuf>::new());
            browser.select(&entry("app", FolderEntryKind::Folder), cx);
            assert_eq!(browser.choice(), [PathBuf::from("/home/sam/code/app")]);
            browser.select(&entry("app", FolderEntryKind::Folder), cx);
            assert_eq!(browser.chosen, Vec::<PathBuf>::new());
        });
    }

    #[gpui::test]
    fn without_multiple_a_second_choice_replaces_the_first(cx: &mut gpui::TestAppContext) {
        let what = Pick {
            folders: true,
            files: true,
            multiple: false,
            accept: "Choose",
            pinned: false,
        };
        let browser = cx.new(|_| browser(what));
        browser.update(cx, |browser, cx| {
            browser.select(&entry("app", FolderEntryKind::Folder), cx);
            browser.select(&entry("notes.md", FolderEntryKind::File), cx);
            assert_eq!(browser.choice(), [PathBuf::from("/home/sam/code/notes.md")]);
        });
    }

    #[gpui::test]
    fn files_only_has_nothing_to_choose_until_a_file_is(cx: &mut gpui::TestAppContext) {
        let what = Pick {
            folders: false,
            files: true,
            multiple: true,
            accept: "Choose",
            pinned: false,
        };
        let browser = cx.new(|_| browser(what));
        browser.update(cx, |browser, cx| {
            assert!(!browser.can_choose());
            browser.select(&entry("notes.md", FolderEntryKind::File), cx);
            assert!(browser.can_choose());
        });
    }

    #[test]
    fn a_pick_begun_before_the_own_environment_identified_is_still_this_machine_s() {
        assert!(is_own(env(1), env(1)));
        assert!(
            is_own(env(1), UNKNOWN),
            "picked while the own id was unknown"
        );
        assert!(is_own(UNKNOWN, UNKNOWN));
        assert!(!is_own(env(1), env(2)), "another Environment's");
        assert!(!is_own(UNKNOWN, env(2)));
    }

    #[gpui::test]
    fn switching_to_an_environment_that_cannot_list_drops_the_choice(
        cx: &mut gpui::TestAppContext,
    ) {
        let browser = cx.new(|_| browser(Pick::folder("Choose")));
        browser.update(cx, |browser, cx| {
            browser.select(&entry("app", FolderEntryKind::Folder), cx);
            assert!(browser.can_choose());
            browser.switch(env(3), cx);
            assert_eq!(browser.chosen, Vec::<PathBuf>::new());
            assert!(!browser.can_choose(), "nothing of env 2 answers as env 3's");
            assert!(matches!(browser.listing, Listing::Failed(_)));
        });
    }

    #[gpui::test]
    fn choose_answers_with_the_environment_and_the_paths(cx: &mut gpui::TestAppContext) {
        let (send, mut receive) = oneshot::channel();
        let browser = cx.new(|_| {
            let mut browser = browser(Pick::folder("Choose"));
            browser.answer = Some(send);
            browser
        });
        browser.update(cx, |browser, _| browser.choose());
        let picked = receive.try_recv().unwrap().unwrap();
        assert_eq!(picked.env, env(2));
        assert_eq!(picked.paths, [PathBuf::from("/home/sam/code")]);
    }
}
