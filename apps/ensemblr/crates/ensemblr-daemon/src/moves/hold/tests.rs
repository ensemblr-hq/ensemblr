//! The hold: what it refuses at both layers, and how it expires.

use std::time::Duration;

use ensemblr_core::message::Message;
use ensemblr_core::{EnvironmentId, MoveId};
use ensemblr_protocol::{
    AgentRequest, DiscardScope, DiscardToken, Failure, MoveFailure, NewSession, Request,
    ReviewRequest, StartTerminal, TerminalRequest, WorkState,
};

use super::fixture::Fixture;
use super::{HOLD_EXPIRES, find, hold, holding, lift, refuses, release, touch, watch};
use crate::compute_queue::{self, Submit};
use crate::state::Held;
use tokio::time::Instant;

/// A hold for the Move numbered `mv`, of a Ready Workspace with no package.
fn held(mv: u128) -> Held {
    Held {
        mv: MoveId::from_uuid(uuid::Uuid::from_u128(mv)),
        to: EnvironmentId::from_uuid(uuid::Uuid::from_u128(9)),
        before: WorkState::Ready,
        package: None,
        touched: Instant::now(),
    }
}

fn moving(fixture: &Fixture) -> Failure {
    Failure::Move(MoveFailure::Moving {
        workspace: fixture.workspace,
    })
}

#[tokio::test]
async fn a_change_to_a_held_workspace_is_refused_and_a_read_is_not() {
    let fixture = Fixture::new();
    let (shared, workspace) = (&fixture.shared, fixture.workspace);
    let changes = [
        Request::SendMessage {
            prompt_id: None,
            session: fixture.session,
            message: Message {
                text: "carry on".to_owned(),
                tokens: Vec::new(),
                tray: Vec::new(),
            },
            how: ensemblr_core::followup::SendHow::Auto,
        },
        Request::StartSession(NewSession {
            workspace,
            id: None,
            model: None,
            thinking: None,
            prompt: None,
            prompt_id: None,
            modes: None,
            linked: Vec::new(),
            worktree: None,
        }),
        Request::Terminal(TerminalRequest::Start {
            workspace,
            start: StartTerminal::Shell,
            worktree: None,
        }),
        Request::Agent(AgentRequest::RestoreCheckpoint {
            workspace,
            turn: "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap(),
            branch: false,
        }),
        Request::ArchiveWorkspace { workspace },
        Request::RestoreWorkspace { workspace },
        Request::ContinueWorkspace { workspace },
        Request::DeleteWorkspace { workspace },
        Request::Review(ReviewRequest::Discard {
            workspace,
            scope: DiscardScope::AllUncommitted,
            token: DiscardToken(String::new()),
        }),
    ];
    let reads = [
        Request::ListProjects,
        Request::ListWorkspaces {
            project: None,
            archived: false,
        },
        Request::Terminal(TerminalRequest::List { workspace }),
        Request::SetPinned {
            workspace,
            pinned: true,
        },
    ];
    for request in changes.iter().chain(&reads) {
        assert_eq!(refuses(shared, request), None, "{request:?}, not held");
    }

    hold(shared, workspace, held(1)).unwrap();

    for request in &changes {
        assert_eq!(
            refuses(shared, request),
            Some(moving(&fixture)),
            "{request:?}"
        );
    }
    for request in &reads {
        assert_eq!(refuses(shared, request), None, "{request:?}");
    }
}

#[tokio::test]
async fn the_choke_points_refuse_what_the_control_layer_starts_itself() {
    let fixture = Fixture::new();
    let (shared, workspace) = (&fixture.shared, fixture.workspace);
    hold(shared, workspace, held(1)).unwrap();

    let job = compute_queue::submit(
        shared,
        Submit {
            workspace,
            session: None,
            label: "cargo test".to_owned(),
            command: "cargo test".to_owned(),
            cwd: None,
            worktree: None,
            tree: None,
            mark: None,
        },
    )
    .await;
    let terminal = crate::terminals::handle(
        shared,
        TerminalRequest::Start {
            workspace,
            start: StartTerminal::Shell,
            worktree: None,
        },
    )
    .await;
    let message = crate::sessions::handle(
        shared,
        Request::SendMessage {
            prompt_id: None,
            session: fixture.session,
            message: Message {
                text: "carry on".to_owned(),
                tokens: Vec::new(),
                tray: Vec::new(),
            },
            how: ensemblr_core::followup::SendHow::Auto,
        },
    )
    .await;

    assert_eq!(job.unwrap_err(), moving(&fixture));
    assert_eq!(terminal.unwrap_err(), moving(&fixture));
    assert_eq!(message.unwrap_err(), moving(&fixture));
}

#[tokio::test]
async fn a_discard_that_began_before_the_hold_is_refused_at_its_confirmation() {
    let fixture = Fixture::new();
    let (shared, workspace) = (&fixture.shared, fixture.workspace);
    hold(shared, workspace, held(1)).unwrap();

    let discard = crate::review::changes::confirm_discard(
        shared,
        workspace,
        DiscardScope::AllUncommitted,
        DiscardToken(String::new()),
    )
    .await;

    assert_eq!(discard.unwrap_err(), moving(&fixture));
}

#[tokio::test]
async fn a_second_move_cannot_hold_a_held_workspace() {
    let fixture = Fixture::new();
    let (shared, workspace) = (&fixture.shared, fixture.workspace);
    hold(shared, workspace, held(1)).unwrap();

    let again = hold(shared, workspace, held(2));

    assert_eq!(again, Err(MoveFailure::Moving { workspace }));
    assert_eq!(holding(shared, workspace), Some(held(1).mv));
    assert!(release(shared, workspace, held(1).mv).is_some());
    assert_eq!(holding(shared, workspace), None);
}

#[tokio::test(start_paused = true)]
async fn a_hold_expires_after_ten_minutes_without_a_read_and_a_read_renews_it() {
    let fixture = Fixture::new();
    let (shared, workspace) = (&fixture.shared, fixture.workspace);
    let mv = held(1).mv;
    hold(shared, workspace, held(1)).unwrap();
    super::set_work(shared, workspace, WorkState::Ready, WorkState::Moving);
    watch(shared, workspace, mv);
    let nearly = HOLD_EXPIRES.checked_sub(Duration::from_secs(60)).unwrap();

    tokio::time::sleep(nearly).await;
    assert!(touch(shared, mv));
    tokio::time::sleep(nearly).await;
    assert_eq!(holding(shared, workspace), Some(mv), "a read renewed it");
    assert_eq!(fixture.work(), WorkState::Moving);

    tokio::time::sleep(Duration::from_secs(120)).await;

    assert_eq!(holding(shared, workspace), None, "it ran out");
    assert_eq!(fixture.work(), WorkState::Ready);
    assert!(find(shared, mv).is_none());
    assert!(!touch(shared, mv));
}

#[tokio::test]
async fn lifting_a_hold_puts_back_what_the_workspace_was_doing() {
    let fixture = Fixture::new();
    let (shared, workspace) = (&fixture.shared, fixture.workspace);
    let package = fixture.dir.path().join("moves.pack");
    std::fs::write(&package, b"package").unwrap();
    hold(
        shared,
        workspace,
        Held {
            package: Some(package.clone()),
            ..held(1)
        },
    )
    .unwrap();
    super::set_work(shared, workspace, WorkState::Ready, WorkState::Moving);

    let lifted = lift(
        shared,
        workspace,
        held(1).mv,
        Some(ensemblr_protocol::MoveState::Abandoned),
    );

    assert!(lifted.is_some());
    assert_eq!(fixture.work(), WorkState::Ready);
    assert!(!package.exists());
    assert_eq!(holding(shared, workspace), None);
}

#[tokio::test]
async fn a_move_whose_hold_ran_out_touches_nothing_of_the_next_ones() {
    let fixture = Fixture::new();
    let (shared, workspace) = (&fixture.shared, fixture.workspace);
    hold(shared, workspace, held(2)).unwrap();

    assert!(!super::set_package(
        shared,
        held(1).mv,
        fixture.dir.path().join("first.pack")
    ));
    assert!(lift(shared, workspace, held(1).mv, None).is_none());

    assert_eq!(holding(shared, workspace), Some(held(2).mv));
    assert!(find(shared, held(2).mv).unwrap().1.package.is_none());
}
