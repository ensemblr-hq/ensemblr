use ensemblr_client::move_workspace::MoveStep;
use ensemblr_client::{HarnessInfo, MoveBusy, MoveCheck, Readiness, SshTarget};
use ensemblr_core::{EnvironmentId, HarnessId, SessionId, WorkspaceId};
use gpui::TestAppContext;

use super::*;
use crate::command::environments::EnvironmentCommand;
use crate::command::{Availability, CommandId, Ctx, DisabledReason, availability};
use crate::model::Connection;
use crate::model::View;
use crate::model::environment::Reach;
use crate::model::moving::MoveProgress;
use crate::model::work_state::Busy;
use crate::model::workspaces::testing::workspace_id;
use crate::state::environments::EnvironmentConn;
use crate::state::layout::SavedLayout;

fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

fn choice(n: u128, name: &str, ready: bool) -> Choice {
    Choice {
        id: env(n),
        name: name.to_owned(),
        ready,
        own: false,
    }
}

fn check() -> MoveCheck {
    MoveCheck {
        busy: Vec::new(),
        harnesses: vec![HarnessId::Codex],
        estimate: 3 * 1024 * 1024,
        limit: 4 * 1024 * 1024 * 1024,
        origin: Some("github.com/you/ensemblr".to_owned()),
    }
}

fn ctx(view: View, ready: usize, moving: Vec<WorkspaceId>) -> Ctx {
    let mut ctx = Ctx::for_model_test(&AppState::offline(), &SavedLayout::default(), true)
        .for_workspace(workspace_id(1));
    ctx.view = view;
    ctx.environments.ready = ready;
    ctx.environments.moving = moving;
    ctx
}

#[test]
fn move_to_is_live_only_for_a_selected_workspace_with_another_environment_ready() {
    let id = CommandId::Environment(EnvironmentCommand::MoveTo);
    assert_eq!(
        availability(id, &ctx(View::Workspace, 2, vec![])),
        Availability::Live
    );
    assert_eq!(
        availability(id, &ctx(View::Board, 3, vec![])),
        Availability::Live
    );
    assert_eq!(
        availability(id, &ctx(View::Workspace, 1, vec![])),
        Availability::Disabled(DisabledReason::NoOtherEnvironment)
    );
    assert_eq!(
        availability(id, &ctx(View::History, 2, vec![])),
        Availability::Disabled(DisabledReason::NothingSelected)
    );
}

#[test]
fn a_workspace_that_is_moving_cannot_be_moved_again() {
    let id = CommandId::Environment(EnvironmentCommand::MoveTo);
    assert_eq!(
        availability(id, &ctx(View::Workspace, 2, vec![workspace_id(1)])),
        Availability::Disabled(DisabledReason::Busy(Busy::Moving))
    );
    // Another Workspace's Move doesn't hold this one.
    assert_eq!(
        availability(id, &ctx(View::Workspace, 2, vec![workspace_id(2)])),
        Availability::Live
    );
}

/// With nothing to ask with, the check fails rather than waits for ever.
#[gpui::test]
fn the_dialog_lists_the_target_it_checks_first_and_shows_what_the_answers_say(
    cx: &mut TestAppContext,
) {
    let app = cx.new(|_| AppState::offline());
    let sessions = vec![(
        SessionId::from_uuid(uuid::Uuid::from_u128(5)),
        "Fix it".to_owned(),
    )];
    let view = cx.new(|cx| {
        MoveView::new(
            app.clone(),
            workspace_id(1),
            "Move".into(),
            (
                env(1),
                vec![choice(2, "Studio", true), choice(3, "Build box", false)],
            ),
            sessions,
            cx,
        )
    });
    view.read_with(cx, |view, _| {
        assert_eq!(view.selected, Some(env(2)));
        assert!(matches!(view.stage, Stage::Failed(_)));
    });
    let mut busy = check();
    busy.busy = vec![MoveBusy::Turn {
        session: SessionId::from_uuid(uuid::Uuid::from_u128(5)),
    }];
    let target = [HarnessInfo {
        harness: HarnessId::Codex,
        readiness: Readiness::NotSignedIn,
        program: None,
        can_branch: true,
    }];
    view.update(cx, |view, cx| view.answered(&busy, &target, cx));
    view.read_with(cx, |view, _| {
        let Stage::Checked(said) = &view.stage else {
            panic!("the answers should have been shown");
        };
        assert!(!said.can_move());
        assert_eq!(said.busy, ["A turn runs in Fix it."]);
        assert_eq!(said.warnings.len(), 1);
    });
}

#[gpui::test]
fn a_move_reads_as_progress_on_the_workspace_it_moves(cx: &mut TestAppContext) {
    let mut state = AppState::offline();
    let key = state.key(workspace_id(1));
    let mut moving = MoveProgress::begin("Studio".to_owned());
    moving.step = MoveStep::Packing;
    state.moves_mut().show(key, moving);
    let app = cx.new(|_| state);
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.move_progress(workspace_id(1)).map(MoveProgress::line),
            Some("Moving to Studio · Packing".to_owned())
        );
        assert_eq!(app.move_progress(workspace_id(2)), None);
        assert_eq!(
            app.busy_workspaces().get(&workspace_id(1)),
            None,
            "a Workspace the Store doesn't know isn't listed busy"
        );
    });
}

#[gpui::test]
fn enter_leaves_move_to_open_while_its_button_is_off(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let mut conn = EnvironmentConn::saved(
        env(2),
        "Studio".to_owned(),
        Reach::Ssh(
            SshTarget {
                host: "studio.local".to_owned(),
                user: None,
                port: None,
                identity: None,
            },
            None,
        ),
    );
    conn.connection = Connection::Ready;
    let view = window.update(|window, cx| {
        let state = crate::ui::snapshots::fixtures::crowded().with_environments(None, vec![conn]);
        let app = cx.new(|_| state);
        open(&app, workspace_id(1), window, cx)
    });
    assert!(view.is_some(), "there is nowhere to move to");
    window.run_until_parked();

    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
}
