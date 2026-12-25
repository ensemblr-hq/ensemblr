//! A Workspace on a Machine that has no clone of the repository yet (ADR
//! 0263): Create from… lists from a clone the app reaches, and Create clones
//! the repository to the Machine picked before it makes the Workspace there.

use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_client::{BranchInfo, ProjectInfo, WorkspacesEvent};
use ensemblr_core::ProjectId;
use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_component::WindowExt;
use serde_json::{Value, json};

use super::super::CreateFrom;
use super::elsewhere::{dialog_over, env, here, there, two_machines};
use crate::model::create_from::{Pick, Tab};
use crate::model::environment_picker::Unavailable;
use crate::model::workspaces::Everything;
use crate::model::workspaces::testing::{project, project_id};
use crate::state::app::Feed;
use crate::state::fake_daemon::cloning::{Clones, big_tasty, held_clone, with_big_tasty};
use crate::state::fake_daemon::wait_until;
use crate::strings::environments::THIS_MACHINE;

/// A branch called `name`, on the remote when `remote`.
fn branch(name: &str, remote: bool) -> BranchInfo {
    BranchInfo {
        name: name.to_owned(),
        local: true,
        remote,
        default: false,
        checked_out: false,
        updated: 0,
    }
}

/// Puts the dialog on the Branches tab with a branch the remote has, which
/// this Mac's Workspace holds, and a local one, the first selected.
pub(super) fn on_branches(dialog: &Entity<CreateFrom>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            let remote = BranchInfo {
                local: false,
                ..branch("theirs", true)
            };
            let branches = vec![branch("you/mine", true), branch("wip", false), remote];
            dialog.receive(Tab::Branches, (branches, Vec::new()), 0, window, cx);
        });
    });
    cx.run_until_parked();
}

/// The titles of the dialog's rows.
fn titles(dialog: &Entity<CreateFrom>, cx: &VisualTestContext) -> Vec<String> {
    dialog.read_with(cx, |dialog, _| {
        dialog
            .rows
            .iter()
            .map(|row| row.title.to_string())
            .collect()
    })
}

/// Picks the Machine numbered `machine` and presses Enter.
pub(super) fn create_on(dialog: &Entity<CreateFrom>, machine: u128, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.choose_machine(env(machine), cx);
            if let Some(key) = dialog.selected_key().cloned() {
                dialog.act(&key, false, window, cx);
            }
        });
    });
}

#[gpui::test]
fn a_machine_without_a_clone_lists_only_remote_branches_and_holds_none(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones::default());
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, _, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);
    assert_eq!(titles(&dialog, window), ["you/mine", "wip", "theirs"]);
    let held = |dialog: &Entity<CreateFrom>, window: &VisualTestContext| {
        dialog.read_with(window, |dialog, _| {
            matches!(
                dialog.rows[0].act,
                super::super::Act::Source(Pick::Held { .. })
            )
        })
    };
    assert!(held(&dialog, window), "this Mac's Workspace has the branch");

    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| dialog.choose_machine(env(3), cx));
    });

    assert_eq!(titles(&dialog, window), ["you/mine", "theirs"]);
    dialog.read_with(window, |dialog, _| {
        assert_eq!(dialog.project, here(), "the lists stay on the clone shown");
        assert!(
            dialog.rows.iter().all(|row| row.tag.is_none()),
            "every row is remote there, so none says so"
        );
    });
    assert!(!held(&dialog, window));
}

#[gpui::test]
fn creating_clones_on_a_machine_without_the_project_then_creates_there(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, _, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);

    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(window.debug_bounds("create-from-cloning-0").is_some());
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.choose_machine(env(2), cx);
            dialog.choose_project(project_id(102), cx);
            assert_eq!(dialog.machine, Some(env(3)), "nothing is retargeted");
            assert_eq!(dialog.project, here());
        });
    });

    release.send(()).expect("the clone waits");
    wait_until(window, |cx| {
        cx.run_until_parked();
        !fake.requests("create_workspace").is_empty()
    });
    assert_eq!(
        fake.requests("clone_project")[0]["repository"],
        "git@github.com:o/r.git"
    );
    let asked = fake.requests("create_workspace");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["project"], json!(project_id(301)));
    crate::state::fake_daemon::wait_closed(window);
}

#[gpui::test]
fn closing_the_dialog_during_the_clone_never_creates(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());

    window.update(WindowExt::close_dialog);
    drop(dialog);
    window.update(|window, cx| window.draw(cx).clear(cx));
    release.send(()).expect("the clone waits");

    wait_until(window, |cx| {
        app.read_with(cx, |app, _| {
            app.clone_on(here(), env(3)) == Some(project_id(301))
        })
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    window.run_until_parked();
    assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());
}

#[gpui::test]
fn a_failed_clone_says_so_on_the_row_and_try_again_works(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones {
        refused: 1,
        ..Clones::default()
    });
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, _, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);

    create_on(&dialog, 3, window);
    wait_until(window, |cx| {
        cx.run_until_parked();
        dialog.read_with(cx, |dialog, _| dialog.failed.is_some())
    });
    dialog.read_with(window, |dialog, _| {
        let why = dialog.failed.as_ref().map(|(_, why)| why.as_str());
        assert!(
            why.is_some_and(|why| why.starts_with(crate::strings::picker::CLONE_FAILED.get())),
            "{why:?}"
        );
        assert!(dialog.creating.is_none(), "Create works again");
    });
    assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());

    create_on(&dialog, 3, window);
    wait_until(window, |cx| {
        cx.run_until_parked();
        !fake.requests("create_workspace").is_empty()
    });
    assert_eq!(fake.requests("clone_project").len(), 2);
}

#[gpui::test]
fn a_named_default_branch_listed_on_another_machine_is_cut_by_name(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones::default());
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, _, dialog) = dialog_over(cx, state, here());
    let release = BranchInfo {
        default: true,
        ..branch("release", true)
    };
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Branches, (vec![release], Vec::new()), 0, window, cx);
        });
    });
    window.run_until_parked();

    create_on(&dialog, 3, window);

    wait_until(window, |cx| {
        cx.run_until_parked();
        !fake.requests("create_workspace").is_empty()
    });
    assert_eq!(
        fake.requests("create_workspace")[0]["source"],
        json!({"kind": "branch", "name": "release", "duplicate": true})
    );
}

#[gpui::test]
fn a_clone_that_lost_to_another_uses_the_project_it_left(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones {
        refused: 1,
        raced: true,
        ..Clones::default()
    });
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, _, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);

    create_on(&dialog, 3, window);

    wait_until(window, |cx| {
        cx.run_until_parked();
        !fake.requests("create_workspace").is_empty()
    });
    assert_eq!(
        fake.requests("create_workspace")[0]["project"],
        json!(project_id(301))
    );
}

#[gpui::test]
fn two_creates_to_one_destination_clone_once(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let app = cx.update(|cx| gpui::AppContext::new(cx, |_| state));
    let answers = Arc::new(Mutex::new(Vec::<ProjectId>::new()));
    for _ in 0..2 {
        let answers = Arc::clone(&answers);
        let placed = app.update(cx, |app, cx| app.project_on(here(), env(3), cx));
        cx.spawn(|_| async move {
            if let Ok(there) = placed.await {
                answers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(there);
            }
        })
        .detach();
    }
    wait_until(cx, |_| !fake.requests("clone_project").is_empty());
    release.send(()).expect("the clone waits");

    wait_until(cx, |_| {
        answers.lock().unwrap_or_else(PoisonError::into_inner).len() == 2
    });
    assert_eq!(fake.requests("clone_project").len(), 1);
    assert_eq!(
        *answers.lock().unwrap_or_else(PoisonError::into_inner),
        [project_id(301), project_id(301)]
    );
}

#[test]
fn the_machine_picker_lists_every_machine_with_its_reason() {
    use crate::model::Connection;
    use crate::model::environment_picker::EnvState;

    let app = two_machines()
        .with_ready_environment(env(3), "BigTasty", Everything::default())
        .with_environment_down(env(4), "Mini", Connection::Unreachable, None, Vec::new())
        .with_environment_down(env(5), "Old", Connection::Incompatible, None, Vec::new());
    let listed = |project| {
        app.machines(project, env(1))
            .expect("several Environments")
            .choices
            .into_iter()
            .map(|choice| (choice.name, choice.unavailable, choice.clones))
            .collect::<Vec<_>>()
    };
    let down = |state| Some(Unavailable::Down(state));
    let row = |name: &str, unavailable, clones| (name.to_owned(), unavailable, clones);
    assert_eq!(
        listed(here()),
        [
            row(THIS_MACHINE.get(), None, false),
            row("Studio", None, false),
            row("BigTasty", None, true),
            row("Mini", down(EnvState::Unreachable), true),
            row("Old", down(EnvState::Incompatible(None)), true),
        ]
    );
    let only_studio = listed(project_id(102));
    assert_eq!(
        only_studio[0],
        row(THIS_MACHINE.get(), Some(Unavailable::NoRemote), true)
    );
    assert_eq!(only_studio[1], row("Studio", None, false));
}

#[gpui::test]
fn the_machine_choice_sticks_across_a_repository_change(cx: &mut TestAppContext) {
    let mut state = two_machines();
    state.fold(Feed::Event(WorkspacesEvent::ProjectChanged(ProjectInfo {
        origin: Some("github.com/o/other".to_owned()),
        origin_url: Some("git@github.com:o/other.git".to_owned()),
        ..project(2, "other")
    })));
    let state = state.with_ready_environment(env(3), "BigTasty", Everything::default());
    let (window, _, dialog) = dialog_over(cx, state, here());
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.choose_machine(env(3), cx);
            dialog.choose_project(project_id(2), cx);
            assert_eq!(dialog.project, project_id(2));
            assert_eq!(dialog.machine, Some(env(3)), "it clones there");

            dialog.choose_project(project_id(102), cx);
            assert_eq!(dialog.project, project_id(102));
            assert_eq!(dialog.machine, None, "no remote to clone it from");

            dialog.choose_machine(env(2), cx);
            dialog.choose_project(here(), cx);
            assert_eq!(dialog.project, there(), "Studio holds it too");
        });
    });
}
