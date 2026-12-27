//! B8's scenes: the Copy settings dialog, the Copy sign-in dialog with the
//! file-store warning, and Open in for a Workspace on another Environment
//! (phase 19, part B §10.5).

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::settings::{OpenTarget, OpenTargets};
use ensemblr_core::desktop_entry::TargetKind;
use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::settings::{on_pane, state};
use crate::model::settings::Pane;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::environments::copy::{CopyPlan, What};
use crate::state::prefs::Prefs;
use crate::ui::integrations::copy_sign_in;
use crate::ui::open_in;
use crate::ui::settings::copy_settings;
use crate::ui::snapshots::{Chromes, Scene};

/// Returns this module's scenes, each at every size in both chromes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("environment-copy-settings", settings),
        scene("environment-copy-sign-in", sign_in),
        scene("copy-sign-in-gitlab", sign_in_gitlab),
        scene("copy-sign-in-self-managed", sign_in_self_managed),
        scene("environment-open-in-remote", open_in_remote),
    ]
}

/// The Copy settings dialog over the General pane: takes the `chrome`, the
/// `window` and `cx` to build it, and returns the view behind the dialog.
fn settings(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = on_pane(state(), Pane::General, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        if let Some(dialog) = copy_settings::open(&app, window, cx) {
            dialog.update(cx, |dialog, cx| {
                dialog.plan_is(
                    CopyPlan {
                        count: 14,
                        left_out: vec![
                            "theme",
                            "terminal.font",
                            "dictation.enabled",
                            "claude.executablePath",
                        ],
                    },
                    cx,
                );
            });
        }
    });
    view
}

/// The sign-ins the dialog lists, `glab`'s for gitlab.com among them.
fn what() -> Vec<What> {
    vec![
        What::Gh,
        What::Glab {
            host: "gitlab.com".to_owned(),
        },
        What::Linear,
        What::Kaneo {
            account: ensemblr_core::integrations::KaneoAccountId::default(),
            label: "Northstar".to_owned(),
            expires_at: None,
        },
        What::Infisical {
            account: InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(7)),
            label: "Acme platform".to_owned(),
        },
    ]
}

/// The Copy sign-in dialog with the row at `chosen` picked: takes the
/// `chrome`, the `window` and `cx` to build it, and returns the view behind
/// the dialog.
fn sign_in_at(chosen: usize, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = on_pane(state(), Pane::Integrations, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        if let Some(dialog) = copy_sign_in::open(&app, window, cx) {
            dialog.update(cx, |dialog, cx| dialog.fixture(what(), chosen, true, cx));
        }
    });
    view
}

/// The dialog with `gh` picked: takes the `chrome`, the `window` and `cx` to
/// build it, and returns the view behind the dialog.
fn sign_in(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    sign_in_at(0, chrome, window, cx)
}

/// The dialog with GitLab picked: the host field, and the notes on a browser
/// sign-in's expiry and on the other computer's environment token. Takes the
/// `chrome`, the `window` and `cx` to build it, and returns the view behind
/// the dialog.
fn sign_in_gitlab(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    sign_in_at(1, chrome, window, cx)
}

/// The dialog with a self-managed host typed for GitLab, which stands beside
/// the row's name: takes the `chrome`, the `window` and `cx` to build it, and
/// returns the view behind the dialog.
fn sign_in_self_managed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = on_pane(state(), Pane::Integrations, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        if let Some(dialog) = copy_sign_in::open(&app, window, cx) {
            dialog.update(cx, |dialog, cx| {
                dialog.fixture(what(), 1, false, cx);
                dialog.type_host("git.acme.dev", window, cx);
            });
        }
    });
    view
}

/// Three editors that can open a folder over SSH, a terminal and a file
/// manager that can't.
fn targets() -> Vec<OpenTarget> {
    [
        (
            "code.desktop",
            "Visual Studio Code",
            TargetKind::Editor,
            true,
        ),
        ("cursor.desktop", "Cursor", TargetKind::Editor, true),
        ("dev.zed.Zed.desktop", "Zed", TargetKind::Editor, true),
        (
            "org.kde.konsole.desktop",
            "Konsole",
            TargetKind::Terminal,
            false,
        ),
        (
            "org.kde.dolphin.desktop",
            "Dolphin",
            TargetKind::FileManager,
            false,
        ),
    ]
    .into_iter()
    .map(|(id, name, kind, ssh)| OpenTarget {
        id: id.to_owned(),
        name: name.to_owned(),
        kind,
        icon: None,
        ssh,
    })
    .collect()
}

/// Returns the Open in menu of a Workspace on another Environment, shown on
/// its own in `window` through `cx`: the title band draws a Workspace from
/// the own Store only, so the menu stands as it looks beside the split
/// button.
fn open_in_remote(_: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut state = state();
    state.fold_into_saved(
        0,
        WorkspacesEvent::ProjectChanged(project(100, "studio-app")),
    );
    state.fold_into_saved(
        0,
        WorkspacesEvent::WorkspaceChanged(workspace(100, 100, "Remote refactor")),
    );
    let app = cx.new(|_| state.selecting(workspace_id(100)));
    Prefs::offline(&app, cx);
    let menu = Prefs::get(cx)
        .map(|prefs| prefs.open_in.clone())
        .and_then(|held| {
            held.update(cx, |held, cx| {
                held.receive(
                    OpenTargets {
                        targets: targets(),
                        primary: Some("code.desktop".to_owned()),
                    },
                    cx,
                );
            });
            open_in::show_menu(&app, &held, workspace_id(100), window, cx);
            held.read(cx).menu().map(|shown| shown.menu.clone())
        });
    cx.new(|_| MenuFrame(menu)).into()
}

/// The open menu on the window's own surface.
struct MenuFrame(Option<gpui::Entity<gpui_component::menu::PopupMenu>>);

impl gpui::Render for MenuFrame {
    fn render(
        &mut self,
        _: &mut Window,
        cx: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{ParentElement as _, Styled as _};
        use gpui_component::ActiveTheme as _;
        gpui::div()
            .size_full()
            .p_8()
            .w(gpui::px(420.))
            .bg(cx.theme().background)
            .children(self.0.clone())
    }
}
