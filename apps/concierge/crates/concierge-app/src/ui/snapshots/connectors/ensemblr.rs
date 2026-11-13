//! The Ensemblr Connector (ADR 0124) at the five sizes, light and dark,
//! with Linux and Mac chrome:
//! Settings' row while Ensemblr isn't running, running with the Connector
//! Off, Allowed with a Bridge Task and its tools showing, Ask first when
//! Ensemblr didn't answer, with a control file that isn't private, and
//! with another version of Ensemblr; Settings on a computer that never ran
//! Ensemblr, with no Ensemblr row; the Bridge Task picker's menu; a Task header's Connectors with Ensemblr
//! down; and the Bridge Task working, with an agent's message waiting.
//! Each goes through `ensemblr_ui::snapshots::shoot`: a frozen clock, the
//! simulated executor, reduced motion, and two fresh renders whose PNG
//! bytes must be the same.

use std::path::PathBuf;

use concierge_client::{
    Author, ConnectorInfo, ConnectorStatus, ConnectorTool, ConnectorsReport, EnsemblrBridge,
    EnsemblrState, Entry, EntryKind, HeldMessage, NamedConnectorSetting, PermissionPrompt,
    TaskInfo, TaskListEvent, TaskState, TaskStatus,
};
use concierge_core::{AskReason, ConnectorKind, ConnectorSetting, ENSEMBLR_CONNECTOR, TaskId};
use ensemblr_ui::snapshots::{SIZES, Shot, shoot_with};
use ensemblr_ui::theme::Look;
use ensemblr_ui::title_bar::Chrome;
use gpui::{
    AnyView, AnyWindowHandle, App, AppContext as _, Context, Entity, HeadlessAppContext,
    InputEvent as _, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, Render, Window, WindowControls, px, size,
};
use gpui_component::ThemeMode;
use tokio::runtime::{Builder, Handle};

use super::super::{entry, projects, task, task_id, tasks};
use super::{report, scoped};
use crate::model::connectors::ensemblr::BRIDGE_PICKER_PROBE;
use crate::model::selection::SettingsSection;
use crate::model::status::Tray;
use crate::runtime::Io;
use crate::state::app::{AppState, ListFeed};
use crate::state::motion;
use crate::state::shortcuts;
use crate::state::task::TaskFeed;
use crate::ui::main_window::{MainWindow, key_binding};

const MINUTE: u64 = 60 * 1000;

/// The Bridge Task, which supervises Ensemblr's agents.
const SUPERVISOR: u8 = 7;

/// What a scene shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    /// Settings: Ensemblr isn't running, the Connector Off.
    NotRunning,
    /// Settings: Ensemblr is running, the Connector still Off.
    RunningOff,
    /// Settings: Allowed, with a Bridge Task and the tools showing.
    Allowed,
    /// Settings: Ask first, and Ensemblr didn't answer.
    AskFirstError,
    /// Settings: Ensemblr's control file isn't private.
    Untrusted,
    /// The Task header's Connectors, the Task allowing Ensemblr while it
    /// isn't running.
    TaskPopover,
    /// The Bridge Task asking before it changes Ensemblr's settings, an
    /// agent's message waiting for it to be free.
    Held,
    /// Settings with the Bridge Task picker's menu open.
    Picker,
    /// Settings: Ensemblr's control file names another version.
    VersionMismatch,
    /// Settings on a computer that never ran Ensemblr: no Ensemblr row.
    NotInstalled,
}

impl Scene {
    const ALL: [Self; 10] = [
        Self::NotRunning,
        Self::RunningOff,
        Self::Allowed,
        Self::AskFirstError,
        Self::Untrusted,
        Self::TaskPopover,
        Self::Held,
        Self::Picker,
        Self::VersionMismatch,
        Self::NotInstalled,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::NotRunning => "connectors-ensemblr-not-running",
            Self::RunningOff => "connectors-ensemblr-off",
            Self::Allowed => "connectors-ensemblr-allowed",
            Self::AskFirstError => "connectors-ensemblr-ask-first-error",
            Self::Untrusted => "connectors-ensemblr-untrusted",
            Self::TaskPopover => "connectors-ensemblr-task-popover",
            Self::Held => "connectors-ensemblr-held",
            Self::Picker => "connectors-ensemblr-picker",
            Self::VersionMismatch => "connectors-ensemblr-version-mismatch",
            Self::NotInstalled => "connectors-ensemblr-not-installed",
        }
    }

    /// Ensemblr's state, the defaults' setting and the Bridge Task.
    fn settings(self) -> (EnsemblrState, ConnectorSetting, Option<TaskId>) {
        let bridge = Some(task_id(SUPERVISOR));
        match self {
            Self::NotRunning | Self::TaskPopover | Self::Held => {
                (EnsemblrState::NotRunning, ConnectorSetting::Off, None)
            }
            Self::RunningOff => (EnsemblrState::Running, ConnectorSetting::Off, None),
            Self::Allowed | Self::Picker => {
                (EnsemblrState::Running, ConnectorSetting::Allowed, bridge)
            }
            Self::AskFirstError => (
                EnsemblrState::NotAnswering {
                    reason: "Ensemblr's control server didn't answer within 2 seconds".to_owned(),
                },
                ConnectorSetting::AskFirst,
                bridge,
            ),
            Self::Untrusted => (
                EnsemblrState::Untrusted {
                    reason: "Its control file can be read by other users on this computer"
                        .to_owned(),
                },
                ConnectorSetting::Off,
                None,
            ),
            Self::VersionMismatch => (
                EnsemblrState::VersionMismatch {
                    ensemblr: "0.3.1".to_owned(),
                    concierge: "0.3.0".to_owned(),
                },
                ConnectorSetting::Allowed,
                bridge,
            ),
            Self::NotInstalled => (EnsemblrState::NotInstalled, ConnectorSetting::Off, None),
        }
    }
}

/// Some of the tools Ensemblr offers a Concierge Task.
fn ensemblr_tools() -> Vec<ConnectorTool> {
    [
        (
            "ensemblr_list_projects",
            "List the Projects Ensemblr knows.",
            true,
        ),
        (
            "ensemblr_list_workspaces",
            "List a Project's Workspaces and what each is doing.",
            true,
        ),
        (
            "ensemblr_create_workspace",
            "Create a Workspace under a real name and focus it.",
            false,
        ),
        (
            "ensemblr_start_conversation",
            "Start an agent in a workspace with a prompt.",
            false,
        ),
        (
            "ensemblr_send_follow_up",
            "Send a running agent another message.",
            false,
        ),
        (
            "ensemblr_wait_for_agents",
            "Wait until the named agents finish or ask.",
            true,
        ),
        (
            "ensemblr_get_last_message",
            "Read an agent's last message.",
            true,
        ),
        (
            "ensemblr_update_app_settings",
            "Change Ensemblr's settings. Concierge asks first.",
            false,
        ),
    ]
    .into_iter()
    .map(|(name, description, read_only)| ConnectorTool {
        name: name.to_owned(),
        description: Some(description.to_owned()),
        read_only,
        destructive: false,
    })
    .collect()
}

/// The Ensemblr Connector as the daemon lists it in every scope.
fn ensemblr_info(state: &EnsemblrState, default: ConnectorSetting) -> ConnectorInfo {
    let running = *state == EnsemblrState::Running;
    ConnectorInfo {
        name: ENSEMBLR_CONNECTOR.to_owned(),
        kind: ConnectorKind::AppOnThisComputer,
        status: if running {
            ConnectorStatus::Connected
        } else {
            ConnectorStatus::Failed
        },
        error: (!running).then(|| "Ensemblr isn't running".to_owned()),
        location: running.then(|| "http://127.0.0.1:47213/mcp".to_owned()),
        tools: ensemblr_tools(),
        default,
        inherited: default,
        effective: default,
        seen: 1,
    }
}

/// The defaults' report with the Ensemblr Connector first, as its title
/// sorts.
fn settings_report(scene: Scene) -> ConnectorsReport {
    let (state, default, task) = scene.settings();
    let mut report = report();
    report.connectors.insert(0, ensemblr_info(&state, default));
    report.named.push(NamedConnectorSetting {
        name: ENSEMBLR_CONNECTOR.to_owned(),
        setting: default,
    });
    report.ensemblr = Some(EnsemblrBridge { state, task });
    report
}

/// A Task's report: it allows Ensemblr itself, and Ensemblr isn't running.
fn task_report() -> ConnectorsReport {
    let mut report = scoped(&[("plugin:hm:mailspring", ConnectorSetting::Off)], None);
    let info = ConnectorInfo {
        effective: ConnectorSetting::Allowed,
        ..ensemblr_info(&EnsemblrState::NotRunning, ConnectorSetting::Off)
    };
    report.connectors.insert(0, info);
    report.named.insert(
        0,
        NamedConnectorSetting {
            name: ENSEMBLR_CONNECTOR.to_owned(),
            setting: ConnectorSetting::Allowed,
        },
    );
    report
}

/// The sample Tasks, active a few minutes apart so the picker's times read
/// as a day's, none of them working, and the Task that supervises
/// Ensemblr's agents.
fn recent_tasks(now: u64) -> Vec<TaskInfo> {
    let supervisor = TaskInfo {
        project: Some(super::super::project_id(1)),
        ..task(SUPERVISOR, "Watch over the api agents", TaskStatus::Idle, 0)
    };
    std::iter::once(supervisor)
        .chain(tasks())
        .enumerate()
        .map(|(order, info)| {
            let ago = (u64::try_from(order).unwrap_or(0) + 1) * 7 * MINUTE;
            // A working Task's spinner would move between two renders.
            let status = match info.status {
                TaskStatus::Working => TaskStatus::Idle,
                status => status,
            };
            TaskInfo {
                last_activity: now - ago,
                place: i64::try_from(now - ago).unwrap_or(i64::MAX),
                status,
                ..info
            }
        })
        .collect()
}

/// The Bridge Task's history: what the user asked, and Claude looking.
fn supervisor_history(now: u64) -> Vec<Entry> {
    let says = |sequence, author, text: &str| {
        fixed_entry(
            now,
            entry(
                sequence,
                EntryKind::Message {
                    author,
                    text: text.to_owned(),
                    attachments: Vec::new(),
                    mentions: Vec::new(),
                    sender: None,
                },
            ),
        )
    };
    vec![
        says(
            1,
            Author::User,
            "Start an agent on the rate limit headers in api, and tell me when it's blocked. \
             And have Ensemblr delete a Workspace's branch when it's archived.",
        ),
        fixed_entry(
            now,
            entry(
                2,
                EntryKind::ToolCall {
                    call: "e1".to_owned(),
                    tool: "mcp__ensemblr__ensemblr_create_workspace".to_owned(),
                    input: r#"{"projectId": "api", "name": "Rate limit headers"}"#.to_owned(),
                },
            ),
        ),
        fixed_entry(
            now,
            entry(
                3,
                EntryKind::ToolResult {
                    call: "e1".to_owned(),
                    output: r#"{"workspaceId": "ws-41", "branch": "rate-limit-headers"}"#
                        .to_owned(),
                    failed: false,
                    refused: false,
                },
            ),
        ),
        says(
            4,
            Author::Claude,
            "The agent is working in **Rate limit headers**. Next, Ensemblr's setting for \
             archived Workspaces.",
        ),
    ]
}

/// `entry` at the shared snapshot clock, not the wall clock it uses for
/// Concierge's older scenes.
fn fixed_entry(now: u64, entry: Entry) -> Entry {
    Entry {
        at: now.saturating_sub(60_000) + entry.id.sequence * 1_000,
        ..entry
    }
}

/// Claude asking to change Ensemblr's settings, which always asks
/// (ADR 0124).
fn settings_prompt() -> PermissionPrompt {
    PermissionPrompt {
        request: "perm-ensemblr".to_owned(),
        tool: "mcp__ensemblr__ensemblr_update_app_settings".to_owned(),
        display_name: Some("ensemblr_update_app_settings".to_owned()),
        description: Some("Change Ensemblr's settings".to_owned()),
        input: "{\n  \"patch\": {\"git\": {\"deleteBranchOnArchive\": true}}\n}".to_owned(),
        reason: None,
        blocked_path: None,
        why: AskReason::ConnectorAsksFirst,
        trigger: None,
        allow_for_task: None,
    }
}

/// The message an Ensemblr agent sent, headed as the daemon heads it.
const AGENT_MESSAGE: &str = "Message from an Ensemblr agent (reason: blocked)\n\
     Workspace \"Rate limit headers\" in Project \"api\" · Session \"Retry budget\" (3f2c…)\n\
     ---\n\
     The integration tests need Redis on port 6380. May I start one in Docker?";

/// Builds the Main window for `scene` from frozen fixtures. `runtime` is a
/// current-thread Tokio handle kept only because `AppState` requires an
/// `Io`; no snapshot starts a client or drives that runtime.
fn main_window(
    scene: Scene,
    chrome: Chrome,
    runtime: &Handle,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<MainWindow>, Entity<AppState>) {
    shortcuts::start(None, key_binding, cx);
    motion::set_for_test(true, cx);
    let now = ensemblr_ui::clock::now_ms(cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(recent_tasks(now))),
            cx,
        );
        app.projects_loaded(projects(), cx);
        app.set_tray(Tray::Shown, cx);
        match scene {
            Scene::TaskPopover | Scene::Held => app.select(Some(task_id(SUPERVISOR)), cx),
            _ => {
                app.select(Some(task_id(1)), cx);
                app.show_settings_section(SettingsSection::Connectors, cx);
            }
        }
    });
    let main = cx.new(|cx| MainWindow::new_for_snapshot(app.clone(), chrome, window, cx));
    let scene_main = main.clone();
    cx.defer(move |cx| fill(scene, &scene_main, now, cx));
    (main, app)
}

/// Gives `scene`'s view what the daemon would have said.
fn fill(scene: Scene, main: &Entity<MainWindow>, now: u64, cx: &mut App) {
    match scene {
        Scene::TaskPopover => {
            attach(main, TaskStatus::Idle, now, cx);
            let view = main.read(cx).task_view().cloned().unwrap();
            let model = view.read(cx).connectors().clone();
            model.update(cx, |model, cx| model.loaded_report(task_report(), cx));
            view.update(cx, |view, cx| view.set_connectors_open(true, cx));
        }
        Scene::Held => attach(main, TaskStatus::AwaitingApproval, now, cx),
        _ => {
            let settings = main.read(cx).settings_view().cloned().unwrap();
            let model = settings.read(cx).connectors_model().cloned().unwrap();
            model.update(cx, |model, cx| {
                model.loaded_report(settings_report(scene), cx);
                if scene == Scene::Picker {
                    model.toggle(ENSEMBLR_CONNECTOR, cx);
                }
            });
        }
    }
}

/// Fills the open Bridge Task's view with its history in `status`: asking
/// before it changes Ensemblr's settings, an agent's message waiting, while
/// it awaits the user.
fn attach(main: &Entity<MainWindow>, status: TaskStatus, now: u64, cx: &mut App) {
    let model = main
        .read(cx)
        .task_view()
        .map(|view| view.read(cx).model().clone())
        .unwrap();
    let asking = status == TaskStatus::AwaitingApproval;
    let task = TaskInfo {
        status,
        ..recent_tasks(now).into_iter().next().unwrap()
    };
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history: supervisor_history(now),
                state: Box::new(TaskState {
                    task,
                    last_entry: None,
                    partial: None,
                    prompts: if asking {
                        vec![settings_prompt()]
                    } else {
                        Vec::new()
                    },
                    questions: Vec::new(),
                    options: concierge_client::ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: if asking {
                        vec![HeldMessage {
                            text: AGENT_MESSAGE.to_owned(),
                            attachments: Vec::new(),
                        }]
                    } else {
                        Vec::new()
                    },
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });
}

/// The snapshots' directory.
fn directory() -> PathBuf {
    super::super::directory()
}

/// A view of either kind, so all eight scenes go through one runner.
struct Shown(AnyView);

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.0.clone()
    }
}

/// Builds one scene after `shoot` has frozen the clock and chosen its
/// theme. Each is a Main window directly; the picker's menu is opened by
/// [`open_picker`], so it hangs from its trigger as the app anchors it.
fn build(
    scene: Scene,
    chrome: Chrome,
    runtime: &Handle,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    main_window(scene, chrome, runtime, window, cx).0.into()
}

/// Clicks the middle of the Bridge Task picker's trigger, found by its
/// probe, as a person opens it; panics when the trigger isn't drawn or the
/// click opens nothing.
fn open_picker(cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    let Some(trigger) = ensemblr_ui::probe::bounds(BRIDGE_PICKER_PROBE) else {
        panic!(
            "connectors-ensemblr-picker: no Bridge Task picker drawn; probed: {:?}",
            ensemblr_ui::probe::names()
        );
    };
    let position = trigger.center();
    let (x, y) = (f32::from(position.x), f32::from(position.y));
    let dispatch = |cx: &mut HeadlessAppContext, event: PlatformInput| {
        cx.update_window(window, |_, window, cx| {
            window.dispatch_event(event, cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    dispatch(
        cx,
        MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Modifiers::default(),
        }
        .to_platform_input(),
    );
    let before = cx.capture_screenshot(window).unwrap();
    dispatch(
        cx,
        MouseDownEvent {
            position,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        }
        .to_platform_input(),
    );
    dispatch(
        cx,
        MouseUpEvent {
            position,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
        }
        .to_platform_input(),
    );
    cx.update(App::refresh_windows);
    cx.run_until_parked();
    let after = cx.capture_screenshot(window).unwrap();
    assert!(
        after != before,
        "connectors-ensemblr-picker: the click at ({x}, {y}) opened nothing; \
         has the Bridge Task picker moved?"
    );
}

/// All eight scenes at five sizes, in two themes and both chromes: 160
/// PNGs, each rendered twice from a fresh deterministic GPUI app.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(in crate::ui::snapshots) fn render_the_ensemblr_connector_scenes() {
    let dir = directory();
    // `CONCIERGE_SIZES=1440x900` and `CONCIERGE_CHROMES=mac` narrow the run,
    // as a climb round's core pack needs.
    let pick = |var: &str, name: &str| {
        std::env::var(var)
            .ok()
            .filter(|only| !only.is_empty())
            .is_none_or(|only| only.split(',').any(|pick| pick == name))
    };
    for scene in Scene::ALL {
        for (size_name, width, height) in SIZES
            .into_iter()
            .filter(|(name, ..)| pick("CONCIERGE_SIZES", name))
        {
            for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
                for (chrome_name, chrome) in chromes()
                    .into_iter()
                    .filter(|(name, _)| pick("CONCIERGE_CHROMES", name))
                {
                    let name = format!("{}-{size_name}-{mode_name}-{chrome_name}", scene.name());
                    let shot = Shot {
                        name: &name,
                        size: size(px(width), px(height)),
                        mode,
                        chrome,
                    };
                    // AppState still owns an Io handle, but these snapshots
                    // have no client. A current-thread runtime starts no
                    // worker and is never driven; GPUI's simulated executor
                    // remains the only executor doing work.
                    let runtime = Builder::new_current_thread().build().unwrap();
                    shoot_with(
                        &dir,
                        &shot,
                        Look::Concierge,
                        |window, cx| {
                            let view = build(scene, chrome, runtime.handle(), window, cx);
                            cx.new(|_| Shown(view))
                        },
                        |cx, window| {
                            if scene == Scene::Picker {
                                open_picker(cx, window);
                            }
                        },
                    );
                }
            }
        }
    }
}

/// Linux with every control offered, and the Mac with visible placeholders
/// where AppKit draws its traffic lights.
fn chromes() -> [(&'static str, Chrome); 2] {
    [
        (
            "linux",
            Chrome::Linux {
                controls: WindowControls {
                    fullscreen: true,
                    maximize: true,
                    minimize: true,
                    window_menu: true,
                },
                decorated: true,
            },
        ),
        (
            "mac",
            Chrome::Mac {
                full_screen: false,
                placeholders: true,
            },
        ),
    ]
}

#[test]
fn the_snapshot_matrix_has_all_200_bridge_images() {
    assert_eq!(Scene::ALL.len() * SIZES.len() * 2 * chromes().len(), 200);
}
