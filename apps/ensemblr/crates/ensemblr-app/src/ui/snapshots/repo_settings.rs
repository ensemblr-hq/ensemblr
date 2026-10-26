//! Builder A's scenes: the Repository panes (plan §3.6 #18–26) for the
//! concierge Project of the crowded fixture, from fixture
//! `RepoSettingsView`s fed straight to each pane's state. Secrets is phase
//! 14's body and has no scene yet.
//!
//! The Settings shell is Builder C's, so each pane sits in a stand-in
//! frame here: the title band, the nav's 252 px, and the pane in the
//! panel's centred 720 px column under its name. Once C's `SettingsView`
//! draws, these scenes should open the Main window on
//! `View::Settings(Route { pane, project })` instead.

use std::path::PathBuf;

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::settings::{
    DiffLine, DiffLineKind, LayerValue, MergePreview, MergeToken, RepoFile, RepoKey, RepoKeyView,
    RepoSettingsView,
};
use ensemblr_core::layers::Provenance;
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_ui::chrome;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::{Chrome, TitleBar};
use gpui::{
    AnyView, App, AppContext as _, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div, px,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};
use serde_json::{Value, json};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::model::settings::Pane;
use crate::model::workspaces::testing::{project, project_id, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::state::repo_settings::{Fixture, Merge};
use crate::strings::settings::pane_name;
use crate::ui::settings::pane::{PaneContext, build};

/// The concierge Project of [`crowded`], and its first live Workspace.
const PROJECT: u128 = 2;
const WORKSPACE: u128 = 6;

/// The committed file the fixture reads: the concierge repository's own.
const COMMITTED: &str =
    include_str!("../../../../ensemblr-core/tests/fixtures/concierge.settings.toml");

/// The nav's width, which C's shell takes from the sidebar.
const NAV_WIDTH: f32 = 252.;

/// How wide a pane's column gets.
const COLUMN_WIDTH: f32 = 720.;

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
        scene("repo-scripts", scripts),
        scene("repo-settings-file", settings_file),
        scene("repo-actions", actions),
        scene("repo-security", security),
        scene("repo-scripts-no-workspace", scripts_no_workspace),
        scene("repo-settings-file-conflict", settings_file_conflict),
    ]
}

fn environment(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(
        Pane::RepoEnvironment,
        crowded(),
        checkout(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

fn git(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(
        Pane::RepoGit,
        crowded(),
        checkout(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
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

fn settings_file(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let merge = Merge::Previewed {
        workspace: workspace_id(WORKSPACE),
        preview: MergePreview::Clean {
            token: MergeToken("fixture".to_owned()),
            diff: diff(),
        },
    };
    framed(
        Pane::RepoSettingsFile,
        crowded(),
        checkout(),
        merge,
        chrome,
        window,
        cx,
    )
}

fn settings_file_conflict(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let merge = Merge::Previewed {
        workspace: workspace_id(WORKSPACE),
        preview: MergePreview::Conflicted { count: 2 },
    };
    framed(
        Pane::RepoSettingsFile,
        crowded(),
        checkout(),
        merge,
        chrome,
        window,
        cx,
    )
}

fn actions(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(
        Pane::RepoActions,
        crowded(),
        checkout(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

fn security(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(
        Pane::RepoSecurity,
        crowded(),
        checkout(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

fn scripts_no_workspace(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(PROJECT, "concierge")],
        workspaces: Vec::new(),
        sessions: Vec::new(),
        harnesses: Vec::new(),
    }));
    framed(
        Pane::RepoScripts,
        app,
        checkout(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// `pane` over `view`, in the stand-in frame.
fn framed(
    pane: Pane,
    app: AppState,
    view: RepoSettingsView,
    merge: Merge,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    cx.set_global(Fixture { view, merge });
    let context = PaneContext {
        app: cx.new(|_| app),
        layout: cx.new(|_| Layout::in_memory()),
        project: Some(project_id(PROJECT)),
    };
    let shown = build(pane, &context, window, cx);
    cx.new(|_| Frame {
        chrome,
        pane,
        shown,
    })
    .into()
}

/// The stand-in for C's shell.
struct Frame {
    chrome: Chrome,
    pane: Pane,
    shown: AnyView,
}

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let column = v_flex()
            .w_full()
            .max_w(px(COLUMN_WIDTH))
            .mx_auto()
            .gap_5()
            .px_6()
            .py_6()
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(pane_name(self.pane)),
            )
            .child(self.shown.clone());
        let body = div()
            .id("repo-pane")
            .size_full()
            .overflow_y_scrollbar()
            .child(column);
        v_flex()
            .size_full()
            .text_color(cx.theme().foreground)
            .child(TitleBar::new(self.chrome))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(div().w(px(NAV_WIDTH)).h_full().flex_none())
                    .child(chrome::panel(false, body.into_any_element(), cx)),
            )
    }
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
fn checkout() -> RepoSettingsView {
    use Provenance::{Committed, Personal, UserDefault};
    let parsed = ensemblr_core::settings::parse(COMMITTED);
    let committed_env = json!({ "RUST_LOG": "info" });
    let personal_env = json!({ "RUST_LOG": "debug", "CONCIERGE_MAC_HOST": "10.24.24.6" });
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
            vec![layer(Committed, json!("nix develop -c just setup"))],
            None,
        ),
        key(RepoKey::ArchiveScript, Vec::new(), None),
        key(RepoKey::RunMode, Vec::new(), Some(json!("concurrent"))),
        key(RepoKey::AutoRunAfterSetup, Vec::new(), Some(json!(false))),
        RepoKeyView {
            key: RepoKey::EnvironmentVariables,
            effective: Some(layer(
                Committed,
                json!({ "RUST_LOG": "info", "CONCIERGE_MAC_HOST": "10.24.24.6", "EDITOR": "hx" }),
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
        scripts: parsed.settings.scripts,
        infisical: parsed.settings.infisical,
        diagnostics: parsed.diagnostics,
        stranded: true,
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
fn on_workspace() -> RepoSettingsView {
    RepoSettingsView {
        workspace: Some(workspace_id(WORKSPACE)),
        path: PathBuf::from(
            "/home/you/Ensemblr-next/workspaces/concierge/status-marks/.ensemblr/settings.toml",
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
