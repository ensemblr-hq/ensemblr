//! Repository → Scripts' Issue pickup section and its dialogs (ADR 0275),
//! scrolled to the section.

pub(super) mod kaneo;

use std::path::PathBuf;

use ensemblr_client::settings::RepoSettingsView;
use ensemblr_client::{
    AutomationList, AutomationRunView, AutomationView, Failure, LeftOut, LeftOutReason, PickedUp,
    PickedUpState, PickupIssue, PickupLinks, PickupNotice, PickupReport, PickupRepository,
    RunOutcome, SessionState, SessionSummary, StartProblem, WorkspaceSummary, WorkspacesEvent,
};
use ensemblr_core::automation::declaration::{Action, Automation};
use ensemblr_core::automation::interval::Cause;
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope, PickupSettings};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_core::integrations::{IssueSource, LinkKind, LinkTracker};
use ensemblr_core::{
    AutomationRef, AutomationRunId, Diagnostic, DiagnosticCode, HarnessId, Lifecycle, SessionId,
    Severity, WorkspaceId,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::Chromes;
use super::chat::fixtures::NOW;
use super::repo_settings::{PROJECT, framed_with, on_workspace};
use super::surface::{Act, Surface};
use crate::model::automations::{LogState, OpenLog};
use crate::model::pickup::testing::{
    link, long_links, name, picked as picks, pickup, view as merged_view,
};
use crate::model::pickup_choices::testing::{container, read, table};
use crate::model::pickup_choices::{Labels, Sources};
use crate::model::settings::Pane;
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::pickup_choices::Fixture as Choices;
use crate::state::repo_settings::Merge;

/// The Workspace the settings are read from, which [`on_workspace`] names.
const WRITES: u128 = 6;

/// The other Workspace a run started.
const STARTED: u128 = 7;

/// A Workspace a run started that is archived since.
const ARCHIVED: u128 = 8;

const SECTION: &str = "pickup-section";

const PANE: &str = "settings-pane";

/// The prompt a short pickup says.
const PROMPT: &str = "/factory:maintain implement";

/// The scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    let scene = Surface::both;
    let scrolled: Option<Act> = Some(|d| d.scroll_to_top(SECTION, PANE));
    let to_links: Act = |d| {
        d.scroll_to_top(SECTION, PANE);
        d.click("pickup-links-linear");
    };
    let mut surfaces = vec![
        scene("pickup-empty", empty, scrolled),
        scene("pickup-loading", loading, scrolled),
        scene("pickup-list", list, scrolled),
        scene("pickup-picked", picked, scrolled),
        scene("pickup-picked-folded", picked_long, scrolled),
        scene("pickup-picked-long", picked_long, Some(to_links)),
        scene("pickup-not-merged", not_merged, scrolled),
        scene("pickup-edited", edited, scrolled),
        scene("pickup-removed", removed, scrolled),
        scene("pickup-changed", changed, scrolled),
        scene("pickup-failing", failing, scrolled),
        scene("pickup-no-workspace", no_workspace, scrolled),
        scene("pickup-no-scope", no_scope, scrolled),
        scene("pickup-ambiguous", ambiguous, scrolled),
        scene("pickup-missing-name", missing_name, scrolled),
        scene("pickup-repository-changed", repository_changed, scrolled),
        scene("pickup-broken-block", broken_block, scrolled),
        scene("pickup-run-record", run_record, Some(to_record)),
        scene("pickup-run-empty", run_empty, Some(to_run)),
        scene(
            "pickup-run-tracker-failed",
            run_tracker_failed,
            Some(to_run),
        ),
        scene("pickup-long", long, scrolled),
        scene(
            "pickup-add-long",
            long,
            Some(|d| {
                d.scroll_to_top(SECTION, PANE);
                d.scroll_into_view("pickup-edit-0", PANE);
                d.click("pickup-edit-0");
                d.expect_dialog();
            }),
        ),
        scene("pickup-run-long", run_long, Some(to_run)),
    ];
    surfaces.extend(dialogs());
    surfaces
}

/// The scenes of the Add, Edit and Remove dialogs.
fn dialogs() -> Vec<Surface> {
    let scene = |name, act: Act| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build: list,
        act: Some(act),
    };
    vec![
        scene("pickup-add", |d| {
            d.scroll_to_top(SECTION, PANE);
            d.click("pickup-add");
            d.expect_dialog();
        }),
        scene("pickup-add-problems", |d| {
            d.scroll_to_top(SECTION, PANE);
            d.click("pickup-add");
            d.expect_dialog();
            d.in_window("the window becoming active", |window, _| {
                window.activate_window();
            });
            d.click("pickup-field-Marker");
            d.click("pickup-field-Prompt");
            d.click("pickup-input-Every");
            d.keys("cmd-a 1 0 s");
            d.keys("tab 1 1");
            d.click("pickup-field-Name");
        }),
        scene("pickup-edit", |d| {
            d.scroll_to_top(SECTION, PANE);
            d.click("pickup-edit-0");
            d.expect_dialog();
        }),
        scene("pickup-edit-batch", |d| {
            d.scroll_to_top(SECTION, PANE);
            d.click("pickup-edit-0");
            d.expect_dialog();
            d.click("pickup-batch");
        }),
        scene("pickup-marker-menu", |d| {
            d.scroll_to_top(SECTION, PANE);
            d.click("pickup-edit-0");
            d.expect_dialog();
            d.click("pickup-marker-choose");
        }),
        scene("pickup-marker-missing", |d| {
            d.scroll_to_top(SECTION, PANE);
            d.click("pickup-edit-0");
            d.expect_dialog();
            d.focus_by_click("pickup-field-Marker");
            d.keys("cmd-a S h i p");
            d.click("pickup-input-Every");
        }),
        scene("pickup-remove", |d| {
            d.scroll_to_top(SECTION, PANE);
            d.scroll_to_top("pickup-more-0", PANE);
            d.click("pickup-more-0");
            d.click_below("pickup-more-0", 20.);
            d.expect_dialog();
        }),
    ]
}

/// Scrolls to the open run's panel.
fn to_run(d: &mut super::surface::Driver<'_>) {
    d.scroll_to_top(SECTION, PANE);
    d.scroll_into_view("pickup-run-close", PANE);
}

/// Scrolls the open run's panel to the top, so its lines show at every size.
fn to_record(d: &mut super::surface::Driver<'_>) {
    d.scroll_to_top(SECTION, PANE);
    d.scroll_to_top("pickup-run-close", PANE);
}

/// What one scene shows.
struct Shown {
    list: Option<AutomationList>,
    file: RepoSettingsView,
    sources: Sources,
    workspaces: bool,
    /// The pickup whose latest run is open.
    open: Option<&'static str>,
}

/// The Scripts page of the concierge Project showing `shown`.
fn scene(shown: Shown, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut info = project(PROJECT, "concierge");
    info.forge = Some(ensemblr_client::ForgeInfo {
        forge: Forge::Github,
        host: "github.com".to_owned(),
        path: "acme/website".to_owned(),
        web_url: "https://github.com/acme/website".to_owned(),
        capabilities: ForgeCapabilities::default(),
    });
    let workspaces = if shown.workspaces {
        vec![
            workspace(WRITES, PROJECT, "warm-otter"),
            workspace(STARTED, PROJECT, "calm-heron"),
            archived(),
        ]
    } else {
        Vec::new()
    };
    let sessions = workspaces.iter().take(1).map(|_| at_work()).collect();
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![info],
        workspaces,
        sessions,
        harnesses: Vec::new(),
    }));
    if let Some(list) = shown.list {
        app.fold(Feed::Event(WorkspacesEvent::AutomationsChanged(list)));
    }
    cx.set_global(Choices(shown.sources));
    let log = shown.open.map(|automation| OpenLog {
        automation: name(automation),
        state: LogState::Shown {
            text: String::new(),
            truncated: false,
        },
    });
    framed_with(
        log,
        Pane::RepoScripts,
        app,
        shown.file,
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// The [`ARCHIVED`] Workspace.
fn archived() -> WorkspaceSummary {
    let mut summary = workspace(ARCHIVED, PROJECT, "quiet-lynx");
    summary.lifecycle = Lifecycle::Archived;
    summary
}

/// The one pickup at work: a Session in warm-otter whose turn runs.
fn at_work() -> SessionSummary {
    let mut summary = SessionSummary::new(
        SessionId::from_uuid(uuid::Uuid::from_u128(1)),
        workspace_id(WRITES),
        HarnessId::ClaudeCode,
        None,
        SessionState::Running,
    );
    summary.started_by_automation = Some(AutomationRef {
        project: project_id(PROJECT),
        automation: name("implement"),
        run: AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
        pickup: true,
    });
    summary
}

/// The Linear teams, a Kaneo tracker nobody named and GitHub's labels. Each
/// team's `Done` is closed, so the menu leaves it out.
fn sources() -> Sources {
    let mut sources = Sources {
        linear: read(vec![table(
            "Acme",
            vec![
                container(
                    "team-web",
                    "WEB",
                    "Website",
                    &["Backlog", "Todo", "Ready for agent", "Done"],
                ),
                container("team-api", "API", "API Platform", &["Todo", "Done"]),
            ],
            &[("p1", "Website"), ("p2", "Mobile app")],
        )]),
        forge: Some((
            Forge::Github,
            Labels::Read {
                names: ["bug", "ready-for-agent", "needs-review"]
                    .map(str::to_owned)
                    .to_vec(),
                truncated: false,
            },
        )),
        ..Sources::default()
    };
    let tables = sources.linear.tables.iter_mut();
    let containers = tables.flat_map(|table| &mut table.metadata.containers);
    for state in containers.flat_map(|container| &mut container.states) {
        state.closed = state.name == "Done";
    }
    sources
}

/// The scope every scene starts from.
fn scope() -> PickupScope {
    PickupScope {
        linear_teams: vec!["WEB".to_owned(), "API".to_owned()],
        ..PickupScope::default()
    }
}

/// The two blocks of a usual repository.
fn blocks() -> Vec<(&'static str, Automation)> {
    vec![
        ("implement", pickup("Ready for agent", PROMPT, "15m")),
        ("triage", pickup("Todo", "/factory:maintain explore", "1h")),
    ]
}

/// The file holding `blocks` over `scope`.
fn file(blocks: &[(&str, Automation)], scope: PickupScope) -> RepoSettingsView {
    RepoSettingsView {
        pickup: PickupSettings {
            pickups: blocks
                .iter()
                .map(|(text, block)| (name(text), block.clone()))
                .collect(),
            scope,
        },
        ..on_workspace()
    }
}

/// The daemon's list of `views`, two picked-up Sessions at work.
fn listed(views: Vec<AutomationView>) -> AutomationList {
    AutomationList {
        project: project_id(PROJECT),
        automations: views,
        busy: false,
        fetch_error: None,
        active_pickups: 1,
        links: Vec::new(),
        links_shown: [0; 32],
        repository: Some(PickupRepository::Read {
            name: Some("github.com/acme/website".to_owned()),
        }),
    }
}

/// A pickup on, due in eleven minutes, whose latest run is `latest`.
fn on(
    text: &str,
    block: &Automation,
    scope: PickupScope,
    latest: AutomationRunView,
) -> AutomationView {
    AutomationView {
        enabled_at: Some(NOW - 86_400_000),
        last_fired_at: latest.ended_at,
        next_due_at: Some(NOW + 11 * 60_000),
        latest: Some(latest),
        ..merged_view(text, block, AutomationState::On, scope)
    }
}

/// A run of `text` that ended four minutes ago with `report`.
fn run(text: &str, outcome: RunOutcome, report: PickupReport) -> AutomationRunView {
    let ended = NOW - 4 * 60_000;
    AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
        automation: name(text),
        cause: Cause::Interval,
        outcome,
        queued_at: ended - 20_000,
        started_at: Some(ended - 19_000),
        ended_at: Some(ended),
        exit_code: None,
        reason: None,
        pickup: Some(report),
    }
}

/// The issue `WEB-<number>`.
fn issue(number: u32) -> PickupIssue {
    PickupIssue {
        source: IssueSource::Linear,
        identifier: format!("WEB-{number}"),
        url: format!("https://linear.app/acme/issue/WEB-{number}"),
    }
}

/// A started issue in the Workspace `workspace`.
fn started(number: u32, workspace: u128, state: PickedUpState) -> PickedUp {
    PickedUp {
        issue: issue(number),
        workspace: workspace_id(workspace),
        session: SessionId::from_uuid(uuid::Uuid::from_u128(u128::from(number))),
        state,
    }
}

/// An issue left out for `reason`.
fn left(number: u32, reason: LeftOutReason) -> LeftOut {
    LeftOut {
        issue: issue(number),
        reason,
    }
}

/// A report of nothing.
fn nothing() -> PickupReport {
    PickupReport {
        marker: "Ready for agent".to_owned(),
        started: Vec::new(),
        left_out: Vec::new(),
        more_left_out: 0,
        notices: Vec::new(),
    }
}

/// A report of two started and three left out.
fn full() -> PickupReport {
    let taken = |number: u32| {
        left(
            number,
            LeftOutReason::Taken {
                workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(STARTED)),
            },
        )
    };
    PickupReport {
        started: vec![
            started(142, WRITES, PickedUpState::Started),
            started(
                140,
                STARTED,
                PickedUpState::NotStarted {
                    why: StartProblem::Failed {
                        failure: Failure::HarnessUnavailable {
                            harness: HarnessId::ClaudeCode,
                        },
                    },
                },
            ),
        ],
        left_out: vec![
            taken(131),
            taken(133),
            left(151, LeftOutReason::OverLimit),
            left(152, LeftOutReason::OverLimit),
        ],
        more_left_out: 9,
        ..nothing()
    }
}

/// The usual list: implement on with its latest run, triage off.
fn usual_list() -> AutomationList {
    let blocks = blocks();
    listed(vec![
        on(
            blocks[0].0,
            &blocks[0].1,
            scope(),
            run("implement", RunOutcome::Succeeded, full()),
        ),
        merged_view(blocks[1].0, &blocks[1].1, AutomationState::Off, scope()),
    ])
}

/// The usual scene: what is merged is what the Workspace holds.
fn usual(list: Option<AutomationList>, file: RepoSettingsView) -> Shown {
    Shown {
        list,
        file,
        sources: sources(),
        workspaces: true,
        open: None,
    }
}

/// A Project that picks up nothing.
fn empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let shown = usual(Some(listed(Vec::new())), file(&[], PickupScope::default()));
    scene(shown, chrome, window, cx)
}

/// Before the daemon answered.
fn loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let shown = usual(None, file(&blocks(), scope()));
    scene(shown, chrome, window, cx)
}

/// Two pickups, one on.
fn list(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let shown = usual(Some(usual_list()), file(&blocks(), scope()));
    scene(shown, chrome, window, cx)
}

/// The links picked in the app: Linear's in place of the file's teams, and for
/// Kaneo none.
fn picked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let linear = vec![
        link(LinkKind::Container, "API Platform", &[]),
        link(LinkKind::Project, "Website relaunch", &["WEB", "API"]),
    ];
    let links = vec![
        picks(LinkTracker::Linear, linear),
        picks(LinkTracker::Kaneo, Vec::new()),
    ];
    let shown = usual(Some(going_by(links)), file(&blocks(), scope()));
    scene(shown, chrome, window, cx)
}

/// Eleven long links picked in the app.
fn picked_long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let list = going_by(vec![picks(LinkTracker::Linear, long_links())]);
    let shown = usual(Some(list), file(&blocks(), PickupScope::default()));
    scene(shown, chrome, window, cx)
}

/// The usual list, its pickups going by `links`.
fn going_by(links: Vec<PickupLinks>) -> AutomationList {
    AutomationList {
        links,
        ..usual_list()
    }
}

/// A block only the Workspace holds.
fn not_merged(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut held = blocks();
    let mut audit = pickup("Needs audit", "/security-audit", "24h");
    if let Action::Pickup { batch, .. } = &mut audit.action {
        *batch = true;
    }
    held.push(("audit", audit));
    let shown = usual(Some(usual_list()), file(&held, scope()));
    scene(shown, chrome, window, cx)
}

/// The Workspace changes a block and the scope.
fn edited(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut held = blocks();
    held[0].1 = pickup("Ready to build", "/factory:maintain explore", "30m");
    if let Action::Pickup { max_active, .. } = &mut held[0].1.action {
        *max_active = PickupLimit::new(3).unwrap_or(PickupLimit::DEFAULT);
    }
    let changed = PickupScope {
        linear_teams: vec!["WEB".to_owned()],
        linear_projects: vec!["Website".to_owned()],
        ..PickupScope::default()
    };
    let shown = usual(Some(usual_list()), file(&held, changed));
    scene(shown, chrome, window, cx)
}

/// The Workspace removes a block.
fn removed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let held = blocks().split_off(1);
    let shown = usual(Some(usual_list()), file(&held, scope()));
    scene(shown, chrome, window, cx)
}

/// A merged change turned one pickup off, and another pick of Issue links the
/// other.
fn changed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let held = blocks();
    let states = [AutomationState::Changed, AutomationState::LinksChanged];
    let views = held.iter().zip(states);
    let views = views.map(|((name, block), state)| merged_view(name, block, state, scope()));
    let shown = listed(views.collect());
    let shown = usual(Some(shown), file(&held, scope()));
    scene(shown, chrome, window, cx)
}

/// A pickup whose last run couldn't read Linear.
fn failing(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let held = blocks();
    let report = PickupReport {
        notices: vec![PickupNotice::Unread {
            tracker: IssueSource::Linear,
            problem: ensemblr_client::integrations::SourceProblem::GhFailed,
        }],
        ..nothing()
    };
    let failed = AutomationView {
        state: AutomationState::Failing,
        ..on(
            held[0].0,
            &held[0].1,
            scope(),
            run("implement", RunOutcome::Failed, report),
        )
    };
    let shown = usual(Some(listed(vec![failed])), file(&held[..1], scope()));
    scene(shown, chrome, window, cx)
}

/// No live Workspace: nothing to write to.
fn no_workspace(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let shown = Shown {
        workspaces: false,
        ..usual(
            Some(usual_list()),
            RepoSettingsView {
                workspace: None,
                path: PathBuf::from("/code/concierge/.ensemblr/settings.toml"),
                ..file(&blocks(), scope())
            },
        )
    };
    scene(shown, chrome, window, cx)
}

/// Neither tracker named, which the daemon says.
fn no_scope(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let held = blocks();
    let mut view = merged_view(
        held[0].0,
        &held[0].1,
        AutomationState::Off,
        PickupScope::default(),
    );
    if let Some(status) = &mut view.pickup {
        status.notices = vec![
            PickupNotice::NoScope {
                tracker: IssueSource::Linear,
            },
            PickupNotice::NoScope {
                tracker: IssueSource::Kaneo,
            },
        ];
    }
    let mut sources = sources();
    sources.kaneo = read(vec![table("Acme", vec![], &[])]);
    let shown = Shown {
        sources,
        ..usual(
            Some(listed(vec![view])),
            file(&held[..1], PickupScope::default()),
        )
    };
    scene(shown, chrome, window, cx)
}

/// A team key two organizations use.
fn ambiguous(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let held = blocks();
    let mut view = merged_view(held[0].0, &held[0].1, AutomationState::Off, scope());
    if let Some(status) = &mut view.pickup {
        status.notices = vec![PickupNotice::Ambiguous {
            tracker: IssueSource::Linear,
            key: "WEB".to_owned(),
        }];
    }
    let mut sources = sources();
    sources.linear.tables.push(table(
        "Globex",
        vec![container("team-globex", "WEB", "Web shop", &["Todo"])],
        &[],
    ));
    sources.linear.accounts = 2;
    let shown = Shown {
        sources,
        ..usual(Some(listed(vec![view])), file(&held[..1], scope()))
    };
    scene(shown, chrome, window, cx)
}

/// A marker no tracker has and a link no account knows, which the daemon
/// says.
fn missing_name(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let held = blocks();
    let mut view = merged_view(held[0].0, &held[0].1, AutomationState::Off, scope());
    if let Some(status) = &mut view.pickup {
        status.notices = vec![
            PickupNotice::UnknownLink {
                tracker: IssueSource::Linear,
                name: "Website relaunch".to_owned(),
            },
            PickupNotice::UnknownMarker {
                marker: "Ready for agnet".to_owned(),
                trackers: vec![IssueSource::Github, IssueSource::Linear],
            },
        ];
    }
    let shown = usual(Some(listed(vec![view])), file(&held[..1], scope()));
    scene(shown, chrome, window, cx)
}

/// A pickup off because its issues come from another repository by now.
fn repository_changed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let held = blocks();
    let now = "github.com/upstream-organization/website";
    let moved = AutomationState::RepositoryChanged;
    let mut view = merged_view(held[0].0, &held[0].1, moved, scope());
    if let Some(status) = &mut view.pickup {
        status.notices = vec![PickupNotice::RepositoryChanged {
            approved: Some("github.com/acme/website".to_owned()),
            now: Some(now.to_owned()),
        }];
    }
    let list = AutomationList {
        repository: Some(PickupRepository::Read {
            name: Some(now.to_owned()),
        }),
        ..listed(vec![view])
    };
    let shown = usual(Some(list), file(&held[..1], scope()));
    scene(shown, chrome, window, cx)
}

/// A block the parser skipped.
fn broken_block(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut file = file(&blocks(), scope());
    file.diagnostics = vec![Diagnostic {
        severity: Severity::Warning,
        path: "$.automations.nightly.every".to_owned(),
        code: DiagnosticCode::EmptyValue,
    }];
    let shown = usual(Some(usual_list()), file);
    scene(shown, chrome, window, cx)
}

/// The list whose implement row ran with `latest`.
fn ran(latest: AutomationRunView) -> Shown {
    let held = blocks();
    let list = listed(vec![on(held[0].0, &held[0].1, scope(), latest)]);
    Shown {
        open: Some("implement"),
        ..usual(Some(list), file(&held[..1], scope()))
    }
}

/// A run with every kind of line.
fn run_record(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut report = full();
    report
        .started
        .push(started(138, ARCHIVED, PickedUpState::Started));
    let latest = run("implement", RunOutcome::Succeeded, report);
    scene(ran(latest), chrome, window, cx)
}

/// A run that found nothing ready.
fn run_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let latest = run("implement", RunOutcome::Succeeded, nothing());
    scene(ran(latest), chrome, window, cx)
}

/// A run that couldn't read Linear and skipped Kaneo.
fn run_tracker_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let report = PickupReport {
        notices: vec![
            PickupNotice::Unread {
                tracker: IssueSource::Github,
                problem: ensemblr_client::integrations::SourceProblem::GhNotAuthenticated,
            },
            PickupNotice::NoScope {
                tracker: IssueSource::Kaneo,
            },
        ],
        ..nothing()
    };
    let latest = run("implement", RunOutcome::Failed, report);
    scene(ran(latest), chrome, window, cx)
}

/// Long names, many teams, a long prompt and marker.
fn long_shown(latest: Option<PickupReport>) -> Shown {
    let marker = "Ready for an agent to implement it without asking anyone first";
    let prompt: String = (1..=40)
        .map(|line| {
            format!("Step {line}: read the issue, plan the change, write its tests and open a pull request.")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let block = pickup(marker, &prompt, "6h");
    let teams: Vec<String> = (1..=11).map(|team| format!("T{team}")).collect();
    let long_scope = PickupScope {
        linear_teams: teams.clone(),
        linear_projects: vec!["A very long project name that wraps".to_owned()],
        ..PickupScope::default()
    };
    let containers = teams
        .iter()
        .map(|key| {
            container(
                key,
                key,
                "Platform and developer experience working group",
                &[marker],
            )
        })
        .collect();
    let report = latest.unwrap_or_else(full);
    let view = on(
        "implement-the-ready-issues-of-every-team-we-have",
        &block,
        long_scope.clone(),
        run(
            "implement-the-ready-issues-of-every-team-we-have",
            RunOutcome::Succeeded,
            report,
        ),
    );
    let mut sources = sources();
    sources.linear = read(vec![table("Acme", containers, &[])]);
    Shown {
        sources,
        ..usual(
            Some(listed(vec![view])),
            file(
                &[("implement-the-ready-issues-of-every-team-we-have", block)],
                long_scope,
            ),
        )
    }
}

/// The long names and texts.
fn long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(long_shown(None), chrome, window, cx)
}

/// A run that left out sixty issues.
fn run_long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let report = PickupReport {
        left_out: (1..=60)
            .map(|number| left(number, LeftOutReason::OverLimit))
            .collect(),
        more_left_out: 12,
        ..full()
    };
    let shown = Shown {
        open: Some("implement-the-ready-issues-of-every-team-we-have"),
        ..long_shown(Some(report))
    };
    scene(shown, chrome, window, cx)
}
