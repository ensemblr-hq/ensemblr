//! The Main window once the Machine has two Accounts (ADR 0097): the
//! sidebar grouped by Account under the pinned Tasks, each pinned one with
//! its Account's mark, at full width, at 1440 wide, at the Main window's
//! least width, and at its least size, 760 by 520, where the sidebar
//! scrolls;
//! the box a new Project is named in, with the Account it goes in under it;
//! and the dialog that moves a Task, showing the daemon's refusal.

use std::fs;
use std::path::Path;

use concierge_client::{AccountEntry, AccountThing, TaskInfo, TaskListEvent};
use concierge_core::{AccountChoice, AccountId};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{HEIGHT, automations, headless_app, project_id, projects, task_id, tasks};
use crate::model::placement::MovedKind;
use crate::state::app::{AppState, ListFeed};
use crate::ui::main_window::MainWindow;
use crate::ui::placement::open_move;

/// The Main window's least width, as `app.rs` opens it.
const LEAST_WIDTH: f32 = 760.;

/// The Main window's least height, as `app.rs` opens it.
const LEAST_HEIGHT: f32 = 520.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    /// The sidebar grouped by Account.
    Grouped,
    /// The same at the Main window's least width.
    GroupedNarrow,
    /// The same at 1440 wide.
    GroupedWide,
    /// The same at the Main window's least size.
    GroupedShort,
    /// A new Project being named, in the work Account.
    Naming,
    /// Moving a Task, refused because Computer use runs in it.
    MoveRefused,
    /// The home Account's group folded to its heading.
    Folded,
    /// The keyboard moved by this many presses of Tab, its ring showing.
    Tabbed(usize),
}

pub(super) fn home() -> AccountChoice {
    AccountChoice::Account(
        "0190f0e2-6c1e-7b1a-9f00-0000000000a1"
            .parse::<AccountId>()
            .unwrap(),
    )
}

pub(super) fn work() -> AccountChoice {
    AccountChoice::Account(
        "0190f0e2-6c1e-7b1a-9f00-0000000000a2"
            .parse::<AccountId>()
            .unwrap(),
    )
}

/// The two Accounts, as Settings would have read them.
pub(super) fn entries() -> Vec<AccountEntry> {
    let entry = |account: AccountChoice, server: &str, email: &str| AccountEntry {
        account: account.account().unwrap(),
        server: server.to_owned(),
        email: email.to_owned(),
        alias: None,
        machines: Vec::new(),
        problem: None,
        sync: None,
        signed_out_elsewhere: false,
    };
    vec![
        entry(home(), "https://sync.home.example", "ada@home.example"),
        entry(
            work(),
            "https://sync.lovelace-labs.example",
            "ada.lovelace@lovelace-labs.example",
        ),
    ]
}

/// Signs `app` in to both Accounts, with the work one as the Default
/// Account, and puts the sample things in them: Taxes and its Tasks at work,
/// Home and the trip at home, the newsletter on This Machine only.
pub(super) fn sign_in_to_both(app: &mut AppState, cx: &mut gpui::Context<'_, AppState>) {
    app.take_in_accounts(&entries(), cx);
    app.take_in_default_account(Some(work()), cx);
    let placed: Vec<TaskInfo> = tasks()
        .into_iter()
        .map(|task| {
            let account = if task.project == Some(project_id(1)) {
                work()
            } else if task.project.is_none() && task.id == task_id(4) {
                AccountChoice::ThisMachineOnly
            } else {
                home()
            };
            TaskInfo { account, ..task }
        })
        .collect();
    app.receive(ListFeed::Event(TaskListEvent::Resubscribed(placed)), cx);
    let mut projects = projects();
    for project in &mut projects {
        project.account = if project.id == project_id(1) {
            work()
        } else {
            home()
        };
    }
    app.projects_loaded(projects, cx);
    let mut automations = automations();
    for (index, automation) in automations.iter_mut().enumerate() {
        automation.account = if index % 2 == 0 {
            work()
        } else {
            AccountChoice::ThisMachineOnly
        };
    }
    app.automations_loaded(automations, cx);
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| app.update(cx, sign_in_to_both));
    let (width, height) = match scene {
        Scene::GroupedNarrow => (LEAST_WIDTH, HEIGHT),
        Scene::GroupedShort => (LEAST_WIDTH, LEAST_HEIGHT),
        Scene::GroupedWide => (1440., 900.),
        Scene::Grouped
        | Scene::Naming
        | Scene::MoveRefused
        | Scene::Folded
        | Scene::Tabbed(_) => (1280., HEIGHT),
    };
    let mut main = None;
    let window = cx
        .open_window(size(px(width), px(height)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main: Entity<MainWindow> = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    match scene {
        Scene::Naming => {
            cx.update_window(window.into(), |_, window, cx| {
                main.update(cx, |main, cx| main.start_naming_project(window, cx));
            })
            .unwrap();
        }
        Scene::MoveRefused => {
            let opened = app.clone();
            let model = cx
                .update_window(window.into(), |_, window, cx| {
                    open_move(
                        opened,
                        AccountThing::Task { id: task_id(2) },
                        MovedKind::Task,
                        "Plan the Lisbon trip",
                        home(),
                        window,
                        cx,
                    )
                })
                .unwrap();
            cx.update(|cx| {
                model.update(cx, |model, cx| {
                    model.refused(
                        "Computer use is running in this Task. Stop it, then move the Task.",
                        cx,
                    );
                });
            });
        }
        // A window this narrow folds the sidebar away; the scene opens it,
        // as its toggle does, to show it grouped by Account.
        Scene::GroupedNarrow | Scene::GroupedShort => {
            cx.run_until_parked();
            cx.update(|cx| app.update(cx, AppState::toggle_sidebar));
        }
        Scene::Folded => {
            cx.update(|cx| main.update(cx, |main, _| main.fold_account(home())));
        }
        Scene::Tabbed(presses) => {
            cx.update(crate::ui::keyboard::bind_keys);
            cx.run_until_parked();
            for _ in 0..presses {
                cx.update_window(window.into(), |_, window, cx| {
                    // Headless, no window is active, so nothing takes a
                    // press with no focus; Tab from nowhere does this.
                    if window.focused(cx).is_none() {
                        window.focus_next(cx);
                    }
                    window.dispatch_keystroke(gpui::Keystroke::parse("tab").unwrap(), cx);
                })
                .unwrap();
                cx.run_until_parked();
            }
        }
        Scene::Grouped | Scene::GroupedWide => {}
    }
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_accounts() {
    let directory = super::directory();
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Grouped, "accounts-sidebar"),
        (Scene::GroupedNarrow, "accounts-sidebar-narrow"),
        (Scene::Folded, "accounts-sidebar-folded"),
        (Scene::Tabbed(1), "focus-ring-button"),
        (Scene::Tabbed(4), "focus-ring-row"),

        (Scene::GroupedWide, "accounts-sidebar-wide"),
        (Scene::GroupedShort, "accounts-sidebar-short"),
        (Scene::Naming, "accounts-new-project"),
        (Scene::MoveRefused, "accounts-move-refused"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
