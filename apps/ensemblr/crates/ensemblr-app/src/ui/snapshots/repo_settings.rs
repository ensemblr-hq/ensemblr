//! Builder A's scenes: the Repository panes (plan §3.6 #18–26) for the
//! concierge Project of the crowded fixture, from fixture
//! `RepoSettingsView`s fed straight to each pane's state. Secrets is phase
//! 14's body and has no scene yet. Each opens the Main window on
//! `View::Settings(Route { pane, project })`, in C's shell.

use std::path::PathBuf;

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::settings::{
    DiffLine, DiffLineKind, LayerValue, MergePreview, MergeToken, RepoFile, RepoKey, RepoKeyView,
    RepoSettingsView,
};
use ensemblr_core::automation::pickup::PickupSettings;
use ensemblr_core::layers::Provenance;
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_core::settings::Scripts;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use serde_json::{Value, json};

use super::fixtures::crowded;
use super::settings::{snapshot, usual};
use super::terminals::SETUP_SCRIPT;
use super::{Chromes, Scene};
use crate::model::View;
use crate::model::automations::OpenLog;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::{project, project_id, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::automations::Fixture as AutomationsFixture;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::state::repo_settings::{Fixture, Merge};
use crate::ui::main_window::MainWindow;

/// The concierge Project of [`crowded`], and its first live Workspace.
pub(super) const PROJECT: u128 = 2;
const WORKSPACE: u128 = 6;

/// The committed file the fixture reads: the concierge repository's own.
const COMMITTED: &str =
    include_str!("../../../../ensemblr-core/tests/fixtures/concierge.settings.toml");

/// Every Repository scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("repo-environment", environment),
        scene("repo-git", git),
        scene("settings-gitlab-forge-row", forge_row),
        scene("repo-scripts", scripts),
        scene("repo-settings-file", settings_file),
        scene("repo-actions", actions),
        scene("repo-security", security),
        scene("repo-scripts-no-workspace", scripts_no_workspace),
        scene("repo-settings-file-conflict", settings_file_conflict),
        scene(
            "repo-settings-file-no-workspace",
            settings_file_no_workspace,
        ),
    ]
}

/// The Environment pane.
fn environment(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(Pane::RepoEnvironment, Merge::Idle, chrome, window, cx)
}

/// The Git pane with the forge row: GitLab chosen by the user, GitHub
/// committed, so the committed value wins and the user's own one is shadowed.
pub(super) fn forge_row(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut view = checkout();
    view.keys.retain(|shown| shown.key != RepoKey::Forge);
    view.keys.push(key(
        RepoKey::Forge,
        vec![
            layer(Provenance::Committed, json!("gitlab")),
            layer(Provenance::Personal, json!("github")),
        ],
        None,
    ));
    framed(
        Pane::RepoGit,
        crowded(),
        view,
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// The command the fixtures run before a Workspace is archived.
const ARCHIVE_SCRIPT: &str = "just clean";

/// The Git pane.
fn git(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(Pane::RepoGit, Merge::Idle, chrome, window, cx)
}

fn scripts(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(
        Pane::RepoScripts,
        crowded(),
        on_workspace(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// The Settings file pane with a clean publish previewed.
fn settings_file(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let merge = Merge::Previewed {
        workspace: workspace_id(WORKSPACE),
        preview: MergePreview::Clean {
            token: MergeToken("fixture".to_owned()),
            diff: diff(),
        },
    };
    pane(Pane::RepoSettingsFile, merge, chrome, window, cx)
}

/// The Settings file pane with a publish that conflicts.
fn settings_file_conflict(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let merge = Merge::Previewed {
        workspace: workspace_id(WORKSPACE),
        preview: MergePreview::Conflicted { count: 2 },
    };
    pane(Pane::RepoSettingsFile, merge, chrome, window, cx)
}

/// The Actions pane.
fn actions(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(Pane::RepoActions, Merge::Idle, chrome, window, cx)
}

/// The Security pane.
fn security(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(Pane::RepoSecurity, Merge::Idle, chrome, window, cx)
}

/// The Scripts pane with no Workspace to run them in.
fn scripts_no_workspace(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    no_workspace(Pane::RepoScripts, chrome, window, cx)
}

/// The Settings file pane with no Workspace to publish to: its "Publish to"
/// menu draws disabled.
fn settings_file_no_workspace(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    no_workspace(Pane::RepoSettingsFile, chrome, window, cx)
}

/// Returns `pane` for a Project with no Workspace and no automation, drawn
/// with `chrome` in `window` and built with `cx`.
fn no_workspace(pane: Pane, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(PROJECT, "concierge")],
        workspaces: Vec::new(),
        sessions: Vec::new(),
        harnesses: Vec::new(),
    }));
    let none = super::automations::project_list(Vec::new(), false, None);
    app.fold(Feed::Event(WorkspacesEvent::AutomationsChanged(none)));
    framed(pane, app, checkout(), Merge::Idle, chrome, window, cx)
}

/// [`framed`] as most scenes show a pane: the crowded app, the checkout's
/// settings and the merge at `merge`.
fn pane(pane: Pane, merge: Merge, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(pane, crowded(), checkout(), merge, chrome, window, cx)
}

/// The Main window on Settings at `pane` for the concierge Project, its
/// pane's state fed `view` and `merge`.
pub(super) fn framed(
    pane: Pane,
    app: AppState,
    view: RepoSettingsView,
    merge: Merge,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    framed_with(None, pane, app, view, merge, chrome, window, cx)
}

/// [`framed`] with the Automations section's log panel showing `log`: the
/// section asks no daemon in a scene, so it shows only what the store holds
/// and this.
#[expect(
    clippy::too_many_arguments,
    reason = "framed's seven, and the log the Automations section shows"
)]
pub(super) fn framed_with(
    log: Option<OpenLog>,
    pane: Pane,
    app: AppState,
    view: RepoSettingsView,
    merge: Merge,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (main, _) = opened(log, pane, app, view, merge, chrome, window, cx);
    main
}

/// [`framed_with`] handing back the app's state too, for a scene that shows
/// another Project's pane than [`PROJECT`]'s.
#[expect(
    clippy::too_many_arguments,
    reason = "framed_with's eight, which it hands on"
)]
pub(super) fn opened(
    log: Option<OpenLog>,
    pane: Pane,
    app: AppState,
    view: RepoSettingsView,
    merge: Merge,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (AnyView, gpui::Entity<AppState>) {
    cx.set_global(Fixture { view, merge });
    cx.set_global(AutomationsFixture { log });
    let app = cx.new(|_| app);
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        config.update(cx, |config, cx| config.receive(snapshot(&usual()), cx));
    }
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    let route = Route {
        pane,
        project: Some(project_id(PROJECT)),
    };
    app.update(cx, |app, cx| app.show(View::Settings(route), cx));
    (main.into(), app)
}

fn layer(provenance: Provenance, value: Value) -> LayerValue {
    LayerValue { provenance, value }
}

/// A key whose value comes from its first layer, or from `built_in`.
fn key(key: RepoKey, layers: Vec<LayerValue>, built_in: Option<Value>) -> RepoKeyView {
    let effective = layers.first().cloned().or_else(|| {
        built_in.map(|value| LayerValue {
            provenance: Provenance::BuiltIn,
            value,
        })
    });
    RepoKeyView {
        key,
        effective,
        layers,
    }
}

/// The concierge Project's settings as the daemon reads them from its
/// checkout: the committed file, shadowed and winning Personal rows, a
/// config.json default or two, one prompt overridden.
pub(super) fn checkout() -> RepoSettingsView {
    use Provenance::{Committed, Personal, UserDefault};
    let parsed = ensemblr_core::settings::parse(COMMITTED);
    let committed_env = json!({ "RUST_LOG": "info" });
    let personal_env = json!({ "RUST_LOG": "debug", "CONCIERGE_MAC_HOST": "192.0.2.10" });
    let user_env = json!({ "EDITOR": "hx" });
    let mut keys = vec![
        key(
            RepoKey::BranchFrom,
            vec![
                layer(Committed, json!("master")),
                layer(Personal, json!("develop")),
            ],
            None,
        ),
        key(RepoKey::Forge, Vec::new(), Some(json!("auto"))),
        key(RepoKey::BranchPrefix, Vec::new(), Some(json!("you/"))),
        key(
            RepoKey::RemoteOrigin,
            vec![layer(Personal, json!("upstream"))],
            None,
        ),
        key(
            RepoKey::DeleteLocalBranchOnArchive,
            vec![layer(UserDefault, json!(true))],
            None,
        ),
        key(
            RepoKey::ArchiveAfterMerge,
            vec![layer(Personal, json!(true))],
            None,
        ),
        key(RepoKey::UpdateBaseAfterMerge, Vec::new(), Some(json!(true))),
        key(
            RepoKey::SetUpstreamOnPush,
            vec![layer(Committed, json!(false)), layer(Personal, json!(true))],
            None,
        ),
        key(RepoKey::ShowUpstreamIssues, Vec::new(), Some(json!(false))),
        key(
            RepoKey::FilesToCopy,
            vec![
                layer(Personal, json!([".env.local", "config/*.local.yml"])),
                layer(UserDefault, json!([".env", ".envrc"])),
            ],
            None,
        ),
        key(
            RepoKey::SetupScript,
            vec![layer(Committed, json!(SETUP_SCRIPT))],
            None,
        ),
        key(
            RepoKey::ArchiveScript,
            vec![layer(Committed, json!(ARCHIVE_SCRIPT))],
            None,
        ),
        key(RepoKey::RunMode, Vec::new(), Some(json!("concurrent"))),
        key(RepoKey::AutoRunAfterSetup, Vec::new(), Some(json!(false))),
        RepoKeyView {
            key: RepoKey::EnvironmentVariables,
            effective: Some(layer(
                Committed,
                json!({ "RUST_LOG": "info", "CONCIERGE_MAC_HOST": "192.0.2.10", "EDITOR": "hx" }),
            )),
            layers: vec![
                layer(Committed, committed_env),
                layer(Personal, personal_env),
                layer(UserDefault, user_env),
            ],
        },
        key(
            RepoKey::PermissionMode,
            vec![
                layer(Personal, json!("approval-required")),
                layer(UserDefault, json!("workspace-trusted")),
            ],
            None,
        ),
    ];
    keys.extend(PromptKey::ALL.map(|prompt| key(RepoKey::Prompt(prompt), prompts(prompt), None)));
    RepoSettingsView {
        project: project_id(PROJECT),
        workspace: None,
        path: PathBuf::from("/home/you/code/concierge/.ensemblr/settings.toml"),
        file: RepoFile::Parsed,
        keys,
        scripts: Scripts {
            setup: Some(SETUP_SCRIPT.to_owned()),
            archive: Some(ARCHIVE_SCRIPT.to_owned()),
            ..parsed.settings.scripts
        },
        infisical: parsed.settings.infisical,
        diagnostics: parsed.diagnostics,
        stranded: true,
        pickup: PickupSettings::default(),
    }
}

/// Each prompt's layers: review overridden, the pull request's shared,
/// every new chat's from config.json.
fn prompts(prompt: PromptKey) -> Vec<LayerValue> {
    use Provenance::{Committed, Personal, UserDefault};
    match prompt {
        PromptKey::CodeReview => vec![
            layer(
                Personal,
                json!(
                    "Flag every unwrap outside tests, and any new public item without a doc comment."
                ),
            ),
            layer(
                Committed,
                json!(
                    "Check that every new code path has a test and that Concierge's snapshots still match."
                ),
            ),
        ],
        PromptKey::CreatePr => vec![layer(
            Committed,
            json!(
                "Say what changed and why in plain English, then how it was tested. Name the ADR it follows."
            ),
        )],
        PromptKey::General => vec![layer(UserDefault, json!("Answer in British English."))],
        PromptKey::FixErrors | PromptKey::ResolveConflicts | PromptKey::BranchRename => Vec::new(),
    }
}

/// The same, read from the first live Workspace's file.
pub(super) fn on_workspace() -> RepoSettingsView {
    RepoSettingsView {
        workspace: Some(workspace_id(WORKSPACE)),
        path: PathBuf::from(
            "/home/you/Ensemblr/workspaces/concierge/status-marks/.ensemblr/settings.toml",
        ),
        ..checkout()
    }
}

/// The checkout's stranded edit, a new run script, as it lands in the
/// Workspace's file.
fn diff() -> Vec<DiffLine> {
    let line = |kind, text: &str| DiffLine {
        kind,
        text: text.to_owned(),
    };
    vec![
        line(DiffLineKind::Context, "[scripts.run.app]"),
        line(
            DiffLineKind::Context,
            "command = \"nix develop -c just app\"",
        ),
        line(DiffLineKind::Context, "icon = \"monitor\""),
        line(DiffLineKind::Added, ""),
        line(DiffLineKind::Added, "[scripts.run.bench]"),
        line(
            DiffLineKind::Added,
            "command = \"nix develop -c just bench\"",
        ),
        line(DiffLineKind::Added, "icon = \"gauge\""),
        line(DiffLineKind::Context, ""),
        line(
            DiffLineKind::Removed,
            "# Linux only: runs `just check` on the Mac over SSH.",
        ),
        line(
            DiffLineKind::Added,
            "# Linux only: runs `just check` on the Mac over SSH (CONCIERGE_MAC_HOST).",
        ),
    ]
}
