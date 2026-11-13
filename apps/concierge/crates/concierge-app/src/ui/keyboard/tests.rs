//! The keyboard reaches every control: Tab and Shift+Tab walk the Main
//! window, Settings and the Quick panel, a row the keyboard is on wears the
//! ring, and no control is smaller than the 28 px floor.

use std::path::Path;

use concierge_client::{TaskInfo, TaskListEvent, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use ensemblr_ui::parts::DENSE_CONTROL;
use gpui::{AppContext as _, Entity, FocusHandle, TestAppContext, VisualTestContext};
use tokio::runtime::Runtime;

use super::{RING, bind_keys};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::shortcuts;
use crate::ui::main_window::MainWindow;
use crate::ui::main_window::key_binding;
use crate::ui::quick_panel::QuickPanel;
use crate::ui::quick_panel::tests::chat;

/// More presses than any window here has stops: enough to come round again.
const PRESSES: usize = 120;

fn task_id() -> TaskId {
    "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap()
}

fn task() -> TaskInfo {
    TaskInfo {
        id: task_id(),
        title: Some("Plan the offsite".to_owned()),
        archived: false,
        pinned: None,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FolderAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// The Main window on a Task, with Settings open when `settings`.
fn main_window(settings: bool, cx: &mut TestAppContext) -> (&mut VisualTestContext, Runtime) {
    cx.update(gpui_component::init);
    cx.update(bind_keys);
    cx.update(|cx| shortcuts::start(None, key_binding, cx));
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.show_connected();
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![task()])),
            cx,
        );
        app.select(Some(task_id()), cx);
        if settings {
            app.open_settings(cx);
        }
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
        gpui::base::Root::new(view, window, cx)
    });
    draw(cx);
    (cx, runtime)
}

/// The Quick panel in a window of its own.
fn quick_panel(
    cx: &mut TestAppContext,
) -> (
    &mut VisualTestContext,
    Runtime,
    Entity<AppState>,
    Entity<QuickPanel>,
) {
    cx.update(gpui_component::init);
    cx.update(bind_keys);
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let mut panel = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| QuickPanel::new(app.clone(), window, cx));
        panel = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    draw(cx);
    (cx, runtime, app, panel.unwrap())
}

fn focused(cx: &mut VisualTestContext) -> Option<FocusHandle> {
    cx.update(|window, cx| window.focused(cx))
}

/// Presses `key` until focus comes back round, and returns each stop in
/// order. A control that steps through its own parts on Tab, as the
/// Question card does, keeps the keyboard for a few presses; the walk goes
/// on until the keyboard leaves it.
fn walk(key: &str, cx: &mut VisualTestContext) -> Vec<FocusHandle> {
    let mut stops: Vec<FocusHandle> = Vec::new();
    for _ in 0..PRESSES {
        cx.simulate_keystrokes(key);
        draw(cx);
        let now = focused(cx).expect("a press of Tab leaves the keyboard on a control");
        if stops.last() == Some(&now) {
            continue;
        }
        // Where the keyboard started needn't be a stop: the cycle is what
        // Tab comes back round to.
        if let Some(start) = stops.iter().position(|stop| stop == &now) {
            return stops.split_off(start);
        }
        stops.push(now);
    }
    stops
}

/// Tab and Shift+Tab visit the same stops, in opposite orders, and each
/// press moves the keyboard on.
fn walks_both_ways(cx: &mut VisualTestContext, least: usize) {
    let forward = walk("tab", cx);
    assert!(
        forward.len() >= least,
        "Tab reached {} controls, expected at least {least}",
        forward.len()
    );
    let order: Vec<usize> = forward
        .iter()
        .map(|stop| forward.iter().position(|other| other == stop).unwrap())
        .collect();
    for (at, stop) in forward.iter().enumerate() {
        assert!(
            !forward[at + 1..].contains(stop),
            "Tab visited a control twice: {order:?}"
        );
    }
    let backward = walk("shift-tab", cx);
    assert_eq!(
        forward.len(),
        backward.len(),
        "Shift+Tab visits another number of controls"
    );
    assert!(
        forward.iter().all(|stop| backward.contains(stop)),
        "Shift+Tab visits other controls"
    );
}

#[gpui::test]
fn tab_and_shift_tab_reach_every_control_in_the_main_window(cx: &mut TestAppContext) {
    let (cx, _runtime) = main_window(false, cx);
    walks_both_ways(cx, 8);
}

#[gpui::test]
fn tab_and_shift_tab_reach_every_control_in_settings(cx: &mut TestAppContext) {
    let (cx, _runtime) = main_window(true, cx);
    walks_both_ways(cx, 8);
}

#[gpui::test]
fn tab_stays_on_the_empty_quick_panels_box(cx: &mut TestAppContext) {
    let (cx, _runtime, _, _) = quick_panel(cx);
    walks_both_ways(cx, 1);
}

#[gpui::test]
fn tab_and_shift_tab_reach_every_control_in_the_quick_panel(cx: &mut TestAppContext) {
    let (cx, _runtime, app, panel) = quick_panel(cx);
    let chat = chat(&app, false, cx);
    panel.update(cx, |panel, cx| {
        let state = panel.state().clone();
        state.update(cx, |state, cx| {
            state.show("Make me a report", chat.clone(), cx);
        });
    });
    draw(cx);
    walks_both_ways(cx, 2);
}

#[gpui::test]
fn a_row_the_keyboard_is_on_wears_the_ring(cx: &mut TestAppContext) {
    let (cx, _runtime) = main_window(false, cx);
    let mut ringed = 0;
    for _ in 0..PRESSES {
        cx.simulate_keystrokes("tab");
        draw(cx);
        if let Some(ring) = cx.debug_bounds(RING) {
            ringed += 1;
            assert!(
                ring.size.height >= gpui::px(DENSE_CONTROL),
                "a ringed row is {} tall, under the 28 px floor",
                ring.size.height
            );
        }
    }
    assert!(ringed > 0, "no row the keyboard reached wore the ring");
}

/// The dense size is the hit target floor.
const _: () = assert!(DENSE_CONTROL >= 28.);

/// The controls that take a size, and the sizes under the 28 px floor.
const CONTROLS: [&str; 9] = [
    "Button::new",
    "Input::new",
    "Switch::new",
    "Checkbox::new",
    "Select::new",
    "ButtonGroup",
    "Clipboard",
    "DropdownButton",
    "Toggle",
];
const UNDER_THE_FLOOR: [&str; 4] = [".xsmall()", ".small()", "Size::XSmall", "Size::Small"];
/// What else takes those sizes: the nearest of these before a size means
/// the size is the icon's, the tag's or the spinner's, not a control's.
const NOT_CONTROLS: [&str; 6] = [
    "Icon::new",
    "Tag::",
    "Spinner",
    "harness_mark",
    ".icon(",
    "Kbd",
];

/// Every place in `source` where a control is set under the floor.
fn small_controls(source: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for size in UNDER_THE_FLOOR {
        for (at, _) in source.match_indices(size) {
            let before = &source[at.saturating_sub(600)..at];
            let nearest = |names: &[&str]| names.iter().filter_map(|name| before.rfind(name)).max();
            let control = nearest(&CONTROLS);
            let other = nearest(&NOT_CONTROLS);
            if control.is_some() && control > other {
                found.push(source[..at].lines().count());
            }
        }
    }
    found
}

fn sources(dir: &Path, into: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if !path.ends_with("snapshots") && !path.ends_with("tests") {
                sources(&path, into);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") && !path.ends_with("tests.rs") {
            into.push(path);
        }
    }
}

#[test]
fn no_control_is_set_under_the_28_px_floor() {
    // Concierge's views, and the shared parts it draws through.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&manifest.join("src/ui"), &mut files);
    sources(
        &manifest.join("../../../../crates/ensemblr-ui/src"),
        &mut files,
    );
    let mut misses = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        for line in small_controls(&source) {
            misses.push(format!("{}:{line}", file.display()));
        }
    }
    assert!(
        misses.is_empty(),
        "controls under 28 px:\n{}",
        misses.join("\n")
    );
}
