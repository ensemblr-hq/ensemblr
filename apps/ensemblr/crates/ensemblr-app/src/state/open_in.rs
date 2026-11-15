//! Open in in the app (phase 15, Builder B): [`OpenIn`] loads the targets
//! once at the start and on the menu's Refresh, and launches one with the
//! app's display and activation token. Its menu, opened from the title
//! band's split button, a Workspace's row menu or the palette, is kept here
//! so whichever opened it, the split button draws it.

use ensemblr_client::ClientError;
use ensemblr_client::settings::{LaunchEnv, OpenTarget, OpenTargets};
use ensemblr_core::{RepoPath, WorkspaceId};
use gpui::{Context, Entity, Subscription, Task};
use gpui_component::menu::PopupMenu;

use crate::model::Connection;
use crate::model::open_in;
use crate::model::open_remote::{self, Mode};
use crate::runtime::Io;
use crate::state::app::AppState;

/// The variables a launched app takes from this session, which the daemon
/// may lack under systemd.
const DISPLAY_VARIABLES: [&str; 6] = [
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
    "DBUS_SESSION_BUS_ADDRESS",
    "DESKTOP_STARTUP_ID",
];

/// The menu while it is open.
pub(crate) struct OpenMenu {
    /// The Workspace it opens.
    pub(crate) workspace: WorkspaceId,
    /// The menu.
    pub(crate) menu: Entity<PopupMenu>,
    _dismissed: Subscription,
}

/// The targets and the primary.
pub(crate) struct OpenIn {
    app: Entity<AppState>,
    io: Option<Io>,
    targets: Vec<OpenTarget>,
    primary: Option<String>,
    /// The targets were asked for since the last connection.
    asked: bool,
    menu: Option<OpenMenu>,
    /// The menu was open when the chevron was pressed: it closes itself on
    /// the press, so the click that follows leaves it closed.
    open_at_press: bool,
    _connection: Option<Subscription>,
}

impl std::fmt::Debug for OpenIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenIn")
            .field("targets", &self.targets.len())
            .field("primary", &self.primary)
            .finish_non_exhaustive()
    }
}

impl OpenIn {
    /// Asks the daemon through `app`'s client on `io`; with no `io`, it
    /// shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        let connection = io.is_some().then(|| {
            cx.observe(&app, |this, app, cx| {
                let connected = app.read(cx).connection() == Connection::Ready;
                if connected && !this.asked {
                    this.refresh(false, cx);
                } else if !connected {
                    this.asked = false;
                }
            })
        });
        Self {
            app,
            io,
            targets: Vec::new(),
            primary: None,
            asked: false,
            menu: None,
            open_at_press: false,
            _connection: connection,
        }
    }

    /// Notes, as the chevron is pressed, whether the menu is open.
    pub(crate) fn note_press(&mut self) {
        self.open_at_press = self.menu.is_some();
    }

    /// Whether the menu was open when the chevron was last pressed, once.
    pub(crate) fn take_open_at_press(&mut self) -> bool {
        std::mem::take(&mut self.open_at_press)
    }

    /// The targets, editors first.
    pub(crate) fn targets(&self) -> &[OpenTarget] {
        &self.targets
    }

    /// The targets Open in offers for `workspace`, and how it opens it: the
    /// whole list for a Workspace here; for one on another Environment only
    /// the editors that can use its SSH details, or none (`Mode::Hidden`)
    /// without them (ADR 0190).
    pub(crate) fn targets_for(
        &self,
        workspace: WorkspaceId,
        cx: &gpui::App,
    ) -> (Vec<OpenTarget>, Mode) {
        let remote = self.app.read(cx).remote_of(workspace);
        let mode = open_remote::mode(remote, &self.targets);
        let targets = match &mode {
            Mode::Local => self.targets.clone(),
            Mode::Remote(ssh) => open_remote::remote_targets(&self.targets, ssh),
            Mode::Hidden => Vec::new(),
        };
        (targets, mode)
    }

    /// The primary's id.
    pub(crate) fn primary_id(&self) -> Option<&str> {
        self.primary.as_deref()
    }

    /// The primary target.
    pub(crate) fn primary(&self) -> Option<&OpenTarget> {
        open_in::primary(&self.targets, self.primary.as_deref())
    }

    /// Takes the daemon's answer: the one way the targets change.
    pub(crate) fn receive(&mut self, found: OpenTargets, cx: &mut Context<'_, Self>) {
        self.targets = found.targets;
        self.primary = found.primary;
        cx.notify();
    }

    /// Asks for the targets, looked for again with `rescan`.
    pub(crate) fn refresh(&mut self, rescan: bool, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), &self.io) else {
            return;
        };
        self.asked = true;
        let asked = io.run(async move { client.list_open_targets(rescan).await });
        cx.spawn(async move |this, cx| match asked.await {
            Some(Ok(found)) => {
                let _gone = this.update(cx, |this, cx| this.receive(found, cx));
            }
            Some(Err(error)) => tracing::warn!(%error, "couldn't list the Open in targets"),
            None => {}
        })
        .detach();
    }

    /// Opens `workspace`, or `path` inside it, in the target at `index`, or
    /// in the primary: the target becomes the primary. Resolves to the
    /// daemon's refusal, if any.
    pub(crate) fn open(
        &mut self,
        workspace: WorkspaceId,
        path: Option<RepoPath>,
        index: Option<usize>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<(), ClientError>> {
        let (targets, mode) = self.targets_for(workspace, cx);
        let target = match index {
            Some(index) => targets.get(index),
            None => open_in::primary(&targets, self.primary.as_deref()),
        };
        let (Some(target), Some(client), Some(io)) = (
            target.map(|target| target.id.clone()),
            self.app.read(cx).client().cloned(),
            &self.io,
        ) else {
            return Task::ready(Ok(()));
        };
        // The folder on the other computer, from its detail.
        let remote = match &mode {
            Mode::Remote(ssh) => {
                let path = self.app.read(cx).model(workspace).and_then(|model| {
                    model
                        .read(cx)
                        .detail()
                        .map(|detail| detail.path.to_string_lossy().into_owned())
                });
                match path {
                    Some(path) => Some(open_remote::folder(ssh, &path)),
                    None => return Task::ready(Err(ClientError::Unexpected)),
                }
            }
            Mode::Local => None,
            Mode::Hidden => return Task::ready(Ok(())),
        };
        self.primary = Some(target.clone());
        cx.notify();
        let asked = io.run(async move {
            match remote {
                Some(folder) => client.open_remote(target, folder, launch_env()).await,
                None => client.open_in(workspace, path, target, launch_env()).await,
            }
        });
        cx.background_executor()
            .spawn(async move { asked.await.unwrap_or(Err(ClientError::Disconnected)) })
    }

    /// The menu, while it is open.
    pub(crate) const fn menu(&self) -> Option<&OpenMenu> {
        self.menu.as_ref()
    }

    /// Keeps `menu` open for `workspace`, until it is dismissed.
    pub(crate) fn show_menu(
        &mut self,
        workspace: WorkspaceId,
        menu: Entity<PopupMenu>,
        cx: &mut Context<'_, Self>,
    ) {
        let dismissed = cx.subscribe(&menu, |this, _, _: &gpui::DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        });
        self.menu = Some(OpenMenu {
            workspace,
            menu,
            _dismissed: dismissed,
        });
        cx.notify();
    }

    /// Closes the menu.
    pub(crate) fn close_menu(&mut self, cx: &mut Context<'_, Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }
}

/// What a launched app needs from this session: its display, from a fixed
/// list, and an activation token when the session gave the app one.
// shortcut: GPUI doesn't hand out an xdg-activation token, so on Wayland
// KWin may not raise the app; ask GPUI for one when it can.
fn launch_env() -> LaunchEnv {
    LaunchEnv {
        activation_token: std::env::var("XDG_ACTIVATION_TOKEN").ok(),
        display: DISPLAY_VARIABLES
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), std::env::var(name).ok()?)))
            .collect(),
    }
}

#[cfg(test)]
mod remote_tests {
    use ensemblr_client::settings::OpenTarget;
    use ensemblr_client::{SshTarget, WorkspacesEvent};
    use ensemblr_core::EnvironmentId;
    use ensemblr_core::desktop_entry::TargetKind;
    use gpui::{AppContext as _, TestAppContext};

    use super::*;
    use crate::model::Connection;
    use crate::model::environment::Reach;
    use crate::model::workspaces::testing::{project, workspace, workspace_id};
    use crate::state::environments::EnvironmentConn;

    fn target(id: &str, ssh: bool) -> OpenTarget {
        OpenTarget {
            id: id.to_owned(),
            name: id.to_owned(),
            kind: TargetKind::Editor,
            icon: None,
            ssh,
        }
    }

    fn app_with_remote_workspace(cx: &mut TestAppContext, port: Option<u16>) -> Entity<AppState> {
        cx.new(|_| {
            let ssh = SshTarget {
                host: "studio".to_owned(),
                user: None,
                port,
                identity: None,
            };
            let mut conn = EnvironmentConn::saved(
                EnvironmentId::from_uuid(uuid::Uuid::from_u128(2)),
                "studio".to_owned(),
                Reach::Ssh(ssh, None),
            );
            conn.connection = Connection::Ready;
            let mut state = AppState::offline().with_environments(None, vec![conn]);
            state.fold_into_saved(0, WorkspacesEvent::ProjectChanged(project(9, "p")));
            state.fold_into_saved(0, WorkspacesEvent::WorkspaceChanged(workspace(9, 9, "w")));
            state
        })
    }

    fn found(
        cx: &mut TestAppContext,
        app: &Entity<AppState>,
        targets: Vec<OpenTarget>,
    ) -> Entity<OpenIn> {
        let open_in = cx.new(|cx| OpenIn::new(app.clone(), None, cx));
        open_in.update(cx, |open_in, cx| {
            open_in.receive(
                OpenTargets {
                    targets,
                    primary: None,
                },
                cx,
            );
        });
        open_in
    }

    #[gpui::test]
    fn a_remote_workspace_lists_only_editors_that_can_open_it_over_ssh(cx: &mut TestAppContext) {
        let app = app_with_remote_workspace(cx, None);
        let open_in = found(
            cx,
            &app,
            vec![target("code.desktop", true), target("kate.desktop", false)],
        );
        open_in.read_with(cx, |open_in, cx| {
            let (shown, mode) = open_in.targets_for(workspace_id(9), cx);
            assert_eq!(shown.len(), 1);
            assert!(matches!(mode, Mode::Remote(_)));
            let (here, mode) = open_in.targets_for(workspace_id(1), cx);
            assert_eq!(here.len(), 2);
            assert_eq!(mode, Mode::Local);
        });
    }

    #[gpui::test]
    fn open_in_is_hidden_for_a_remote_workspace_when_no_editor_has_an_ssh_mode(
        cx: &mut TestAppContext,
    ) {
        let app = app_with_remote_workspace(cx, None);
        let open_in = found(cx, &app, vec![target("kate.desktop", false)]);
        open_in.read_with(cx, |open_in, cx| {
            let (shown, mode) = open_in.targets_for(workspace_id(9), cx);
            assert_eq!(shown, []);
            assert_eq!(mode, Mode::Hidden);
        });
    }

    #[gpui::test]
    fn a_port_leaves_only_zed_for_a_remote_workspace(cx: &mut TestAppContext) {
        let app = app_with_remote_workspace(cx, Some(2222));
        let open_in = found(
            cx,
            &app,
            vec![
                target("code.desktop", true),
                target("dev.zed.Zed.desktop", true),
            ],
        );
        open_in.read_with(cx, |open_in, cx| {
            let (shown, _) = open_in.targets_for(workspace_id(9), cx);
            assert_eq!(
                shown.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
                ["dev.zed.Zed.desktop"]
            );
        });
    }
}
