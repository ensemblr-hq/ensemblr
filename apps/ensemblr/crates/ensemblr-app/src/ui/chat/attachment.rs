//! What a file chip does on a click: the composer's attachment tokens and
//! the files a sent or pending prompt carries open their file in a preview
//! tab of the Main window, or bring that tab to the front when it is open
//! (`Previews::open` keeps one tab per preview). A stored paste is a file
//! under the worktree's store, so it opens too. A folder has nothing a
//! preview tab can show: it shows in the file manager instead. A Linear
//! issue opens in the Issues view through the account of its organization,
//! or in the browser when no account here reaches it; a GitHub or GitLab
//! issue opens there too when a Project has its repository, else in the
//! browser, as a pull or merge request always does. A Session's brings its tab to the
//! front, while it is open. A terminal's, from the composer's `!`, shows it
//! in the Dock. A link in a chat's text that names a file opens it in a
//! preview tab the same way ([`on_link`]).

use std::path::{Path, PathBuf};

use ensemblr_client::FileRef;
use ensemblr_client::SessionState;
use ensemblr_client::WorktreeSummary;
use ensemblr_core::WorktreeId;
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::terminal::TerminalId;
use ensemblr_core::worktree::WorktreeState;
use ensemblr_core::{RepoPath, SessionId, WorkspaceId};
use ensemblr_ui::markdown::{self, LinkTarget};
use gpui::{
    AnyElement, AnyWindowHandle, App, ClickEvent, Entity, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Pixels, SharedString, Styled as _, Window, div,
};
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme as _, Sizable as _};

use crate::model::issues::IssueTarget;
use crate::model::issues::forge_open::ForgeRef;
use crate::model::worktree_marks;
use crate::state::app::AppState;
use crate::state::dock::show_terminal_tab;
use crate::state::review::{Preview, ReviewState};
use crate::strings::chat::composer as words;
use crate::ui::main_window::MainWindow;

/// What a click on a chip does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChipClick {
    /// Opens its file in a preview tab.
    Preview,
    /// Shows its folder in the file manager.
    Reveal,
    /// Opens its Linear issue in the Issues view.
    Linear,
    /// Opens its Kaneo page in the browser.
    Kaneo,
    /// Opens its GitHub or GitLab issue in the Issues view.
    ForgeIssue,
    /// Opens its page in the browser.
    Browser,
    /// Brings its Session's tab to the front.
    Chat,
    /// Shows its terminal in the Dock.
    Terminal,
}

impl ChipClick {
    /// Returns the click action for a chip of `kind`, using the browser for Kaneo pages.
    pub(crate) const fn of(kind: AttachmentKind) -> Self {
        match kind {
            AttachmentKind::Folder => Self::Reveal,
            AttachmentKind::File
            | AttachmentKind::Image
            | AttachmentKind::Text
            | AttachmentKind::TerminalSelection
            | AttachmentKind::Diff
            | AttachmentKind::ReviewThreads
            | AttachmentKind::Issue => Self::Preview,
            AttachmentKind::LinearIssue => Self::Linear,
            AttachmentKind::KaneoIssue => Self::Kaneo,
            AttachmentKind::GithubIssue | AttachmentKind::GitlabIssue => Self::ForgeIssue,
            AttachmentKind::PullRequest | AttachmentKind::MergeRequest => Self::Browser,
            AttachmentKind::Session => Self::Chat,
            AttachmentKind::Terminal => Self::Terminal,
        }
    }

    /// Returns the tooltip of the chip for `attachment`.
    pub(crate) fn tip_of(attachment: &Attachment) -> String {
        Self::of(attachment.kind).tip_text(&attachment.name)
    }

    /// The chip's tooltip: what a click does, naming the file.
    pub(crate) fn tip_text(self, name: &str) -> String {
        match self {
            Self::Preview => words::open_attachment(name),
            Self::Reveal => words::reveal_attachment(name),
            Self::Linear => words::open_in_linear(name),
            Self::Kaneo => words::open_in_kaneo(name),
            Self::ForgeIssue => words::open_in_issues(name),
            Self::Browser => words::open_in_browser(name),
            Self::Chat => words::show_chat(name),
            Self::Terminal => words::show_terminal(name),
        }
    }
}

/// The Child worktree a chat of `session` reads its files in: the one it
/// runs in while that is live, else the root, which holds what a merged
/// child left.
pub(crate) fn worktree_of(state: &AppState, session: SessionId) -> Option<WorktreeId> {
    child_of(state, session).map(|child| child.id)
}

/// The Child worktree a chat of `session` reads the file at `path` in: the
/// one [`worktree_of`] names for a relative or home path and for one inside
/// that child's folder, and none for any other absolute path, which is the
/// same file from every chat and so opens one tab.
pub(crate) fn worktree_for(
    state: &AppState,
    session: SessionId,
    path: &Path,
) -> Option<WorktreeId> {
    let child = child_of(state, session)?;
    let own = !path.is_absolute()
        || child
            .path
            .as_deref()
            .is_some_and(|folder| path.starts_with(folder));
    own.then_some(child.id)
}

/// The live Child worktree `session` runs in, when it runs in one.
fn child_of(state: &AppState, session: SessionId) -> Option<&WorktreeSummary> {
    let store = state.store();
    let session = store.sessions.get(&session)?;
    let workspace = store.workspace(session.workspace)?;
    worktree_marks::of_session(workspace, session)
        .filter(|child| child.state == WorktreeState::Live)
}

/// The preview of the file at `path`, as an attachment names it: relative
/// to `worktree` of `workspace` (`None`: the root), or absolute outside it.
pub(crate) fn preview_of(
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    path: &Path,
) -> Option<Preview> {
    let file = if path.is_absolute() {
        FileRef::External {
            path: path.to_path_buf(),
        }
    } else {
        FileRef::Workspace {
            path: RepoPath::parse(&path.to_string_lossy()).ok()?,
        }
    };
    Some(Preview::File {
        workspace,
        worktree,
        file,
    })
}

/// Does what a click on the chip of `kind` at `path` of `workspace` does,
/// in `window`.
///
/// `app` is the app state, `(workspace, kind)` the chip's Workspace and kind,
/// `session` the Session whose chat holds it (none for a draft, whose files
/// are the root's), `path` its target, `window` the window to act in and `cx` the app. A
/// folder of another Machine can't be shown in this one's file manager, so a
/// Reveal there toasts an error instead.
pub(crate) fn click(
    app: &Entity<AppState>,
    (workspace, kind): (WorkspaceId, AttachmentKind),
    session: Option<SessionId>,
    path: &Path,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    match ChipClick::of(kind) {
        ChipClick::Preview => {
            let worktree = session.and_then(|session| worktree_for(app.read(cx), session, path));
            open(workspace, worktree, path, window, cx);
        }
        ChipClick::Reveal => {
            if is_remote(app.read(cx), workspace) {
                crate::state::toast::error(window, crate::strings::folders::REVEAL_REMOTE, cx);
            } else if let Some(folder) = absolute(app, (workspace, session), path, cx) {
                cx.reveal_path(&folder);
            }
        }
        ChipClick::Linear => open_linear(app, &path.to_string_lossy(), cx),
        ChipClick::ForgeIssue => {
            open_forge(app, workspace, path.to_string_lossy().into_owned(), cx);
        }
        ChipClick::Kaneo | ChipClick::Browser => browse(&path.to_string_lossy(), cx),
        ChipClick::Chat => show_chat(app, &path.to_string_lossy(), cx),
        ChipClick::Terminal => show_terminal(workspace, &path.to_string_lossy(), window, cx),
    }
}

/// Whether the chip of `kind` for `path` was clicked and `state` is still
/// reading its issue.
pub(crate) fn loading(state: &AppState, kind: AttachmentKind, path: &Path) -> bool {
    ChipClick::of(kind) == ChipClick::ForgeIssue && state.link_pending(&path.to_string_lossy())
}

/// The mark a chip of `attachment` shows in its icon's place, `size` wide,
/// while `state` reads the issue its click asked for; `None` otherwise.
pub(crate) fn loading_for(
    state: &AppState,
    attachment: &Attachment,
    size: Pixels,
    cx: &App,
) -> Option<AnyElement> {
    loading(state, attachment.kind, &attachment.path).then(|| loading_mark(size, cx))
}

/// The mark a chip shows in its icon's place, `size` wide, while the issue its
/// click asked for is read.
pub(crate) fn loading_mark(size: Pixels, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .debug_selector(|| "chip-loading".to_owned())
        .child(
            Spinner::new()
                .with_size(size)
                .color(cx.theme().muted_foreground),
        )
        .into_any_element()
}

/// Whether `workspace` lives on another computer, whose files this
/// Machine's file manager and system viewer can't reach.
///
/// `state` is the app's state and `workspace` the Workspace asked about.
/// Returns `true` when its client has no local socket.
pub(crate) fn is_remote(state: &AppState, workspace: WorkspaceId) -> bool {
    state
        .client_of(state.key(workspace))
        .is_some_and(|client| client.socket().is_none())
}

/// Shows the terminal whose id is `id` in `workspace`'s Dock, opening it,
/// in `window`'s Main window. One that has ended has no tab, and the Dock
/// shows the one it would have shown. Deferred past `cx`'s current update: a
/// click's window is out of reach until its handler returns.
fn show_terminal(workspace: WorkspaceId, id: &str, window: AnyWindowHandle, cx: &mut App) {
    let Ok(terminal) = id.parse::<TerminalId>() else {
        return;
    };
    cx.defer(move |cx| {
        let Some(main) = main_window(window, cx) else {
            return;
        };
        let layout = main.read(cx).layout().clone();
        show_terminal_tab(&layout, workspace, terminal, cx);
    });
}

/// Brings the tab of the Session whose id is `id` to the front, in its
/// Workspace, while it is open; a closed one has no tab to show.
pub(super) fn show_chat(app: &Entity<AppState>, id: &str, cx: &mut App) {
    let Ok(session) = id.parse::<SessionId>() else {
        return;
    };
    let open = app.read(cx).store().sessions.get(&session);
    let Some(workspace) = open
        .filter(|summary| summary.state != SessionState::Closed)
        .map(|summary| summary.workspace)
    else {
        return;
    };
    let app = app.clone();
    // Deferred: a click may come while the app's state is being updated.
    cx.defer(move |cx| crate::ui::palette::open_chat(workspace, session, &app, cx));
}

/// Opens `url` in the browser when it is a web page: a message's link may
/// come from another Machine, so nothing else reaches the system's opener.
/// `cx` opens it.
fn browse(url: &str, cx: &App) {
    if markdown::is_web(url) {
        cx.open_url(url);
    }
}

/// Opens the Linear issue whose page is `url` in the Issues view, through
/// the account of its organization; in the browser when no account here
/// reaches it.
///
/// Deferred: a click may come while the app's state is being updated.
fn open_linear(app: &Entity<AppState>, url: &str, cx: &mut App) {
    let found = linear_issue(url).and_then(|(organization, identifier)| {
        let info = app.read(cx).issues().info.as_ref()?;
        let account = info
            .linear
            .iter()
            .find(|account| account.url_key.eq_ignore_ascii_case(organization))?;
        Some((account.id, identifier.to_owned()))
    });
    let Some((account, identifier)) = found else {
        browse(url, cx);
        return;
    };
    let app = app.clone();
    cx.defer(move |cx| {
        app.update(cx, |app, cx| {
            app.reveal_issue(account.into(), identifier, cx);
        });
    });
}

/// Follows the GitHub or GitLab issue chip for `url` in a chat of
/// `workspace`. The chip holds the page alone, so the forge's id comes from
/// the Workspace when it was made from that page. Deferred past `cx`'s current
/// update.
fn open_forge(app: &Entity<AppState>, workspace: WorkspaceId, url: String, cx: &mut App) {
    let app = app.clone();
    cx.defer(move |cx| {
        app.update(cx, |app, cx| {
            let id = app
                .store()
                .workspace(workspace)
                .and_then(|held| held.issue_page.as_ref())
                .filter(|page| page.url == url)
                .and_then(|page| page.id.clone());
            app.reveal_target(IssueTarget::Forge(ForgeRef { url, id }), cx);
        });
    });
}

/// A Linear issue's page, `https://linear.app/<urlKey>/issue/<identifier>/…`,
/// as its organization's `urlKey` and its identifier; a query or a
/// fragment, `#comment-…`, is no part of either.
fn linear_issue(url: &str) -> Option<(&str, &str)> {
    let page = url.split(['?', '#']).next()?;
    let mut parts = page.strip_prefix("https://linear.app/")?.split('/');
    let organization = parts.next().filter(|key| !key.is_empty())?;
    if parts.next()? != "issue" {
        return None;
    }
    let identifier = parts.next().filter(|identifier| !identifier.is_empty())?;
    Some((organization, identifier))
}

/// `path` on disk: as it is when absolute, else under the live Child worktree
/// `session` runs in, else under `workspace`'s worktree once its detail came.
/// `app` is the app's state and `cx` the app; `None` while a folder to join it
/// to is unknown.
fn absolute(
    app: &Entity<AppState>,
    (workspace, session): (WorkspaceId, Option<SessionId>),
    path: &Path,
    cx: &App,
) -> Option<PathBuf> {
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    if let Some(child) = session.and_then(|session| child_of(app.read(cx), session)) {
        return child.path.as_ref().map(|folder| folder.join(path));
    }
    let model = app.read(cx).model(workspace)?.clone();
    let root = model.read(cx).detail()?.path.clone();
    Some(root.join(path))
}

/// Opens the file at `path` of `worktree` of `workspace` in a preview tab of `window`'s
/// Main window, or brings its tab to the front.
pub(crate) fn open(
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    path: &Path,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    if let Some(preview) = preview_of(workspace, worktree, path) {
        show(preview, window, cx);
    }
}

/// What a click on a link in an answer of `workspace`'s does: a web
/// address opens in the browser, and no other scheme reaches the system
/// (an agent may write `smb://` or an app's own scheme); a file opens in a
/// preview tab, its path as the agent wrote it for the daemon to resolve
/// from the worktree (`FileRef::External`). gpui-base's own default hands
/// every link to the system, which can't open a path.
pub(crate) fn on_link(
    workspace: Option<WorkspaceId>,
    session: Option<SessionId>,
) -> impl Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + Send + Sync + 'static {
    move |url, event, window, cx| {
        if !markdown::opens_link(event) {
            return;
        }
        match (markdown::link_target(url), workspace) {
            (LinkTarget::Address, _) => browse(url, cx),
            (LinkTarget::File(path) | LinkTarget::Relative(path), Some(workspace)) => {
                let worktree = session.and_then(|session| {
                    crate::ui::chat::timeline::row::app(cx)
                        .and_then(|app| worktree_for(app.read(cx), session, &path))
                });
                let file = FileRef::External { path };
                show(
                    Preview::File {
                        workspace,
                        worktree,
                        file,
                    },
                    window.window_handle(),
                    cx,
                );
            }
            (LinkTarget::File(_) | LinkTarget::Relative(_) | LinkTarget::Unknown, _) => {}
        }
    }
}

/// Opens `preview` in a tab of `window`'s Main window, or brings its tab
/// to the front.
pub(crate) fn show(preview: Preview, window: AnyWindowHandle, cx: &mut App) {
    // Deferred: a click's window is out of reach until its handler returns.
    cx.defer(move |cx| {
        if let Some(review) = review_of(window, cx) {
            review.update(cx, |review, cx| review.open(preview, cx));
        }
    });
}

/// The review state of `window`'s Main window, if it is one.
pub(crate) fn review_of(window: AnyWindowHandle, cx: &mut App) -> Option<Entity<ReviewState>> {
    let main = main_window(window, cx)?;
    Some(main.read(cx).review().clone())
}

/// `window`'s Main window, if it is one.
fn main_window(window: AnyWindowHandle, cx: &mut App) -> Option<Entity<MainWindow>> {
    window
        .update(cx, |root, _, cx| {
            let view = root
                .downcast::<gpui::base::Root>()
                .ok()?
                .read(cx)
                .view()
                .clone();
            view.downcast::<MainWindow>().ok()
        })
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_client::{
        FileRef, SessionState, SessionSummary, WorkspacesEvent, WorktreeSummary,
    };
    use ensemblr_core::{
        BranchName, HarnessId, SessionId, WorkspaceId, WorktreeId, WorktreeName, WorktreeState,
    };
    use gpui::{AppContext as _, Entity, TestAppContext};

    use super::{absolute, browse, linear_issue, preview_of, worktree_for};
    use crate::model::workspaces::testing::{project, workspace, workspace_id};
    use crate::state::app::{AppState, Feed};
    use crate::state::review::Preview;

    #[gpui::test]
    fn only_a_web_address_reaches_the_systems_opener(cx: &mut TestAppContext) {
        for other in [
            "smb://attacker.example/share",
            "someapp://run?cmd=x",
            "file:///etc/passwd",
            "javascript:alert(1)",
        ] {
            cx.update(|cx| browse(other, cx));
            assert_eq!(cx.opened_url(), None, "{other}");
        }
        for web in [
            "https://example.com/ci",
            "http://localhost:3000",
            "HTTPS://example.com",
        ] {
            cx.update(|cx| browse(web, cx));
            assert_eq!(cx.opened_url().as_deref(), Some(web));
        }
    }

    #[test]
    fn a_chip_opens_a_worktree_file_or_one_outside_it() {
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
        let stored = preview_of(
            workspace,
            None,
            Path::new(".context/attachments/ab/issue-TSC-333.md"),
        );
        assert!(matches!(
            stored,
            Some(Preview::File { file: FileRef::Workspace { path }, .. })
                if path.as_str() == ".context/attachments/ab/issue-TSC-333.md"
        ));
        let outside = preview_of(workspace, None, Path::new("/tmp/notes.txt"));
        assert!(matches!(
            outside,
            Some(Preview::File { file: FileRef::External { path }, .. })
                if path == Path::new("/tmp/notes.txt")
        ));
    }

    /// Workspace 1 with a live Child worktree at `/work/child` and a Session
    /// running in it, known to the app of `cx`. Returns the app and both ids.
    fn child_session(cx: &mut TestAppContext) -> (Entity<AppState>, SessionId, WorktreeId) {
        let mut summary = workspace(1, 1, "Review the diff");
        let child = WorktreeSummary {
            id: WorktreeId::from_uuid(uuid::Uuid::from_u128(7)),
            name: WorktreeName::new("parser").unwrap(),
            branch: BranchName::new("you/alpha--parser").unwrap(),
            state: WorktreeState::Live,
            ahead: None,
            behind: None,
            dirty: None,
            sessions: 1,
            working: 0,
            path: Some("/work/child".into()),
        };
        summary.children = vec![child.clone()];
        let mut session = SessionSummary::new(
            SessionId::from_uuid(uuid::Uuid::from_u128(2)),
            workspace_id(1),
            HarnessId::ClaudeCode,
            None,
            SessionState::Idle,
        );
        session.worktree = Some(child.id);
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.receive(
                Feed::Event(WorkspacesEvent::Resubscribed {
                    projects: vec![project(1, "ensemblr")],
                    workspaces: vec![summary],
                    sessions: vec![session.clone()],
                    harnesses: Vec::new(),
                }),
                cx,
            );
        });
        (app, session.id, child.id)
    }

    #[gpui::test]
    fn only_a_path_that_is_the_childs_own_is_read_in_the_child(cx: &mut TestAppContext) {
        let (app, session, child) = child_session(cx);
        app.read_with(cx, |app, _| {
            let read_in = |path: &str| worktree_for(app, session, Path::new(path));
            for own in ["/work/child/a.rs", "src/a.rs", "~/notes.md"] {
                assert_eq!(read_in(own), Some(child), "{own}");
            }
            for shared in ["/tmp/notes.md", "/work/root/a.rs", "/work/child-2/a.rs"] {
                assert_eq!(read_in(shared), None, "{shared}");
            }
        });
    }

    #[gpui::test]
    fn a_childs_relative_folder_is_revealed_under_the_child(cx: &mut TestAppContext) {
        let (app, session, _) = child_session(cx);
        let folder = cx.read(|cx| {
            absolute(
                &app,
                (workspace_id(1), Some(session)),
                Path::new("docs"),
                cx,
            )
        });
        assert_eq!(folder, Some("/work/child/docs".into()));
    }

    #[test]
    fn a_linear_page_names_its_organization_and_its_issue() {
        assert_eq!(
            linear_issue("https://linear.app/acme/issue/TSC-326/fix-the-login"),
            Some(("acme", "TSC-326"))
        );
        assert_eq!(
            linear_issue("https://linear.app/acme/issue/ENG-1"),
            Some(("acme", "ENG-1"))
        );
        assert_eq!(
            linear_issue("https://linear.app/acme/issue/ENG-1#comment-9"),
            Some(("acme", "ENG-1"))
        );
        assert_eq!(
            linear_issue("https://linear.app/acme/issue/ENG-1?view=board"),
            Some(("acme", "ENG-1"))
        );
        for other in [
            "https://linear.app/acme/project/roadmap",
            "https://linear.app//issue/ENG-1",
            "https://linear.app/acme/issue/",
            "https://github.com/acme/app/issues/8",
            "http://linear.app/acme/issue/ENG-1",
        ] {
            assert_eq!(linear_issue(other), None, "{other}");
        }
    }
}
