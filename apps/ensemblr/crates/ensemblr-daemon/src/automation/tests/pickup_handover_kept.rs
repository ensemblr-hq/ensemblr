//! What keeps a pickup's Workspace or holds the next block back once the
//! hand-over's own checks have run (ADR 0283).

use std::sync::Arc;

use ensemblr_core::message::Message;
use ensemblr_core::review::ReviewEvent;
use ensemblr_core::review::pr::PrRef;
use ensemblr_core::terminal::Input;
use ensemblr_core::{BranchName, SessionId, WorkspaceId};
use ensemblr_protocol::{
    ARCHIVE_CHECK_REASON, NewSession, PickedUp, Request, Response, StartTerminal, TerminalOp,
    TerminalRequest, TerminalResponse,
};
use tokio::time::Instant;

use super::fixture::{Fixture, MINUTE, T0};
use super::pickup::{labelled, pause_at, picking_with, playing};
use super::pickup_handover::{
    Handed, TWO, default_to_the_script, handed_over, labels_exist, picking_the_script, pin,
    report_of, run_to_end, show, triaged, turn_over,
};
use crate::PATIENCE;
use crate::config::Config;
use crate::control::ops::conversation;
use crate::ops;
use crate::terminals;
use crate::workspaces;
use crate::workspaces::pause::PauseAt;

/// [`TWO`] with one place for each block, so each keeps a spare issue.
const ONE_EACH: &str = "[automations.build]\nevery = \"15m\"\nissues = \"Build\"\nprompt = \"/build\"\nmax_active = 1\n\n\
     [automations.triage]\nevery = \"15m\"\nissues = \"Todo\"\nprompt = \"/triage\"\nmax_active = 1\n";

/// A script whose turn fails.
const FAILS: &str = "{\"step\":\"failure\",\"kind\":\"invalid_request\"}\n{\"step\":\"end\"}\n";

/// Makes the fake `gh` hold `issues`, each a number and its one label.
pub(super) fn offered(fixture: &Fixture, issues: &[(u64, &str)]) {
    let rows: Vec<_> = issues
        .iter()
        .map(|(number, label)| {
            serde_json::json!({
                "number": number,
                "title": "One",
                "url": format!("https://github.com/o/r/issues/{number}"),
                "labels": [{"name": label}],
                "updatedAt": format!("2026-10-20T10:00:{number:02}Z"),
                "author": {"login": "octocat"},
            })
        })
        .collect();
    std::fs::write(
        fixture.temp.path().join("gh/issues-o-r.json"),
        serde_json::Value::Array(rows).to_string(),
    )
    .unwrap();
    for (number, label) in issues {
        labelled(fixture, *number, &[label]);
    }
    labels_exist(fixture);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_session_brings_no_block_forward_and_the_interval_still_hands_on() {
    let fixture = picking_with(ONE_EACH, |config| {
        default_to_the_script(&config);
        Config {
            fake: Some(playing(FAILS)),
            ..config
        }
    })
    .await;
    fixture.enable_declared("build").await;
    fixture.enable_declared("triage").await;
    offered(
        &fixture,
        &[(1, "Todo"), (2, "Todo"), (3, "Build"), (4, "Build")],
    );
    for block in ["build", "triage"] {
        let report = run_to_end(&fixture, block).await;
        turn_over(&fixture, report.started[0].session).await;
        fixture.at(T0 + MINUTE);
    }

    for minute in 2..5 {
        fixture.tick(T0 + minute * MINUTE).await;
    }

    assert_eq!((fixture.runs("build"), fixture.runs("triage")), (1, 1));
    offered(&fixture, &[(1, "Build")]);
    fixture.tick(T0 + 15 * MINUTE).await;
    let report = report_of(&fixture, "build").await;
    assert_eq!(report.started.len(), 1, "{report:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_ended_after_the_tick_brings_nothing_forward() {
    let (fixture, _, _) = triaged().await;

    fixture.tick(T0 + MINUTE / 2).await;

    assert_eq!(fixture.runs("build"), 1);
    fixture.tick(T0 + 2 * MINUTE).await;
    fixture.wait_ended("build").await;
    assert_eq!(fixture.runs("build"), 2);
}

/// Opens a chat in `workspace`, as the app does, under `id`.
pub(super) fn chat(workspace: WorkspaceId, id: SessionId, prompt: Option<Message>) -> Request {
    Request::StartSession(NewSession {
        workspace,
        id: Some(id),
        model: None,
        thinking: None,
        prompt,
        prompt_id: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    })
}

/// A Session id of the test's own.
pub(super) fn own_session() -> SessionId {
    SessionId::from_uuid(uuid::Uuid::now_v7())
}

/// Ticks `handed` and runs `act` once the archive passed its slow checks.
async fn during_the_last_checks(handed: &Handed, act: impl AsyncFnOnce()) {
    let paused = pause_at(&handed.fixture, PauseAt::BeforeLastLook);
    let shared = Arc::clone(&handed.fixture.shared);
    let tick = tokio::spawn(async move {
        crate::automation::engine::tick_once(&shared, Handed::NOW).await;
    });
    paused.reached.notified().await;
    act().await;
    paused.resume.notify_one();
    tick.await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_opened_during_the_last_checks_stays() {
    let handed = handed_over().await;

    during_the_last_checks(&handed, async || show(&handed.fixture, Some(handed.triage))).await;

    assert!(handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_pinned_during_the_last_checks_stays() {
    let handed = handed_over().await;

    during_the_last_checks(&handed, async || pin(&handed, true).await).await;

    assert!(handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_recorded_during_the_last_checks_keeps_the_workspace() {
    let handed = handed_over().await;
    let recording = pause_at(&handed.fixture, PauseAt::BeforeSession);
    let shared = Arc::clone(&handed.fixture.shared);
    let request = chat(handed.triage, own_session(), None);
    let opening = tokio::spawn(async move { ops::handle(&shared, request).await });
    recording.reached.notified().await;

    during_the_last_checks(&handed, async || {
        recording.resume.notify_one();
        opening.await.unwrap().unwrap();
    })
    .await;

    assert!(handed.live(handed.triage));
}

/// Gives the triage Session of `handed` a sub-agent that got its brief and is
/// done.
async fn sub_agent(handed: &Handed) -> SessionId {
    sub_agent_of(&handed.fixture, handed.triage, handed.session).await
}

/// A sub-agent of `root` in `workspace` whose brief's turn is over.
async fn sub_agent_of(fixture: &Fixture, workspace: WorkspaceId, root: SessionId) -> SessionId {
    let shared = &fixture.shared;
    let id = own_session();
    let brief = Some(Message::text("Read the parser"));
    ops::handle(shared, chat(workspace, id, brief))
        .await
        .unwrap();
    turn_over(fixture, id).await;
    workspaces::change(shared, workspace, |entry| {
        entry.workspace.sessions.get_mut(&id).unwrap().lineage.root = Some(root);
    });
    id
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sub_agent_with_its_brief_alone_lets_the_workspace_go() {
    let handed = handed_over().await;
    sub_agent(&handed).await;
    handed.fixture.at(Handed::NOW);
    run_to_end(&handed.fixture, "triage").await;

    handed.fixture.tick(Handed::NOW + 1_000).await;

    assert!(!handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_follow_up_to_a_sub_agent_keeps_the_workspace() {
    let handed = handed_over().await;
    let leaf = sub_agent(&handed).await;
    let follow_up = Request::SendMessage {
        session: leaf,
        message: Message::text("And the lexer"),
        how: ensemblr_core::followup::SendHow::Auto,
        prompt_id: None,
    };
    ops::handle(&handed.fixture.shared, follow_up)
        .await
        .unwrap();
    turn_over(&handed.fixture, leaf).await;

    handed.fixture.tick(Handed::NOW).await;

    assert!(handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
/// An archive failure is attempted once even after prompt completion checks.
async fn an_archive_that_failed_is_not_tried_again() {
    let settings = format!("{TWO}\n[scripts]\narchive = \"echo ran >> ../archive-runs\"\n");
    let fixture = picking_the_script(&settings).await;
    fixture.enable_declared("build").await;
    fixture.enable_declared("triage").await;
    offered(&fixture, &[(1, "Todo")]);
    run_to_end(&fixture, "build").await;
    fixture.at(T0 + MINUTE);
    let triage = run_to_end(&fixture, "triage").await.started[0].clone();
    turn_over(&fixture, triage.session).await;
    offered(&fixture, &[(1, "Build")]);
    fixture.tick(T0 + 2 * MINUTE).await;
    let build = report_of(&fixture, "build").await.started[0].clone();
    turn_over(&fixture, build.session).await;
    show(&fixture, Some(triage.workspace));
    fixture.tick(T0 + 3 * MINUTE).await;
    fixture.wait_ended("triage").await;
    let runs = fixture.shared.state.records().workspaces[&triage.workspace]
        .place
        .path
        .with_file_name("archive-runs");
    let kept = crate::root::places(&fixture.shared).archived_contexts();
    std::fs::write(kept, "in the way").unwrap();
    show(&fixture, None);

    fixture.tick(T0 + 4 * MINUTE).await;
    fixture.tick(T0 + 5 * MINUTE).await;

    assert_eq!(std::fs::read_to_string(runs).unwrap(), "ran\n");
}

/// Sends `request` about the terminals and returns the answer.
async fn terminal(handed: &Handed, request: TerminalRequest) -> TerminalResponse {
    let answer = terminals::handle(&handed.fixture.shared, request).await;
    match answer {
        Ok(Response::Terminal(answer)) => answer,
        Ok(Response::Done) => TerminalResponse::List {
            terminals: Vec::new(),
        },
        other => panic!("no terminal answer: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_just_typed_into_a_shell_keeps_the_workspace() {
    let handed = handed_over().await;
    let start = TerminalRequest::Start {
        workspace: handed.triage,
        start: StartTerminal::Shell,
        worktree: None,
    };
    let TerminalResponse::Started { info } = terminal(&handed, start).await else {
        panic!("no Shell");
    };
    let typed = |line: &str| TerminalRequest::Op {
        terminal: info.id,
        op: TerminalOp::Input {
            input: Input::Text(line.to_owned()),
        },
    };
    terminal(&handed, typed("printf 'ready-%s\\n' 42\r")).await;
    let deadline = Instant::now() + PATIENCE;
    loop {
        let read = TerminalRequest::Read {
            terminal: info.id,
            ansi: false,
            lines: 100,
        };
        let TerminalResponse::Text { text } = terminal(&handed, read).await else {
            panic!("no text");
        };
        if text.contains("ready-42") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the Shell never answered: {text}"
        );
        tokio::task::yield_now().await;
    }

    terminal(&handed, typed("read held\r")).await;
    handed.fixture.tick(Handed::NOW).await;

    assert!(handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_block_that_is_off_is_not_looked_at() {
    let handed = handed_over().await;
    handed.fixture.merge(&TWO.replace("/triage", "/sort"));
    handed.fixture.refresh().await;
    let paused = pause_at(&handed.fixture, PauseAt::BeforeArchive);
    let shared = Arc::clone(&handed.fixture.shared);

    tokio::select! {
        () = paused.reached.notified() => panic!("its Workspace was looked at"),
        () = crate::automation::engine::tick_once(&shared, Handed::NOW) => {}
    }

    assert!(handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_send_the_archive_waits_for_keeps_the_workspace() {
    let handed = handed_over().await;
    let sending = pause_at(&handed.fixture, PauseAt::AfterSendChecks);
    let shared = Arc::clone(&handed.fixture.shared);
    let session = handed.session;
    let sent = tokio::spawn(async move {
        let request = Request::SendMessage {
            session,
            message: Message::text("One more thing"),
            how: ensemblr_core::followup::SendHow::Auto,
            prompt_id: None,
        };
        ops::handle(&shared, request).await
    });
    sending.reached.notified().await;
    let settling = pause_at(&handed.fixture, PauseAt::Settling);
    let shared = Arc::clone(&handed.fixture.shared);
    let mut tick = tokio::spawn(async move {
        crate::automation::engine::tick_once(&shared, Handed::NOW).await;
    });

    tokio::select! {
        () = settling.reached.notified() => {}
        _ = &mut tick => panic!("the archive didn't wait for the send"),
    }
    settling.resume.notify_one();
    sending.resume.notify_one();
    let answer = sent.await.unwrap();
    tick.await.unwrap();

    assert!(matches!(answer, Ok(Response::Sent { .. })), "{answer:?}");
    assert!(handed.live(handed.triage));
}

/// A batch keeps its marked issue, and a new issue waits for the unchanged interval.
#[tokio::test(flavor = "multi_thread")]
async fn a_finished_batch_is_checked_once_without_starting_newly_marked_issues() {
    use super::pickup_handover::live;

    let settings = "[automations.triage]\nevery = \"15m\"\nissues = \"Todo\"\nprompt = \"/triage\"\nbatch = true\n";
    let fixture = picking_the_script(settings).await;
    fixture.enable_declared("triage").await;
    offered(&fixture, &[(1, "Todo"), (2, "Todo")]);
    let report = run_to_end(&fixture, "triage").await;
    let picked = &report.started[0];
    turn_over(&fixture, picked.session).await;
    offered(&fixture, &[(1, "Waiting"), (2, "Todo"), (3, "Todo")]);

    fixture.tick(T0 + MINUTE).await;
    assert_eq!(report_of(&fixture, "triage").await.started, []);
    assert!(live(&fixture, picked.workspace));
    assert_eq!(fixture.runs("triage"), 2);
    let view = fixture.view("triage").await;
    assert_eq!(view.last_fired_at, Some(T0));
    assert_eq!(view.next_due_at, Some(T0 + 15 * MINUTE));
    fixture.tick(T0 + 2 * MINUTE).await;
    assert_eq!(fixture.runs("triage"), 2);
    assert_eq!(fixture.shared.state.records().workspaces.len(), 1);
    fixture.tick(T0 + 15 * MINUTE).await;
    assert_eq!(report_of(&fixture, "triage").await.started.len(), 1);
    assert_eq!(fixture.runs("triage"), 3);
}

/// A batch of issues #1 and #2 whose triage Session has finished, and what it
/// started.
async fn finished_batch() -> (Fixture, PickedUp) {
    let settings = "[automations.triage]\nevery = \"15m\"\nissues = \"Todo\"\nprompt = \"/triage\"\nbatch = true\n";
    let fixture = picking_the_script(settings).await;
    fixture.enable_declared("triage").await;
    offered(&fixture, &[(1, "Todo"), (2, "Todo")]);
    let report = run_to_end(&fixture, "triage").await;
    let picked = report.started[0].clone();
    turn_over(&fixture, picked.session).await;
    offered(&fixture, &[(1, "Waiting"), (2, "Waiting")]);
    (fixture, picked)
}

/// A finished batch leaves the Board promptly when all its issues moved, however
/// many new issues wait: they fill no row of the check's report.
#[tokio::test(flavor = "multi_thread")]
async fn a_finished_batch_is_archived_two_ticks_after_its_session_ends() {
    use super::pickup_handover::live;

    let (fixture, picked) = finished_batch().await;
    let mut listed = vec![(1, "Waiting"), (2, "Waiting")];
    listed.extend((3..=60).map(|number| (number, "Todo")));
    offered(&fixture, &listed);

    fixture.tick(T0 + MINUTE).await;
    let check = report_of(&fixture, "triage").await;
    assert!(check.started.is_empty() && check.left_out.is_empty());
    assert_eq!(check.more_left_out, 0);
    let view = fixture.view("triage").await;
    assert_eq!(
        view.latest.unwrap().reason.as_deref(),
        Some(ARCHIVE_CHECK_REASON)
    );
    fixture.tick(T0 + 2 * MINUTE).await;
    assert!(!live(&fixture, picked.workspace));
    assert_eq!(fixture.runs("triage"), 2);
    assert_eq!(
        fixture.view("triage").await.next_due_at,
        Some(T0 + 15 * MINUTE)
    );
}

/// A check starts nothing, so a Harness that went away mustn't spend it.
#[tokio::test(flavor = "multi_thread")]
async fn an_archive_check_needs_no_model() {
    use super::pickup_handover::live;

    let (fixture, picked) = finished_batch().await;
    fixture.shared.sessions.harnesses.lose_all();

    fixture.tick(T0 + MINUTE).await;
    fixture.wait_ended("triage").await;
    fixture.tick(T0 + 2 * MINUTE).await;

    assert!(!live(&fixture, picked.workspace));
}

/// A pull request on record and a second prompt never clear, so no run is spent
/// on looking.
#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_that_can_never_be_archived_is_not_checked() {
    for linked in [true, false] {
        let (fixture, picked) = finished_batch().await;
        if linked {
            let pr = PrRef {
                number: 7,
                url: "https://github.com/o/r/pull/7".to_owned(),
                head: BranchName::new("topic".to_owned()).unwrap(),
                base: BranchName::new("main".to_owned()).unwrap(),
            };
            let event = ReviewEvent::PullRequestLinked { pr };
            crate::review::records::record(&fixture.shared, picked.workspace, event, |_| Ok(()))
                .unwrap();
        } else {
            let follow_up = Request::SendMessage {
                session: picked.session,
                message: Message::text("And the lexer"),
                how: ensemblr_core::followup::SendHow::Auto,
                prompt_id: None,
            };
            ops::handle(&fixture.shared, follow_up).await.unwrap();
            turn_over(&fixture, picked.session).await;
        }

        fixture.tick(T0 + MINUTE).await;

        assert_eq!(fixture.runs("triage"), 1, "linked: {linked}");
    }
}

/// A check made while a sub-agent still works would be stale when it ends, with
/// nothing left to bring another.
#[tokio::test(flavor = "multi_thread")]
async fn the_check_waits_for_every_turn_of_the_pickups_tree() {
    use super::pickup_handover::live;

    let (fixture, picked) = finished_batch().await;
    let leaf = sub_agent_of(&fixture, picked.workspace, picked.session).await;
    conversation::turn(&fixture.shared, leaf, true);
    fixture.tick(T0 + MINUTE).await;
    assert_eq!(fixture.runs("triage"), 1);

    fixture.at(T0 + 2 * MINUTE);
    conversation::turn(&fixture.shared, leaf, false);
    fixture.tick(T0 + 3 * MINUTE).await;
    fixture.wait_ended("triage").await;
    fixture.tick(T0 + 4 * MINUTE).await;

    assert!(!live(&fixture, picked.workspace));
}
