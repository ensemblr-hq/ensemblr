//! The daemon answers every permission request by the Workspace's
//! Permission mode (ADR 0109; plan §5.1 #8): allowed at once, refused
//! without asking, or held for the user, who allows it once, for the
//! Session, or denies it. An allowance outlives a restart.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::time::Duration;

use crate::support;
use crate::support::sessions::{Follow, MEMORY_OFF, World, fake};
use ensemblr_client::{ClientError, Failure, SessionState};
use ensemblr_core::SessionId;
use ensemblr_core::modes::ModeChange;
use ensemblr_core::permission::{ApprovalAnswer, AskReason, PermissionMode, RefuseReason};
use ensemblr_core::timeline::EntryKind;
use ensemblr_daemon::Config;

/// What the daemon did with a Session's one tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Allowed,
    Asked(AskReason),
    Refused,
}

/// Plays `script` in a new Session and says what became of its call. An
/// asked call is denied, so the turn ends.
async fn outcome(world: &World, script: &str) -> Outcome {
    let session = world.open(script, "go").await.id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| {
            view.summary.state == SessionState::AwaitingApproval
                || support::sessions::ended(view.summary.state)
        })
        .await;
    if let Some(asked) = follow.view.detail.approvals.first().cloned() {
        assert_eq!(follow.view.summary.state, SessionState::AwaitingApproval);
        world
            .client
            .answer_approval(session, &asked.request, ApprovalAnswer::Deny)
            .await
            .unwrap();
        follow.until_idle().await;
        return Outcome::Asked(asked.reason);
    }
    // Phase 11: under Read only the gate refuses, with its own code for
    // what it can't vouch for.
    let refused = follow
        .kinds()
        .into_iter()
        .any(|kind| matches!(kind, EntryKind::ToolRefused { .. }));
    if refused {
        return Outcome::Refused;
    }
    let ran = follow.kinds().into_iter().any(|kind| {
        matches!(
            kind,
            EntryKind::ToolResult {
                is_error: false,
                ..
            }
        )
    });
    assert!(ran, "{:#?}", follow.view.entries);
    Outcome::Allowed
}

#[tokio::test(flavor = "multi_thread")]
async fn permission_modes_decide_each_request() {
    use AskReason::{ApprovalRequired, OutsideWorkspace};
    use Outcome::{Allowed, Asked, Refused};

    let world = World::new(fake(50.0), Some(MEMORY_OFF)).await;
    let table = [
        ("ask-read", [Allowed, Allowed, Allowed]),
        (
            "ask-edit-inside",
            [Allowed, Asked(ApprovalRequired), Refused],
        ),
        (
            "ask-edit-outside",
            [Asked(OutsideWorkspace), Asked(ApprovalRequired), Refused],
        ),
        ("ask-remember", [Allowed, Allowed, Refused]),
        ("ask-bash", [Allowed, Asked(ApprovalRequired), Refused]),
        ("ask-mcp", [Allowed, Asked(ApprovalRequired), Refused]),
    ];
    for (script, expected) in table {
        let mut decided = Vec::new();
        for mode in PermissionMode::ALL {
            world
                .client
                .set_permission_mode(world.workspace, Some(mode))
                .await
                .unwrap();
            decided.push(outcome(&world, script).await);
        }
        assert_eq!(decided, expected, "{script}");
    }
    world.shutdown().await;
}

/// Waits until `session` asks, and answers its request `answer`.
async fn answer(world: &World, follow: &mut Follow, session: SessionId, answer: ApprovalAnswer) {
    follow.until(|view| !view.detail.approvals.is_empty()).await;
    let request = follow.view.detail.approvals[0].request.clone();
    world
        .client
        .answer_approval(session, &request, answer)
        .await
        .unwrap();
    follow.until_idle().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_runs_or_refuses_the_call_and_is_recorded() {
    let world = World::new(fake(50.0), None).await;
    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let session = world.open("ask-bash", "go").await.id;
    let mut follow = world.follow(session).await;

    answer(&world, &mut follow, session, ApprovalAnswer::Allow).await;
    world.client.send_message(session, "again").await.unwrap();
    answer(&world, &mut follow, session, ApprovalAnswer::Deny).await;

    let answered: Vec<_> = follow
        .kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            EntryKind::ApprovalAnswered { answer, .. } => Some(*answer),
            EntryKind::ToolResult { is_error, .. } => Some(if *is_error {
                ApprovalAnswer::Deny
            } else {
                ApprovalAnswer::Allow
            }),
            _ => None,
        })
        .collect();
    assert_eq!(
        answered,
        [
            ApprovalAnswer::Allow,
            ApprovalAnswer::Allow,
            ApprovalAnswer::Deny,
            ApprovalAnswer::Deny
        ]
    );
    let unknown = world
        .client
        .answer_approval(session, "perm-none", ApprovalAnswer::Allow)
        .await;
    assert!(
        matches!(
            unknown,
            Err(ClientError::Daemon(Failure::UnknownPrompt { ref request })) if request == "perm-none"
        ),
        "{unknown:?}"
    );
    assert_eq!(follow.view.detail.approvals, []);
    world.shutdown().await;
}

/// How many tool calls among `entries` ran.
fn results(entries: &[ensemblr_core::timeline::TimelineEntry]) -> usize {
    entries
        .iter()
        .filter(|entry| {
            matches!(
                entry.kind,
                EntryKind::ToolResult {
                    is_error: false,
                    ..
                }
            )
        })
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_allow_after_plan_mode_went_on_is_refused() {
    let world = World::new(fake(50.0), None).await;
    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let session = world.open("ask-edit-inside", "go").await.id;
    let mut follow = world.follow(session).await;
    follow.until(|view| !view.detail.approvals.is_empty()).await;

    world
        .client
        .set_session_modes(session, ModeChange::Plan(true))
        .await
        .unwrap();
    answer(
        &world,
        &mut follow,
        session,
        ApprovalAnswer::AllowForSession,
    )
    .await;

    let refused = follow
        .kinds()
        .into_iter()
        .any(|kind| matches!(kind, EntryKind::ToolRefused { .. }));
    assert!(refused, "{:#?}", follow.view.entries);
    assert_eq!(results(&follow.view.entries), 0, "the write didn't run");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn allowing_for_the_session_outlives_a_restart() {
    let mut world = World::new(fake(50.0), None).await;
    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let session = world.open("ask-bash", "go").await.id;
    let mut follow = world.follow(session).await;
    answer(
        &world,
        &mut follow,
        session,
        ApprovalAnswer::AllowForSession,
    )
    .await;

    world.client.send_message(session, "again").await.unwrap();
    follow.until(|view| results(&view.entries) == 2).await;
    follow.until_idle().await;
    world.restart(None).await;
    let mut follow = world.follow(session).await;
    world
        .client
        .send_message(session, "once more")
        .await
        .unwrap();
    follow.until(|view| results(&view.entries) == 1).await;

    let asked = world
        .stored(session)
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::ApprovalRequested { .. }))
        .count();
    assert_eq!(asked, 1, "only the first call asked");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mode_change_reaches_the_workspace_and_its_sessions_detail() {
    let world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;
    assert_eq!(follow.view.detail.mode, PermissionMode::WorkspaceTrusted);

    let changed = world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ReadOnly))
        .await
        .unwrap();
    follow
        .until(|view| view.detail.mode == PermissionMode::ReadOnly)
        .await;
    let back = world
        .client
        .set_permission_mode(world.workspace, None)
        .await
        .unwrap();

    assert_eq!(changed.summary.permission_mode, PermissionMode::ReadOnly);
    assert_eq!(
        back.summary.permission_mode,
        PermissionMode::WorkspaceTrusted
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switch_to_read_only_mid_turn_refuses_the_turns_next_write() {
    // At rate 1 the script's 2 s pause is 2 s of real time: room for the
    // switch below to land before the Edit is judged, on a busy machine too.
    let world = World::new(fake(1.0), None).await;
    let session = world.open("edit-later", "go").await.id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.state == SessionState::Running)
        .await;

    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ReadOnly))
        .await
        .unwrap();
    follow.until_idle().await;

    // The hook judges with the live mode, not the one the turn started in.
    assert!(
        follow
            .kinds()
            .into_iter()
            .any(|kind| matches!(kind, EntryKind::ToolRefused { .. })),
        "{:#?}",
        follow.view.entries
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn config_json_sets_the_mode_a_workspace_without_its_own_runs_in() {
    let config = r#"{ "security": { "permissionMode": "read-only" } }"#;
    let world = World::new(fake(50.0), Some(config)).await;

    let outcome = outcome(&world, "ask-bash").await;

    assert_eq!(outcome, Outcome::Refused);
    let summaries = world.client.list_workspaces(None, false).await.unwrap();
    assert_eq!(summaries[0].permission_mode, PermissionMode::ReadOnly);
    world.shutdown().await;
}

/// A `World` whose Workspace is in `mode`, its daemon's settings changed by
/// `tweak`.
async fn skill_world(mode: PermissionMode, tweak: fn(&mut Config)) -> World {
    let world = World::tweaked(fake(50.0), None, tweak).await;
    world
        .client
        .set_permission_mode(world.workspace, Some(mode))
        .await
        .unwrap();
    world
}

/// Every block of text `follow`'s Session wrote: what its skill's text got.
fn said(follow: &Follow) -> Vec<String> {
    follow
        .kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            EntryKind::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The reasons `follow`'s Session recorded for refused calls.
fn refusals(follow: &Follow) -> Vec<RefuseReason> {
    follow
        .kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            EntryKind::ToolRefused { reason, .. } => Some(*reason),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_skills_command_asks_in_approval_required_whoever_loaded_it() {
    let world = skill_world(PermissionMode::ApprovalRequired, |_| {}).await;
    let session = world.open("skill-command", "/probe").await.id;
    let mut follow = world.follow(session).await;

    follow.until(|view| !view.detail.approvals.is_empty()).await;
    let card = follow.view.detail.approvals[0].clone();
    assert_eq!(card.tool, "Bash");
    assert_eq!(card.input["command"], "touch proof");
    answer(&world, &mut follow, session, ApprovalAnswer::Allow).await;
    world.client.send_message(session, "/probe").await.unwrap();
    answer(&world, &mut follow, session, ApprovalAnswer::Deny).await;

    let said = said(&follow);
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[0], "ran touch proof");
    assert!(said[1].starts_with("not run:"), "{said:?}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_skills_command_runs_unasked_in_a_trusted_workspace() {
    let world = skill_world(PermissionMode::WorkspaceTrusted, |_| {}).await;
    let session = world.open("skill-command", "/probe").await.id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;

    assert_eq!(said(&follow), ["ran touch proof"]);
    assert!(
        !follow
            .kinds()
            .into_iter()
            .any(|kind| matches!(kind, EntryKind::ApprovalRequested { .. }))
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_skills_command_is_refused_in_read_only() {
    let world = skill_world(PermissionMode::ReadOnly, |_| {}).await;
    let session = world.open("skill-command", "/probe").await.id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;

    assert_eq!(refusals(&follow), [RefuseReason::ReadOnly]);
    assert!(
        said(&follow)
            .iter()
            .all(|text| text.starts_with("not run:")),
        "{:?}",
        said(&follow)
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unanswered_skill_command_is_refused_at_the_hooks_deadline() {
    let world = skill_world(PermissionMode::ApprovalRequired, |config| {
        config.tool_gate_hold = Duration::from_millis(300);
    })
    .await;
    let session = world.open("skill-command", "/probe").await.id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;

    assert!(follow.view.detail.approvals.is_empty(), "the card stayed");
    assert_eq!(refusals(&follow), [RefuseReason::Unanswered]);
    assert!(
        said(&follow)
            .iter()
            .all(|text| text.starts_with("not run:")),
        "{:?}",
        said(&follow)
    );
    world.shutdown().await;
}
