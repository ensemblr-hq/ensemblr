use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::Path;
use std::time::Duration;

use ensemblr_harness::{
    Backend, Background, BranchPoint, ContentBlock, Delta, Event, GoalCapability, GoalChange,
    GoalStatus, PartialMessage, PermissionDecision, PermissionRequestId, Session, SessionError,
    SessionStart, SpawnSettings, StartError, StreamEvent,
};
use tokio::time::{Instant, timeout};

use super::FakeSession;
use crate::stamp::{monotonic_nanos, stamps};
use crate::{FakeBackend, FakeCall, FakeConfig, FakeJournal, Script, session_not_found};

const PROSE: &str = "{\"step\":\"thinking\",\"tokens\":12}\n\
                     {\"step\":\"text\",\"tokens\":40}\n\
                     {\"step\":\"tool\",\"name\":\"Read\",\"input\":{\"file_path\":\"src/lib.rs\"},\"result\":{\"lines\":3}}\n\
                     {\"step\":\"text\",\"tokens\":20}";

const ASKS: &str = "{\"step\":\"text\",\"literal\":\"Let me clean.\"}\n\
                    {\"step\":\"tool\",\"name\":\"Bash\",\"input\":{\"command\":\"cargo clean\"},\"result\":\"\",\
                     \"permission\":{\"wait_ms\":3000,\"on_timeout\":\"allow\"}}\n\
                    {\"step\":\"text\",\"literal\":\"Clean.\"}";

const TWO_TURNS: &str = "{\"step\":\"text\",\"literal\":\"One.\"}\n{\"step\":\"end\"}\n\
                         {\"step\":\"text\",\"literal\":\"Two.\"}";

fn backend(script: &str, change: impl FnOnce(&mut FakeConfig)) -> FakeBackend {
    let script = Script::parse(Path::new("t.jsonl"), script).unwrap();
    let mut config = FakeConfig::new(BTreeMap::from([("t".to_owned(), script)]));
    change(&mut config);
    FakeBackend::new(config)
}

/// The session `backend` starts as `start` says, with [`settings`].
async fn start(backend: &FakeBackend, start: SessionStart) -> FakeSession {
    backend.start(&settings(), start).await.unwrap()
}

async fn session(script: &str) -> FakeSession {
    start(&backend(script, |_| {}), SessionStart::new_session()).await
}

/// Events up to the first `stop` says to stop at, that one included.
async fn until(session: &mut FakeSession, stop: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut events = Vec::new();
    while let Some(event) = session.next_event().await {
        let done = stop(&event);
        events.push(event);
        if done {
            return events;
        }
    }
    panic!("the session ended after {events:#?}");
}

async fn until_result(session: &mut FakeSession) -> Vec<Event> {
    until(session, |event| matches!(event, Event::Result(_))).await
}

/// Whether the session has nothing to say for an hour.
async fn stays_quiet(session: &mut FakeSession) -> bool {
    timeout(Duration::from_secs(3600), session.next_event())
        .await
        .is_err()
}

fn is_text_delta(event: &Event) -> bool {
    matches!(
        event,
        Event::Partial(PartialMessage {
            event: StreamEvent::ContentBlockDelta {
                delta: Delta::Text { .. },
                ..
            },
            ..
        })
    )
}

fn replayed(event: &Event) -> Option<&str> {
    match event {
        Event::User(user) if user.is_replay() => match &user.message.content[0] {
            ContentBlock::Text { text, .. } => Some(text),
            _ => None,
        },
        _ => None,
    }
}

/// The text of each complete text block.
fn said(events: &[Event]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Assistant(assistant) => match &assistant.message.content[0] {
                ContentBlock::Text { text, .. } => Some(text.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The benchmark turn reports a goal and the full lifecycle of one shell task.
#[tokio::test(start_paused = true)]
async fn benchmark_turn_reports_goal_and_background_lifecycle() {
    let script = include_str!("../../../../apps/ensemblr/bench/scripts/mix-a.jsonl");
    let mut session = session(script.split_once('\n').unwrap().1).await;
    session.send_user_message("Run the tests").await.unwrap();
    let events = until_result(&mut session).await;
    let activity: Vec<_> = events
        .iter()
        .filter(|event| matches!(event, Event::Goal(_) | Event::Background(_)))
        .filter(|event| match event {
            Event::Background(Background::Started(task)) => task.id == "bench-tests",
            Event::Background(Background::Ended(task)) => task.id == "bench-tests",
            _ => true,
        })
        .collect();
    assert!(matches!(
        activity.as_slice(),
        [
            Event::Goal(Some(goal)),
            Event::Background(Background::Started(started)),
            Event::Background(Background::Progress { id, summary: Some(summary), .. }),
            Event::Background(Background::Progress { id: latest_id, summary: Some(latest), .. }),
            Event::Background(Background::Ended(ended)),
            Event::Goal(None),
        ] if goal.objective == "Run the parser tests"
            && started.kind == "shell"
            && id == &started.id
            && summary == "Parser tests running"
            && latest_id == id
            && latest == "Parser test binaries ready"
            && ended.id == started.id
    ));
}

/// Native changes confirm their result through the same event stream as scripted goals.
#[tokio::test(start_paused = true)]
async fn native_goal_changes_emit_confirmations() {
    let backend = backend(PROSE, |config| config.goal = GoalCapability::Native);
    let mut session = start(&backend, SessionStart::new_session()).await;
    assert_eq!(session.capabilities().goal, GoalCapability::Native);
    session
        .change_goal(GoalChange::Set {
            objective: "Run the tests".to_owned(),
            token_budget: Some(500),
        })
        .await
        .unwrap();
    assert!(
        matches!(session.next_event().await, Some(Event::Goal(Some(goal)))
        if goal.status == GoalStatus::Active && goal.token_budget == Some(500))
    );
    session.change_goal(GoalChange::Pause).await.unwrap();
    assert!(
        matches!(session.next_event().await, Some(Event::Goal(Some(goal)))
        if goal.status == GoalStatus::Paused && goal.objective == "Run the tests")
    );
    session.change_goal(GoalChange::Resume).await.unwrap();
    assert!(
        matches!(session.next_event().await, Some(Event::Goal(Some(goal)))
        if goal.status == GoalStatus::Active)
    );
    session.change_goal(GoalChange::Clear).await.unwrap();
    assert_eq!(session.next_event().await, Some(Event::Goal(None)));
}

#[tokio::test(start_paused = true)]
async fn dropping_next_event_mid_wait_loses_nothing() {
    let id = SessionStart::new_session();
    let mut dropped = start(&backend(PROSE, |_| {}), id).await;
    let mut whole = start(&backend(PROSE, |_| {}), id).await;

    dropped.send_user_message("go").await.unwrap();
    let mut events = Vec::new();
    let mut cancelled = 0;
    while !matches!(events.last(), Some(Event::Result(_))) {
        match timeout(Duration::from_millis(3), dropped.next_event()).await {
            Ok(event) => events.push(event.unwrap()),
            Err(_) => cancelled += 1,
        }
    }
    whole.send_user_message("go").await.unwrap();
    let expected = until_result(&mut whole).await;

    assert!(cancelled > 100, "{cancelled}");
    assert_eq!(events, expected);
}

#[tokio::test(start_paused = true)]
async fn the_schedule_holds_whoever_reads_late() {
    let mut session = session(PROSE).await;
    let started = Instant::now();
    session.send_user_message("go").await.unwrap();
    let on_time = until_result(&mut session).await;
    let took = started.elapsed();

    session.send_user_message("go").await.unwrap();
    tokio::time::sleep(Duration::from_secs(60)).await;
    let late_start = Instant::now();
    let late = until_result(&mut session).await;

    assert!(took > Duration::from_secs(1), "{took:?}");
    assert_eq!(
        late_start.elapsed(),
        Duration::ZERO,
        "overdue events come at once"
    );
    assert_eq!(late.len(), on_time.len());
}

#[tokio::test(start_paused = true)]
async fn an_idle_session_waits_for_a_message() {
    let mut session = session(TWO_TURNS).await;

    assert!(stays_quiet(&mut session).await);
    session.send_user_message("go").await.unwrap();
    let turn = until_result(&mut session).await;
    assert_eq!(replayed(&turn[0]), Some("go"));
    assert!(matches!(&turn[1], Event::Init(init) if init.cwd == "/w" && init.model == "t"));
    assert!(stays_quiet(&mut session).await);
}

#[tokio::test(start_paused = true)]
async fn a_message_sent_mid_turn_waits_and_joins_the_next() {
    let mut session = session(PROSE).await;
    session.send_user_message("one").await.unwrap();
    until(&mut session, is_text_delta).await;

    session.send_user_message("two").await.unwrap();
    session.send_user_message("three").await.unwrap();
    let first = until_result(&mut session).await;
    let next = session.next_event().await.unwrap();

    assert!(first.iter().all(|event| replayed(event).is_none()));
    assert_eq!(replayed(&next), Some("two\nthree"));
    until_result(&mut session).await;
    assert!(stays_quiet(&mut session).await);
}

#[tokio::test(start_paused = true)]
async fn an_interrupt_ends_the_turn_and_starts_what_waited() {
    let mut session = session(PROSE).await;
    session.interrupt().await.unwrap();
    assert!(stays_quiet(&mut session).await, "nothing to interrupt");
    session.send_user_message("go").await.unwrap();
    until(&mut session, is_text_delta).await;
    session.send_user_message("more").await.unwrap();

    session.interrupt().await.unwrap();
    let ended = session.next_event().await.unwrap();
    let next = session.next_event().await.unwrap();

    let Event::Result(result) = ended else {
        panic!("the turn ends at once: {ended:?}");
    };
    assert!(result.is_error);
    assert_eq!(replayed(&next), Some("more"));
}

/// A session whose turn waits on `perm-1`, and when it asked.
async fn asked() -> (FakeSession, Instant) {
    let mut session = session(ASKS).await;
    session.send_user_message("go").await.unwrap();
    until(&mut session, |event| {
        matches!(event, Event::PermissionRequest(request) if request.id.as_str() == "perm-1")
    })
    .await;
    (session, Instant::now())
}

/// The next tool result: its text and whether it failed.
async fn tool_result(session: &mut FakeSession) -> (Vec<Event>, ContentBlock) {
    let events = until(session, |event| matches!(event, Event::User(_))).await;
    let Some(Event::User(user)) = events.last() else {
        panic!("a tool result");
    };
    let result = user.message.content[0].clone();
    (events, result)
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_request_is_withdrawn_and_the_call_runs() {
    let (mut session, asked) = asked().await;

    let withdrawn = session.next_event().await.unwrap();
    let waited = asked.elapsed();
    let (_, result) = tool_result(&mut session).await;

    assert_eq!(
        withdrawn,
        Event::PermissionCancelled(PermissionRequestId::new("perm-1".to_owned()))
    );
    assert_eq!(waited, Duration::from_secs(3));
    assert!(matches!(
        result,
        ContentBlock::ToolResult {
            is_error: false,
            ..
        }
    ));
    assert_eq!(said(&until_result(&mut session).await), ["Clean."]);
}

#[tokio::test(start_paused = true)]
async fn an_allowed_request_runs_the_call() {
    let (mut session, asked) = asked().await;
    let request = PermissionRequestId::new("perm-1".to_owned());

    session
        .answer_permission(&request, PermissionDecision::allow())
        .await
        .unwrap();
    let (events, result) = tool_result(&mut session).await;

    assert_eq!(events.len(), 1, "no withdrawal: {events:?}");
    assert!(asked.elapsed() < Duration::from_secs(3));
    assert!(matches!(
        result,
        ContentBlock::ToolResult {
            is_error: false,
            ..
        }
    ));
}

#[tokio::test(start_paused = true)]
async fn a_denied_request_refuses_the_call() {
    let (mut session, _) = asked().await;
    let request = PermissionRequestId::new("perm-1".to_owned());

    session
        .answer_permission(&request, PermissionDecision::deny("no"))
        .await
        .unwrap();
    let (events, result) = tool_result(&mut session).await;

    assert_eq!(events.len(), 1);
    assert_eq!(result.refused_tool(), Some("Bash"));
    let again = session
        .answer_permission(&request, PermissionDecision::allow())
        .await;
    assert!(matches!(again, Err(SessionError::UnknownPermissionRequest(id)) if id == request));
}

#[tokio::test(start_paused = true)]
async fn an_unknown_request_is_refused() {
    let (mut session, _) = asked().await;
    let other = PermissionRequestId::new("perm-9".to_owned());

    let answered = session
        .answer_permission(&other, PermissionDecision::allow())
        .await;

    assert!(matches!(answered, Err(SessionError::UnknownPermissionRequest(id)) if id == other));
    assert!(matches!(
        session.next_event().await,
        Some(Event::PermissionCancelled(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn a_crash_ends_the_session() {
    let mut session = session(
        "{\"step\":\"text\",\"literal\":\"Oops.\"}\n\
         {\"step\":\"crash\",\"code\":101,\"stderr\":\"thread 'main' panicked: fake crash\"}",
    )
    .await;
    session.send_user_message("go").await.unwrap();

    let mut events = Vec::new();
    while let Some(event) = session.next_event().await {
        events.push(event);
    }

    assert_eq!(said(&events), ["Oops."]);
    assert!(!events.iter().any(|event| matches!(event, Event::Result(_))));
    assert!(session.has_exited());
    assert!(session.next_event().await.is_none());
    assert!(matches!(
        session.send_user_message("again").await,
        Err(SessionError::Exited)
    ));
    let exit = session.stop().await.unwrap();
    assert_eq!(exit.code, Some(101));
    assert_eq!(exit.stderr, "thread 'main' panicked: fake crash");
}

#[tokio::test(start_paused = true)]
async fn a_session_that_did_not_crash_exits_cleanly() {
    let mut session = session(TWO_TURNS).await;

    assert_eq!(session.terminate().await.unwrap().code, Some(0));
}

#[tokio::test(start_paused = true)]
async fn the_turns_loop() {
    let mut session = session(TWO_TURNS).await;
    let mut turns = Vec::new();

    for _ in 0..3 {
        session.send_user_message("go").await.unwrap();
        turns.push(said(&until_result(&mut session).await).concat());
    }

    assert_eq!(turns, ["One.", "Two.", "One."]);
}

#[tokio::test(start_paused = true)]
async fn slow_mode_holds_one_lock_for_every_session() {
    let stall = Duration::from_millis(10);
    let slow = backend(TWO_TURNS, |config| config.stall = Some(stall));
    let mut first = start(&slow, SessionStart::new_session()).await;
    let mut second = start(&slow, SessionStart::new_session()).await;
    first.send_user_message("go").await.unwrap();
    second.send_user_message("go").await.unwrap();

    let before = Instant::now();
    let (one, two) = tokio::join!(first.next_event(), second.next_event());

    assert!(replayed(&one.unwrap()).is_some() && replayed(&two.unwrap()).is_some());
    assert_eq!(before.elapsed(), stall * 2, "one after the other");
}

#[tokio::test(start_paused = true)]
async fn stamps_count_from_the_turns_start_on_the_monotonic_clock() {
    let backend = backend(PROSE, |config| config.stamp_every = NonZeroU32::new(1));
    let mut session = start(&backend, SessionStart::new_session()).await;
    let before = monotonic_nanos();
    session.send_user_message("go").await.unwrap();

    let events = until_result(&mut session).await;

    let stamped: Vec<u64> = said(&events).iter().flat_map(|text| stamps(text)).collect();
    assert_eq!(stamped.len(), 60, "one per text delta");
    assert!(stamped[0] > before);
    assert!(stamped.windows(2).all(|pair| pair[0] < pair[1]));
}

/// Reads model, title and the connected control server from the fake Session.
#[tokio::test(start_paused = true)]
async fn the_model_and_the_title_come_from_the_script_and_the_message() {
    let mut session = session(TWO_TURNS).await;

    let title = session
        .request_title("Fix the parser so it reads every line")
        .unwrap()
        .await
        .unwrap();

    assert_eq!(title.as_deref(), Some("Fix the parser so it"));
    assert_eq!(session.options().models[0].value, "t");
    let servers = session.request_mcp_status().unwrap().await.unwrap();
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].name, "ensemblr");
}

fn settings() -> SpawnSettings {
    let mut settings = SpawnSettings::new("/w");
    settings.model = Some("t".to_owned());
    settings
}

/// The replays among `events`: what each says, and its branch point.
fn replays(events: &[Event]) -> Vec<(String, Option<String>)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::User(user) if user.is_replay() => Some((
                match &user.message.content[0] {
                    ContentBlock::Text { text, .. } => text.clone(),
                    other => panic!("{other:?}"),
                },
                user.branch_point().map(str::to_owned),
            )),
            _ => None,
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_fake_that_picks_ids_reports_its_own_and_resumes_by_it() {
    let journal = FakeJournal::default();
    let backend = backend(TWO_TURNS, |config| {
        config.picks_id = true;
        config.journal = Some(journal.clone());
    });
    let asked = SessionStart::new_session();

    let first = start(&backend, asked).await;
    let resumed = start(&backend, SessionStart::Resume(first.session_id())).await;

    assert_ne!(first.session_id(), asked.session_id());
    assert_eq!(resumed.session_id(), first.session_id());
    assert_eq!(
        journal.calls(),
        [
            FakeCall::Start(asked),
            FakeCall::Start(SessionStart::Resume(first.session_id()))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn with_a_journal_a_resume_of_a_session_never_started_is_not_found() {
    let journal = FakeJournal::default();
    let with = backend(TWO_TURNS, |config| config.journal = Some(journal.clone()));
    let without = backend(TWO_TURNS, |_| {});
    let unknown = SessionStart::Resume(SessionStart::new_session().session_id());

    let refused = with.start(&settings(), unknown).await.unwrap_err();
    let resumed = without.start(&settings(), unknown).await;

    assert!(session_not_found(&refused), "{refused:?}");
    assert!(!session_not_found(&StartError::NotLoggedIn));
    assert!(resumed.is_ok());
    assert_eq!(journal.calls(), [FakeCall::Start(unknown)]);
}

#[tokio::test(start_paused = true)]
async fn a_fake_without_branches_refuses_one() {
    let backend = backend(TWO_TURNS, |_| {});
    let from = start(&backend, SessionStart::new_session()).await;

    let branched = backend
        .branch(
            &settings(),
            from.session_id(),
            BranchPoint("p".to_owned()),
            SessionStart::new_session().session_id(),
        )
        .await;

    assert!(matches!(branched, Err(StartError::BranchUnsupported)));
}

#[tokio::test(start_paused = true)]
async fn a_fake_that_branches_names_a_point_on_each_later_prompt_and_branches_there() {
    let journal = FakeJournal::default();
    let backend = backend(TWO_TURNS, |config| {
        config.branches = true;
        config.journal = Some(journal.clone());
    });
    let mut session = start(&backend, SessionStart::new_session()).await;
    let from = session.session_id();

    session.send_user_message("one").await.unwrap();
    let mut events = until_result(&mut session).await;
    session.send_user_message("two").await.unwrap();
    events.extend(until_result(&mut session).await);
    let seen = replays(&events);
    let point = seen[1].1.clone().unwrap();
    let new = SessionStart::new_session().session_id();
    let mut branch = backend
        .branch(&settings(), from, BranchPoint(point.clone()), new)
        .await
        .unwrap();
    branch.send_user_message("three").await.unwrap();
    let branched = replays(&until_result(&mut branch).await);

    assert_eq!(seen[0], ("one".to_owned(), None));
    assert_eq!(seen[1].0, "two");
    assert_eq!(branch.session_id(), new);
    assert!(branched[0].1.is_some(), "{branched:?}");
    assert_eq!(
        journal.calls()[..4],
        [
            FakeCall::Start(SessionStart::New(from)),
            FakeCall::Send {
                session: from,
                text: "one".to_owned()
            },
            FakeCall::Send {
                session: from,
                text: "two".to_owned()
            },
            FakeCall::Branch {
                from,
                at: point,
                new
            },
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_steer_joins_the_turn_that_runs_or_starts_one() {
    let journal = FakeJournal::default();
    let backend = backend(PROSE, |config| config.journal = Some(journal.clone()));
    let mut session = start(&backend, SessionStart::new_session()).await;
    let id = session.session_id();

    session.steer("first").await.unwrap();
    let mut events = until(&mut session, |event| matches!(event, Event::Init(_))).await;
    session.steer("also this").await.unwrap();
    events.extend(until_result(&mut session).await);

    assert_eq!(
        replays(&events),
        [("first".to_owned(), None), ("also this".to_owned(), None)]
    );
    let results = events
        .iter()
        .filter(|event| matches!(event, Event::Result(_)))
        .count();
    assert_eq!(results, 1, "one turn took both");
    assert_eq!(
        journal.calls()[1..],
        [
            FakeCall::Steer {
                session: id,
                text: "first".to_owned()
            },
            FakeCall::Steer {
                session: id,
                text: "also this".to_owned()
            },
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_fake_that_cant_steer_refuses_one_while_a_turn_runs() {
    let backend = backend(PROSE, |config| config.steers = false);
    let mut session = start(&backend, SessionStart::new_session()).await;

    session.send_user_message("go").await.unwrap();
    until(&mut session, |event| matches!(event, Event::Init(_))).await;
    let refused = session.steer("now").await;
    until_result(&mut session).await;
    let idle = session.steer("later").await;

    assert!(
        matches!(refused, Err(SessionError::Refused(_))),
        "{refused:?}"
    );
    assert!(idle.is_ok());
}
