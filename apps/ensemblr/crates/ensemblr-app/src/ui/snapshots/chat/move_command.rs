//! A running command's Move to background (ADR 0329): the button at rest,
//! hovered, ringed, waiting for its answer and refused, on each of two
//! commands at once, and the turn that goes on after a move. The working row
//! under it shows the command's own time.

use ensemblr_client::{
    BackgroundKind, BackgroundStatus, BackgroundTask, BackgroundTaskView, ClientError, Failure,
    SessionActivity, SessionDetail,
};
use ensemblr_core::timeline::EntryKind;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use serde_json::json;

use super::super::surface::Surface;
use super::super::surfaces::surface;
use super::activity_strip::CLAUDE;
use super::fixtures::{NOW, alone, entry, entry_at, idle_detail, prompt, text, tool_call};
use super::timeline::running_with;
use crate::model::chat::timeline::Row;
use crate::state::toast;

/// The button of the command that holds the turn.
const BUTTON: &str = "to-background-4";

/// The command that waits for the render.
const WAIT: &str = "for i in $(seq 1 54); do grep -q finished out/render.log && break; \
                    sleep 10; done; tail -n 3 out/render.log";

/// The call of [`WAIT`].
const WAIT_CALL: &str = "call-4";

/// How long the pointer rests before its tooltip shows, in milliseconds.
const REST: u64 = 600;

/// Each scene and what it does before its picture.
pub(in crate::ui::snapshots) fn surfaces() -> Vec<Surface> {
    vec![
        Surface::both("background-move", offered, None),
        Surface::both("background-move-two", two, None),
        Surface::both("background-move-asked", asked, None),
        Surface::both("background-move-moved", moved, None),
        surface("background-move-hover", offered, |d| {
            d.hover(BUTTON);
            d.wait(REST);
        }),
        surface("background-move-focus", offered, |d| {
            d.tab_to("tool-4");
            d.keys("tab");
        }),
        surface("background-move-refused", offered, |d| {
            d.in_window("the refusal", |window, cx| {
                let refused = ClientError::Daemon(Failure::Refused);
                toast::push(window.window_handle(), toast::refusal(&refused), cx);
            });
        }),
    ]
}

/// The shell call at `seq` that has run `command` for `seconds`.
fn running(seq: u64, command: &str, seconds: i64) -> Row {
    alone(entry_at(
        seq,
        1,
        NOW - seconds * 1_000,
        EntryKind::ToolCall {
            call: format!("call-{seq}"),
            tool: "Bash".to_owned(),
            input: json!({ "command": command }),
        },
    ))
}

/// The shell call at `seq` that ran `command` and returned `output`.
fn returned(seq: u64, command: &str, output: &str) -> Row {
    let result = entry(
        seq,
        1,
        EntryKind::ToolResult {
            call: String::new(),
            output: output.to_owned(),
            is_error: false,
            truncated: false,
        },
    );
    tool_call(seq, 1, "Bash", json!({ "command": command }), &[result])
}

/// The turn up to the command that holds it, then `rows` and what runs.
fn turn(rows: Vec<Row>) -> Vec<Row> {
    let before = vec![
        prompt(1, 1, "Render the launch video and tell me how long it is."),
        text(
            2,
            1,
            "The render runs in the background. I'll wait for it to finish.",
        ),
        returned(
            3,
            "npm run render -- --scale 1 > out/render.log",
            "Command running in background with ID: render",
        ),
    ];
    [before, rows, vec![Row::Live]].concat()
}

/// The background shell `id`, which runs `command`, doing `description`.
fn task(id: &str, description: &str, command: &str) -> BackgroundTaskView {
    BackgroundTaskView {
        run: format!("run-{id}"),
        task: BackgroundTask {
            id: id.to_owned(),
            run_id: None,
            call: None,
            kind: BackgroundKind::Shell,
            description: description.to_owned(),
            command: Some(command.to_owned()),
            started_at: Some(NOW - 410_000),
            status: BackgroundStatus::Running,
            usage: None,
            last_tool: None,
            summary: None,
            can_stop: true,
            has_output: true,
        },
        stop_problem: None,
    }
}

/// The Session's detail with the render in the background and `calls` holding
/// the turn.
fn detail(calls: &[&str]) -> SessionDetail {
    SessionDetail {
        activity: SessionActivity {
            background: vec![task("render", "Render the launch video", "npm run render")],
            foreground_calls: calls.iter().map(|call| (*call).to_owned()).collect(),
            capabilities: CLAUDE,
            ..SessionActivity::default()
        },
        ..idle_detail()
    }
}

/// One command holds the turn and offers to move.
fn offered(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = turn(vec![running(4, WAIT, 410)]);
    running_with(rows, detail(&[WAIT_CALL]), &[], (chrome, window, cx))
}

/// Two commands run at once, each with its own button.
fn two(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let tests = running(5, "cargo nextest run -p parser", 95);
    let rows = turn(vec![running(4, WAIT, 410), tests]);
    let detail = detail(&[WAIT_CALL, "call-5"]);
    running_with(rows, detail, &[], (chrome, window, cx))
}

/// The button was pressed and the daemon hasn't answered.
fn asked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = turn(vec![running(4, WAIT, 410)]);
    running_with(
        rows,
        detail(&[WAIT_CALL]),
        &[WAIT_CALL],
        (chrome, window, cx),
    )
}

/// The command moved: its call returned, the strip counts it, and the turn
/// goes on.
fn moved(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut detail = detail(&[]);
    detail
        .activity
        .background
        .push(task("wait", "Wait for the render", WAIT));
    let rows = turn(vec![
        returned(
            4,
            WAIT,
            "Command was manually backgrounded by user with ID: wait",
        ),
        text(5, 1, "The render is still going. I'll report when it ends."),
    ]);
    running_with(rows, detail, &[], (chrome, window, cx))
}
