//! The Open repository and Quick start dialogs closed by the user while
//! their Project is still being made: the Project still gets its first
//! Workspace, and the dialog that finished doesn't close one opened since.
//!
//! A fake daemon holds the clone's or the create's answer until the test
//! has closed the dialog, so the order is the test's, not the machine's.
//!
//! Most close the dialog the way a user does, through gpui-component's own
//! Escape binding and a click on its backdrop, so its `on_close` wiring in
//! `show` is what runs.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use ensemblr_core::paths::Places;
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use gpui_component::WindowExt as _;
use serde_json::{Value, json};

use super::{OpenProjectDialog, QuickStartDialog, Source, show_open_project, show_quick_start};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

/// The Project the daemon answers with.
const PROJECT: &str = "0196a000-0000-7000-8000-000000000001";

/// How long the fake waits for the test to let an answer go, and the test
/// for the request to arrive.
const PATIENCE: Duration = Duration::from_secs(10);

fn project() -> Value {
    json!({
        "id": PROJECT,
        "name": "hello-world",
        "remote": "octocat/hello-world",
        "path": "/tmp/ensemblr-app-test-hello-world",
        "cloned": true,
    })
}

/// A fake daemon whose `clone_project` and `create_project` wait for the
/// test: each tells `started` it arrived, then waits on `release`.
fn daemon(started: Sender<()>, release: Receiver<()>) -> FakeDaemon {
    daemon_answering(started, release, false)
}

/// [`daemon`], whose held `clone_project` and `create_project` end in a
/// failure when `fails`.
fn daemon_answering(started: Sender<()>, release: Receiver<()>, fails: bool) -> FakeDaemon {
    let started = Mutex::new(started);
    let release = Mutex::new(release);
    let hold = move || {
        let _sent = started
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(());
        let _released = release
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv_timeout(PATIENCE);
    };
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("list_gh_repositories") => json!({"ok": {
            "type": "gh_repositories",
            "repositories": [{
                "name_with_owner": "octocat/hello-world",
                "description": null,
                "private": false,
                "updated_at": null,
            }],
        }}),
        Some("clone_project" | "clone_hosted_project" | "create_project") if fails => {
            hold();
            json!({"err": {"code": "unsupported"}})
        }
        Some("clone_project" | "clone_hosted_project") => {
            hold();
            json!({"ok": {"type": "project", "project": project()}})
        }
        Some("create_project") => {
            hold();
            json!({"ok": {"type": "project_created", "project": project(), "notices": []}})
        }
        _ => done(),
    })
}

/// An app connected to `fake`, a window whose root can hold dialogs, and
/// the runtime the app's client runs on, which the test keeps alive.
fn connected<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<AppState>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    FakeDaemon::allow(cx);
    let dir = std::env::temp_dir().join("ensemblr-app-test-projects");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
    cx.update(ensemblr_ui::theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    cx.run_until_parked();
    (app, cx, runtime)
}

/// The dialog's close button or Escape: its hook, then the dialog going.
/// (`close_dialog` alone is how a dialog closes itself and says nothing.)
fn user_closes(cx: &mut VisualTestContext, close: impl FnOnce(&mut gpui::Window, &mut gpui::App)) {
    cx.update(|window, cx| {
        close(window, cx);
        window.close_dialog(cx);
    });
}

fn dialog_open(cx: &mut VisualTestContext) -> bool {
    cx.update(gpui_component::WindowExt::has_active_dialog)
}

/// Waits for the fake to have the held request.
fn held(started: &Receiver<()>) {
    started
        .recv_timeout(PATIENCE)
        .expect("the daemon got the request");
}

/// Waits until the daemon got its one create-workspace request, and answers
/// it.
fn workspace_asked_for(fake: &FakeDaemon, cx: &mut VisualTestContext) -> Value {
    wait_until_window(cx, |_| fake.requests("create_workspace").len() == 1);
    fake.requests("create_workspace").remove(0)
}

/// [`wait_until`] for a window's context.
fn wait_until_window(
    cx: &mut VisualTestContext,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let started = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(started.elapsed() < PATIENCE, "the app never got there");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Opens the Open repository dialog with its one repository selected and
/// clones it.
fn clone_it(app: &Entity<AppState>, cx: &mut VisualTestContext) -> Entity<OpenProjectDialog> {
    let view: Rc<RefCell<Option<Entity<OpenProjectDialog>>>> = Rc::default();
    let kept = Rc::clone(&view);
    cx.update(|window, cx| {
        let dialog = show_open_project(app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.as_online(vec![Source::github()], cx);
            dialog.receive(
                &Source::github(),
                vec![ensemblr_client::settings::ForgeRepoInfo {
                    path: "octocat/hello-world".to_owned(),
                    description: None,
                    visibility: ensemblr_client::settings::ForgeVisibility::Public,
                    updated_at: None,
                }],
                cx,
            );
            dialog.clone_selected(window, cx);
        });
        *kept.borrow_mut() = Some(dialog);
    });
    view.borrow_mut().take().expect("the dialog opened")
}

/// Opens Quick start named, with its owners in, and creates the Project.
fn create_it(app: &Entity<AppState>, cx: &mut VisualTestContext) -> Entity<QuickStartDialog> {
    let view: Rc<RefCell<Option<Entity<QuickStartDialog>>>> = Rc::default();
    let kept = Rc::clone(&view);
    cx.update(|window, cx| {
        let dialog = show_quick_start(app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.fill("hello-world", PathBuf::from("/tmp"), false, window, cx);
            dialog.receive(&super::testing_owners(), cx);
            dialog.create(window, cx);
        });
        *kept.borrow_mut() = Some(dialog);
    });
    view.borrow_mut().take().expect("the dialog opened")
}

#[gpui::test]
fn a_clone_finishing_with_its_dialog_open_closes_it_and_opens_the_workspace(
    cx: &mut TestAppContext,
) {
    let (started, seen) = channel();
    let (release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);

    let _dialog = clone_it(&app, cx);
    held(&seen);
    assert!(dialog_open(cx), "the dialog stays while it clones");
    release.send(()).expect("the daemon waits");

    let asked = workspace_asked_for(&fake, cx);
    assert_eq!(asked["project"], PROJECT);
    wait_until_window(cx, |cx| !dialog_open(cx));
}

#[gpui::test]
fn a_clone_finishing_after_the_user_closed_its_dialog_still_opens_the_workspace(
    cx: &mut TestAppContext,
) {
    let (started, seen) = channel();
    let (release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);

    let dialog = clone_it(&app, cx);
    held(&seen);
    user_closes(cx, |window, cx| {
        OpenProjectDialog::closed(&dialog, window, cx);
    });
    // Something else is on top by the time the clone ends.
    cx.update(|window, cx| {
        show_quick_start(&app, window, cx);
    });
    assert!(dialog_open(cx));
    release.send(()).expect("the daemon waits");

    let asked = workspace_asked_for(&fake, cx);
    assert_eq!(asked["project"], PROJECT);
    cx.run_until_parked();
    assert!(
        dialog_open(cx),
        "the finished clone left the dialog opened since alone"
    );
}

#[gpui::test]
fn a_project_created_after_the_user_closed_its_dialog_still_opens_the_workspace(
    cx: &mut TestAppContext,
) {
    let (started, seen) = channel();
    let (release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);

    let dialog = create_it(&app, cx);
    held(&seen);
    user_closes(cx, |window, cx| {
        QuickStartDialog::closed(&dialog, window, cx);
    });
    cx.update(|window, cx| {
        show_open_project(&app, window, cx);
    });
    assert!(dialog_open(cx));
    release.send(()).expect("the daemon waits");

    let asked = workspace_asked_for(&fake, cx);
    assert_eq!(asked["project"], PROJECT);
    cx.run_until_parked();
    assert!(
        dialog_open(cx),
        "the finished create left the dialog opened since alone"
    );
}

#[gpui::test]
fn create_waits_until_the_owners_are_in(cx: &mut TestAppContext) {
    let (started, seen) = channel();
    let (release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);

    let dialog = cx.update(|window, cx| {
        let dialog = show_quick_start(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.fill("hello-world", PathBuf::from("/tmp"), false, window, cx);
            dialog.create(window, cx);
        });
        dialog
    });
    assert!(
        seen.recv_timeout(Duration::from_millis(200)).is_err(),
        "nothing is made before the owners are in"
    );
    cx.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.receive(&super::testing_owners(), cx);
            dialog.create(window, cx);
        });
    });

    held(&seen);
    release.send(()).expect("the daemon waits");
    // The fake logs a request once it has answered it.
    wait_until_window(cx, |_| !fake.requests("create_project").is_empty());
    assert_eq!(fake.requests("create_project")[0]["owner"], "ensemblr-hq");
}

/// How a user closes a dialog without clicking its buttons.
#[derive(Clone, Copy)]
enum Close {
    /// Escape, which the close button sends too.
    Escape,
    /// A press on the backdrop, outside the dialog.
    Backdrop,
}

/// Closes the top dialog as the user does, through its own bindings.
fn dismiss(cx: &mut VisualTestContext, how: Close) {
    cx.run_until_parked();
    match how {
        Close::Escape => cx.simulate_keystrokes("escape"),
        Close::Backdrop => cx.simulate_click(point(px(10.), px(700.)), Modifiers::none()),
    }
    cx.run_until_parked();
}

/// The notifications on screen.
fn notices(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| window.notifications(cx).len())
}

/// Closes a running clone's dialog as `how`, opens another dialog over the
/// place, and lets the clone end in `fails`' way.
fn closed_clone_ends(how: Close, fails: bool, cx: &mut TestAppContext) {
    let (started, seen) = channel();
    let (release, wait) = channel();
    let fake = daemon_answering(started, wait, fails);
    let (app, cx, _runtime) = connected(&fake, cx);

    let _dialog = clone_it(&app, cx);
    held(&seen);
    cx.run_until_parked();
    assert_eq!(notices(cx), 0);
    dismiss(cx, how);
    assert!(!dialog_open(cx), "the user's close closed the dialog");
    assert_eq!(notices(cx), 1, "the user hears the clone goes on, once");
    cx.update(|window, cx| {
        show_quick_start(&app, window, cx);
    });
    release.send(()).expect("the daemon waits");

    if fails {
        wait_until_window(cx, |cx| notices(cx) == 2);
        assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());
    } else {
        let asked = workspace_asked_for(&fake, cx);
        assert_eq!(asked["project"], PROJECT);
    }
    cx.run_until_parked();
    let hosted = fake.requests("clone_hosted_project");
    assert_eq!(
        hosted.len(),
        1,
        "a listed repository clones by its host and path"
    );
    assert!(
        hosted[0]["host"].is_string() && hosted[0]["repository"].is_string(),
        "the request carries the host and the path, not an address: {}",
        hosted[0]
    );
    assert_eq!(fake.requests("clone_project"), Vec::<Value>::new());
    assert!(dialog_open(cx), "the dialog opened since stays");
}

/// [`closed_clone_ends`] for Quick start's create.
fn closed_create_ends(how: Close, fails: bool, cx: &mut TestAppContext) {
    let (started, seen) = channel();
    let (release, wait) = channel();
    let fake = daemon_answering(started, wait, fails);
    let (app, cx, _runtime) = connected(&fake, cx);

    let _dialog = create_it(&app, cx);
    held(&seen);
    cx.run_until_parked();
    assert_eq!(notices(cx), 0);
    dismiss(cx, how);
    assert!(!dialog_open(cx), "the user's close closed the dialog");
    assert_eq!(notices(cx), 1, "the user hears the create goes on, once");
    cx.update(|window, cx| {
        show_open_project(&app, window, cx);
    });
    release.send(()).expect("the daemon waits");

    if fails {
        wait_until_window(cx, |cx| notices(cx) == 2);
        assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());
    } else {
        let asked = workspace_asked_for(&fake, cx);
        assert_eq!(asked["project"], PROJECT);
    }
    cx.run_until_parked();
    assert!(dialog_open(cx), "the dialog opened since stays");
}

#[gpui::test]
fn escape_while_cloning_closes_the_dialog_and_the_clone_still_opens_the_workspace(
    cx: &mut TestAppContext,
) {
    closed_clone_ends(Close::Escape, false, cx);
}

#[gpui::test]
fn a_click_outside_while_cloning_closes_the_dialog_and_the_clone_still_opens_the_workspace(
    cx: &mut TestAppContext,
) {
    closed_clone_ends(Close::Backdrop, false, cx);
}

#[gpui::test]
fn a_clone_failing_after_escape_is_a_notification_and_no_workspace(cx: &mut TestAppContext) {
    closed_clone_ends(Close::Escape, true, cx);
}

#[gpui::test]
fn escape_while_creating_closes_the_dialog_and_the_project_still_opens_the_workspace(
    cx: &mut TestAppContext,
) {
    closed_create_ends(Close::Escape, false, cx);
}

#[gpui::test]
fn a_click_outside_while_creating_closes_the_dialog_and_the_project_still_opens_the_workspace(
    cx: &mut TestAppContext,
) {
    closed_create_ends(Close::Backdrop, false, cx);
}

#[gpui::test]
fn a_create_failing_after_escape_is_a_notification_and_no_workspace(cx: &mut TestAppContext) {
    closed_create_ends(Close::Escape, true, cx);
}

#[gpui::test]
fn escape_on_an_idle_dialog_closes_it_and_says_nothing(cx: &mut TestAppContext) {
    let (started, _seen) = channel();
    let (_release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);

    for open in [
        |app: &Entity<AppState>, window: &mut gpui::Window, cx: &mut gpui::App| {
            show_open_project(app, window, cx);
        },
        |app: &Entity<AppState>, window: &mut gpui::Window, cx: &mut gpui::App| {
            show_quick_start(app, window, cx);
        },
    ] {
        cx.update(|window, cx| open(&app, window, cx));
        cx.run_until_parked();
        assert!(dialog_open(cx));
        dismiss(cx, Close::Escape);
        assert!(!dialog_open(cx));
        assert_eq!(notices(cx), 0);
    }
    assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());
}

#[gpui::test]
fn owners_answered_for_an_environment_no_longer_picked_are_dropped(cx: &mut TestAppContext) {
    let (started, _seen) = channel();
    let (_release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);
    let dialog = cx.update(|window, cx| show_quick_start(&app, window, cx));
    cx.run_until_parked();
    let before = dialog.read_with(cx, |dialog, _| dialog.choice());

    // A slow lookup of an Environment the user has since left answers.
    let left = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(9));
    dialog.update(cx, |dialog, cx| {
        let github = super::owners::Target {
            forge: ensemblr_core::forge::Forge::Github,
            host: "github.com".to_owned(),
        };
        dialog.answered(left, 0, &github, Ok(super::testing_owners()), cx);
    });

    assert_eq!(
        dialog.read_with(cx, |dialog, _| dialog.choice()),
        before,
        "another Environment's owners would pick where the Project is published"
    );
}

#[gpui::test]
fn switching_environment_asks_that_environment_for_its_sign_ins(cx: &mut TestAppContext) {
    let (started, _seen) = channel();
    let (_release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);
    let dialog = cx.update(|window, cx| show_quick_start(&app, window, cx));
    cx.run_until_parked();
    let env = cx.update(|_, cx| crate::state::folders::own(&app, cx));

    let left = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(9));
    dialog.update(cx, |dialog, cx| {
        dialog.discovered(
            left,
            Ok(super::signed_in::glab_report(&["elsewhere.example"])),
            cx,
        );
    });
    assert_ne!(
        dialog.read_with(cx, |dialog, _| dialog.hosts()),
        ["elsewhere.example"],
        "a report of an Environment no longer picked is dropped"
    );

    dialog.update(cx, |dialog, cx| {
        dialog.discovered(
            env,
            Ok(super::signed_in::glab_report(&["git.corp.example"])),
            cx,
        );
    });
    assert_eq!(
        dialog.read_with(cx, |dialog, _| dialog.hosts()),
        ["git.corp.example"],
        "the origin machine's GitHub is gone: the Environment only has glab"
    );
}

#[gpui::test]
fn an_owner_list_asked_before_the_groups_were_reordered_is_dropped(cx: &mut TestAppContext) {
    let (started, _seen) = channel();
    let (_release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);
    let dialog = cx.update(|window, cx| show_quick_start(&app, window, cx));
    cx.run_until_parked();
    let env = cx.update(|_, cx| crate::state::folders::own(&app, cx));
    let gitlab = super::owners::Target {
        forge: ensemblr_core::forge::Forge::Gitlab,
        host: "git.corp.example".to_owned(),
    };

    dialog.update(cx, |dialog, cx| {
        dialog.discovered(
            env,
            Ok(super::signed_in::glab_report(&["git.corp.example"])),
            cx,
        );
    });
    let asked = dialog.read_with(cx, |dialog, _| dialog.generation());
    let mut both = super::signed_in::glab_report(&["git.corp.example"]);
    for check in &mut both.checks {
        check.state = ensemblr_core::setup::CheckState::Passed;
    }
    dialog.update(cx, |dialog, cx| dialog.discovered(env, Ok(both), cx));
    assert_eq!(
        dialog.read_with(cx, |dialog, _| dialog.hosts()),
        ["github.com", "git.corp.example"],
        "GitHub now comes first"
    );

    dialog.update(cx, |dialog, cx| {
        dialog.answered(env, asked, &gitlab, Ok(super::testing_owners()), cx);
    });
    assert_eq!(
        dialog.read_with(cx, |dialog, _| dialog.owners_ready()),
        Vec::<String>::new(),
        "an answer of an earlier discovery lands under no group"
    );

    let now = dialog.read_with(cx, |dialog, _| dialog.generation());
    dialog.update(cx, |dialog, cx| {
        dialog.answered(env, now, &gitlab, Ok(super::testing_owners()), cx);
    });
    assert_eq!(
        dialog.read_with(cx, |dialog, _| dialog.owners_ready()),
        ["git.corp.example"],
        "a current answer lands under its own host, whatever its index"
    );
}

#[gpui::test]
fn a_cold_daemons_unsettled_report_keeps_quick_start_loading(cx: &mut TestAppContext) {
    let (started, _seen) = channel();
    let (_release, wait) = channel();
    let fake = daemon(started, wait);
    let (app, cx, _runtime) = connected(&fake, cx);
    let dialog = cx.update(|window, cx| show_quick_start(&app, window, cx));
    cx.run_until_parked();
    let env = cx.update(|_, cx| crate::state::folders::own(&app, cx));

    dialog.update(cx, |dialog, cx| {
        dialog.discovered(env, Ok(super::signed_in::pending_glab_report(&[])), cx);
    });
    assert!(
        dialog.read_with(cx, |dialog, _| dialog.is_loading()),
        "no host is known to be signed out before the checks settle"
    );
    dialog.update(cx, |dialog, cx| {
        dialog.discovered(
            env,
            Ok(super::signed_in::glab_report(&["git.corp.example"])),
            cx,
        );
    });
    assert!(dialog.read_with(cx, |dialog, _| dialog.hosts() == ["git.corp.example"]));
}
