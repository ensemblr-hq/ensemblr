//! User activity requests on the daemon's actual Session actor.

use ensemblr_core::SessionId;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::timeline::{BackgroundPhase, EntryKind};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal, Script};
use ensemblr_harness::{BackgroundKind, BackgroundOutcome, GoalCapability, GoalChange, GoalStatus};
use ensemblr_protocol::{AgentFailure, Failure, Request, Response, SessionState};

use super::{PATIENCE, Path, World, ops, sleep, timeout, world_with_fake};
use crate::hub::sessions::SessionFeed;
use crate::sessions;

const OBJECTIVE: &str = "Finish the rollout";

/// Starts the test daemon with a chosen goal capability and activity script.
async fn fixture(capability: GoalCapability, steps: &str) -> (World, FakeJournal) {
    let full = format!("{{\"step\":\"script\",\"name\":\"activity\",\"version\":1}}\n{steps}");
    let script = Script::parse(Path::new("activity.jsonl"), &full).unwrap();
    let journal = FakeJournal::default();
    let fake = FakeConfig {
        goal: capability,
        journal: Some(journal.clone()),
        ..FakeConfig::new([("activity".to_owned(), script)].into())
    };
    (world_with_fake(fake).await, journal)
}

/// Waits for an actor change, observed through its Session feed.
async fn wait_for(world: &World, id: SessionId, ready: impl Fn(&SessionFeed) -> bool) {
    let feed = world.shared.live.hub.session(id).unwrap();
    timeout(PATIENCE, async {
        while !ready(&feed) {
            sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

/// Sends a goal mutation as the protocol client would.
async fn goal(world: &World, session: SessionId, change: GoalChange) -> Result<Response, Failure> {
    ops::handle(&world.shared, Request::ChangeGoal { session, change }).await
}

/// A native goal reports its confirmed state. Pending plan review blocks
/// agent work while AFK still permits user pause and clear.
#[tokio::test]
async fn native_goal_mutations_respect_pending_plan_review() {
    let (world, journal) = fixture(
        GoalCapability::Native,
        r#"{"step":"text","literal":"Ready."}"#,
    )
    .await;
    let modes = SessionModes {
        plan: true,
        afk: true,
    };
    let id = world
        .root("fake/activity", Some(modes), Some("Prepare"))
        .await;
    wait_for(&world, id, |feed| {
        feed.summary().state == SessionState::Idle
    })
    .await;

    let set = GoalChange::Set {
        objective: OBJECTIVE.to_owned(),
        token_budget: Some(1000),
    };
    assert!(matches!(
        goal(&world, id, set.clone()).await,
        Ok(Response::Done)
    ));
    wait_for(&world, id, |feed| {
        feed.detail()
            .activity
            .goal
            .is_some_and(|goal| goal.token_budget == Some(1000))
    })
    .await;

    crate::plans::submit(&world.shared, id, "plan", None, "# Prepare the rollout")
        .await
        .unwrap();
    assert!(matches!(
        goal(&world, id, GoalChange::Pause).await,
        Ok(Response::Done)
    ));
    wait_for(&world, id, |feed| {
        feed.summary().activity.goal == Some(GoalStatus::Paused)
    })
    .await;
    for action in [set, GoalChange::Resume] {
        assert!(
            matches!(goal(&world, id, action).await, Err(Failure::Agent(AgentFailure::PlanReviewPending { session })) if session == id)
        );
    }
    assert!(matches!(
        sessions::send_agent(
            &world.shared,
            id,
            Message::text("/goal clear"),
            SendHow::Steer,
            None
        )
        .await,
        Err(Failure::Unsupported)
    ));
    assert!(matches!(
        goal(&world, id, GoalChange::Clear).await,
        Ok(Response::Done)
    ));
    wait_for(&world, id, |feed| feed.detail().activity.goal.is_none()).await;
    assert_eq!(
        journal
            .calls()
            .iter()
            .filter(|call| matches!(call, FakeCall::Send { .. }))
            .count(),
        1
    );
}

/// A slash clear interrupts the current turn then runs before the
/// existing queue, even when the Harness never confirms its goal.
#[tokio::test]
async fn slash_goal_clear_interrupts_and_precedes_queued_prompts() {
    let steps = r#"{"step":"text","literal":"Ready."}
{"step":"end"}
{"step":"text","literal":"Goal command accepted."}
{"step":"pause","ms":60000}
{"step":"text","literal":"The original turn waited instead of stopping."}
{"step":"end"}
{"step":"text","literal":"Goal clear accepted."}
{"step":"end"}
{"step":"text","literal":"Follow-up finished."}"#;
    let (world, journal) = fixture(GoalCapability::SlashCommand, steps).await;
    let id = world.root("fake/activity", None, Some("Prepare")).await;
    wait_for(&world, id, |feed| {
        feed.summary().state == SessionState::Idle
    })
    .await;
    assert!(matches!(
        goal(
            &world,
            id,
            GoalChange::Set {
                objective: OBJECTIVE.into(),
                token_budget: None
            }
        )
        .await,
        Ok(Response::Done)
    ));
    wait_for(&world, id, |feed| {
        feed.summary().last_line == "Goal command accepted."
    })
    .await;
    let sent = ops::handle(
        &world.shared,
        Request::SendMessage {
            session: id,
            message: Message::text("Follow up"),
            how: SendHow::Queue,
            prompt_id: None,
        },
    )
    .await;
    assert!(matches!(
        sent,
        Ok(Response::Sent {
            disposition: Disposition::Queue
        })
    ));
    assert!(matches!(
        goal(&world, id, GoalChange::Clear).await,
        Ok(Response::Done)
    ));
    wait_for(&world, id, |feed| {
        feed.summary().last_line == "Follow-up finished."
    })
    .await;

    let texts: Vec<_> = journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 4);
    assert_eq!(texts[1], "/goal Finish the rollout");
    assert_eq!(texts[2], "/goal clear");
    assert!(texts[3].ends_with("Follow up"));
    let feed = world.shared.live.hub.session(id).unwrap();
    assert!(feed.detail().activity.goal.is_none());
}

/// An idle Session still holds the Machine awake until its background
/// shell ends, and shell lifecycle entries stay in the timeline.
#[tokio::test]
async fn background_work_keeps_an_idle_afk_session_awake() {
    let steps = r#"{"step":"background_start","id":"job","kind":"shell","description":"Compile"}
{"step":"end"}
{"step":"background_end","id":"job","outcome":"completed","summary":"Built"}"#;
    let (world, _) = fixture(GoalCapability::None, steps).await;
    let modes = SessionModes {
        plan: false,
        afk: true,
    };
    let id = world
        .root("fake/activity", Some(modes), Some("Start"))
        .await;
    wait_for(&world, id, |feed| {
        feed.summary().state == SessionState::Idle && feed.summary().activity.background == 1
    })
    .await;
    assert!(world.shared.agent.modes.inhibits(false));

    ops::handle(
        &world.shared,
        Request::SendMessage {
            session: id,
            message: Message::text("Finish"),
            how: SendHow::Auto,
            prompt_id: None,
        },
    )
    .await
    .unwrap();
    wait_for(&world, id, |feed| {
        feed.summary().state == SessionState::Idle && feed.summary().activity.background == 0
    })
    .await;
    assert!(!world.shared.agent.modes.inhibits(false));
    let feed = world.shared.live.hub.session(id).unwrap();
    let (_, view) = feed.watch(crate::hub::tests::subscriber(1, 1, 8).0);
    assert!(view.entries.iter().any(|entry| matches!(
        &entry.kind,
        EntryKind::Background {
            kind: BackgroundKind::Shell,
            phase: BackgroundPhase::Ended {
                outcome: BackgroundOutcome::Completed,
                ..
            },
            ..
        }
    )));
}
