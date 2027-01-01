//! Which messages keep the Workspace of a finished pickup, and what the daemon
//! log says kept one (ADR 0331).

use std::sync::Arc;

use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::Message;
use ensemblr_core::modes::ModeChange;
use ensemblr_core::permission::ApprovalAnswer;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{Request, Response, WorkState};
use tokio::time::{Instant, timeout};

use super::fixture::{Fixture, MINUTE, T0};
use super::pickup::{Log, logging, pause_at, picking_with, playing};
use super::pickup_handover::{live, picking_the_script, run_to_end, show, turn_over};
use super::pickup_handover_kept::{chat, offered, own_session};
use crate::PATIENCE;
use crate::automation::engine::{TICK, tick_once};
use crate::automation::pickup::archive_unmarked;
use crate::config::Config;
use crate::shared::Shared;
use crate::store::{StoreError, TimelineRow};
use crate::workspaces::pause::{Pause, PauseAt};
use crate::{ops, sessions, workspaces};

/// A triage block that opens a Workspace for each issue.
const TRIAGE: &str =
    "[automations.triage]\nevery = \"15m\"\nissues = \"Todo\"\nprompt = \"/triage\"\n";

/// A script whose every turn waits for the user to allow a call, then answers.
const GATED: &str = r#"{"step":"tool","name":"Write","input":{"file_path":"gate.txt","content":"x"},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}
{"step":"text","literal":"Done."}"#;

/// The settings under which [`GATED`]'s call asks the user, unless AFK is on.
const ASKS: &str = r#"{"app":{"models":{"defaultModel":"fake/work"}},"security":{"permissionMode":"approval-required"}}"#;

/// The Workspace a run of the triage block made for issue #1.
struct Triaged {
    /// The daemon and its Project.
    fixture: Fixture,
    /// The Workspace.
    workspace: WorkspaceId,
    /// The pickup's Session.
    session: SessionId,
}

impl Triaged {
    /// Runs the triage block of `fixture` once over issue #1, without waiting
    /// for its Session's turn.
    async fn on(fixture: Fixture) -> Self {
        fixture.enable_declared("triage").await;
        offered(&fixture, &[(1, "Todo")]);
        let picked = run_to_end(&fixture, "triage").await.started[0].clone();
        Self {
            fixture,
            workspace: picked.workspace,
            session: picked.session,
        }
    }

    /// A triage whose Session plays [`GATED`] and is in its turn, with AFK turned
    /// off before its Harness started, so its call asks.
    async fn gated() -> Self {
        let fixture = picking_with(TRIAGE, |config| {
            let file = config.places.config_file();
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, ASKS).unwrap();
            Config {
                fake: Some(playing(GATED)),
                ..config
            }
        })
        .await;
        fixture.shared.automations.advance_monotonic(TICK);
        let paused = pause_at(&fixture, PauseAt::BeforeHarness);
        let shared = Arc::clone(&fixture.shared);
        let back = tokio::spawn(async move {
            timeout(PATIENCE, paused.reached.notified()).await.unwrap();
            turn_afk_off(&shared, &paused).await;
        });
        let triaged = Self::on(fixture).await;
        back.await.unwrap();
        triaged
    }

    /// A triage whose Session answered.
    async fn answered() -> Self {
        let triaged = Self::on(picking_the_script(TRIAGE).await).await;
        turn_over(&triaged.fixture, triaged.session).await;
        triaged
    }

    /// Waits until a call of `session` other than `before` asks the user, and
    /// returns its request.
    async fn asked(&self, session: SessionId, before: Option<&str>) -> String {
        let feed = self.fixture.shared.live.hub.session(session).unwrap();
        let deadline = Instant::now() + PATIENCE;
        loop {
            let asked = feed.detail().approvals.first().map(|a| a.request.clone());
            match asked {
                Some(request) if Some(request.as_str()) != before => return request,
                _ => assert!(Instant::now() < deadline, "no call ever asked"),
            }
            tokio::task::yield_now().await;
        }
    }

    /// Allows the call of `session` that asks with `request`.
    async fn allow(&self, session: SessionId, request: String) {
        let allow = Request::AnswerApproval {
            session,
            request,
            answer: ApprovalAnswer::Allow,
        };
        ops::handle(&self.fixture.shared, allow).await.unwrap();
    }

    /// Sends `session` a message as `how` says and returns what it did.
    async fn send(&self, session: SessionId, how: SendHow) -> Disposition {
        let message = Request::SendMessage {
            session,
            message: Message::text("Mind the lexer"),
            how,
            prompt_id: None,
        };
        match ops::handle(&self.fixture.shared, message).await {
            Ok(Response::Sent { disposition }) => disposition,
            other => panic!("not sent: {other:?}"),
        }
    }

    /// Steers the turn of `session` that waits for the user, lets it go on and
    /// waits until it answered.
    async fn steer_to_its_answer(&self, session: SessionId) {
        let request = self.asked(session, None).await;
        assert_eq!(self.send(session, SendHow::Steer).await, Disposition::Steer);
        self.allow(session, request).await;
        turn_over(&self.fixture, session).await;
    }

    /// A sub-agent of the pickup's Session, started with its brief.
    async fn sub_agent(&self) -> SessionId {
        let shared = &self.fixture.shared;
        let id = own_session();
        let brief = Some(Message::text("Read the parser"));
        ops::handle(shared, chat(self.workspace, id, brief))
            .await
            .unwrap();
        workspaces::change(shared, self.workspace, |entry| {
            let record = entry.workspace.sessions.get_mut(&id).unwrap();
            record.lineage.root = Some(self.session);
        });
        id
    }

    /// Moves the issue off the marker, ticks for the archive check and once
    /// more for the archive, and answers whether the Workspace is still there.
    async fn stays(&self) -> bool {
        offered(&self.fixture, &[(1, "Waiting")]);
        self.fixture.tick(T0 + MINUTE).await;
        self.fixture.wait_ended("triage").await;
        self.fixture.tick(T0 + 2 * MINUTE).await;
        live(&self.fixture, self.workspace)
    }

    /// Ends the timeline of `session` with a Steer nothing answered.
    fn steer_unanswered(&self, session: SessionId) {
        let shared = &self.fixture.shared;
        sessions::flush_timeline(shared);
        let mut store = shared.state.store();
        let last = store.read(|sql| {
            let newest = "SELECT MAX(seq) FROM timeline WHERE session = ?1";
            Ok::<u32, StoreError>(sql.query_row(newest, [session.to_string()], |row| row.get(0))?)
        });
        let entry = TimelineEntry {
            seq: TimelineSeq(u64::from(last.unwrap()) + 1),
            turn: 1,
            at: T0,
            parent_call: None,
            kind: EntryKind::UserPrompt {
                text: "And the lexer".to_owned(),
                steered: true,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: None,
                prompt_id: None,
                continued_by: None,
            },
        };
        store
            .append_prompt(&TimelineRow::new(session, &entry).unwrap())
            .unwrap();
    }

    /// Pins the Workspace, or unpins it.
    async fn pin(&self, pinned: bool) {
        let request = Request::SetPinned {
            workspace: self.workspace,
            pinned,
        };
        ops::handle(&self.fixture.shared, request).await.unwrap();
    }
}

/// Turns AFK off for the only Session `shared` holds, whose start `paused` holds,
/// and lets that start go on once the record says so: the change then waits for
/// it.
async fn turn_afk_off(shared: &Arc<Shared>, paused: &Pause) {
    let afk = || {
        let records = shared.state.records();
        let mut sessions = records
            .workspaces
            .values()
            .flat_map(|entry| &entry.workspace.sessions);
        let (id, record) = sessions.next().unwrap();
        (*id, record.modes.afk)
    };
    let (session, _) = afk();
    let changing = Arc::clone(shared);
    let change = tokio::spawn(async move {
        sessions::modes::set(&changing, session, ModeChange::Afk(false)).await
    });
    let deadline = Instant::now() + PATIENCE;
    while afk().1 {
        assert!(Instant::now() < deadline, "AFK never went off");
        tokio::task::yield_now().await;
    }
    paused.resume.notify_one();
    change.await.unwrap().unwrap();
}

/// The lines of `log` that say a Workspace was kept.
fn kept(log: &Log) -> Vec<String> {
    log.text()
        .lines()
        .filter(|line| line.contains("kept a pickup's Workspace"))
        .map(str::to_owned)
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_steered_session_that_answered_is_checked_and_lets_its_workspace_go() {
    let triaged = Triaged::gated().await;
    triaged.steer_to_its_answer(triaged.session).await;

    assert!(!triaged.stays().await);

    assert_eq!(triaged.fixture.runs("triage"), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_steered_sub_agent_lets_the_workspace_go() {
    let triaged = Triaged::gated().await;
    let leaf = triaged.sub_agent().await;
    triaged.steer_to_its_answer(leaf).await;
    let request = triaged.asked(triaged.session, None).await;
    triaged.allow(triaged.session, request).await;
    turn_over(&triaged.fixture, triaged.session).await;

    assert!(!triaged.stays().await);
}

#[tokio::test]
async fn a_steered_sub_agent_that_was_stopped_keeps_the_workspace() {
    let (log, _logging) = logging();
    let triaged = Triaged::gated().await;
    let leaf = triaged.sub_agent().await;
    triaged.asked(leaf, None).await;
    assert_eq!(triaged.send(leaf, SendHow::Steer).await, Disposition::Steer);
    let stop = Request::InterruptSession { session: leaf };
    ops::handle(&triaged.fixture.shared, stop).await.unwrap();
    turn_over(&triaged.fixture, leaf).await;
    let request = triaged.asked(triaged.session, None).await;
    triaged.allow(triaged.session, request).await;
    turn_over(&triaged.fixture, triaged.session).await;

    assert!(triaged.stays().await);

    let kept = kept(&log);
    assert!(
        kept.len() == 1 && kept[0].contains("a message sent into a turn of it got no answer"),
        "{kept:#?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_message_sent_as_its_own_turn_keeps_the_workspace() {
    let triaged = Triaged::gated().await;
    let session = triaged.session;
    let first = triaged.asked(session, None).await;
    assert_eq!(
        triaged.send(session, SendHow::Queue).await,
        Disposition::Queue
    );
    triaged.allow(session, first.clone()).await;
    let second = triaged.asked(session, Some(&first)).await;
    triaged.allow(session, second).await;
    turn_over(&triaged.fixture, session).await;

    assert!(triaged.stays().await);

    assert_eq!(triaged.fixture.runs("triage"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_after_the_answer_keeps_the_workspace_of_a_steered_session() {
    let triaged = Triaged::gated().await;
    let session = triaged.session;
    triaged.steer_to_its_answer(session).await;
    assert_eq!(
        triaged.send(session, SendHow::Auto).await,
        Disposition::Start
    );
    let request = triaged.asked(session, None).await;
    triaged.allow(session, request).await;
    turn_over(&triaged.fixture, session).await;

    assert!(triaged.stays().await);
}

#[tokio::test]
async fn a_steer_nothing_answered_keeps_the_workspace_and_the_log_says_why() {
    for of_a_sub_agent in [false, true] {
        let (log, _logging) = logging();
        let triaged = Triaged::answered().await;
        let session = if of_a_sub_agent {
            let leaf = triaged.sub_agent().await;
            turn_over(&triaged.fixture, leaf).await;
            leaf
        } else {
            triaged.session
        };
        triaged.steer_unanswered(session);

        assert!(triaged.stays().await, "of a sub-agent: {of_a_sub_agent}");

        let kept = kept(&log);
        let why = if of_a_sub_agent {
            "a message sent into a turn of it got no answer"
        } else {
            "its Session didn't end with an answer"
        };
        assert!(kept.len() == 1 && kept[0].contains(why), "{kept:#?}");
    }
}

#[tokio::test]
async fn the_log_names_each_guard_that_keeps_a_workspace_once() {
    let (log, _logging) = logging();
    let triaged = Triaged::answered().await;
    let fixture = &triaged.fixture;
    triaged.pin(true).await;

    assert!(triaged.stays().await);
    fixture.tick(T0 + 3 * MINUTE).await;
    triaged.pin(false).await;
    show(fixture, Some(triaged.workspace));
    fixture.tick(T0 + 4 * MINUTE).await;
    fixture.tick(T0 + 5 * MINUTE).await;
    show(fixture, None);
    let operation = fixture.shared.state.workspace_lock(triaged.workspace);
    fixture.tick(T0 + 6 * MINUTE).await;
    fixture.tick(T0 + 7 * MINUTE).await;
    drop(operation.unwrap());
    fixture.tick(T0 + 8 * MINUTE).await;

    assert!(!live(fixture, triaged.workspace));
    let kept = kept(&log);
    assert_eq!(kept.len(), 3, "{kept:#?}");
    assert!(kept[0].contains("it is pinned"), "{kept:#?}");
    assert!(kept[1].contains("a window shows it"), "{kept:#?}");
    assert!(kept[2].contains("another operation on it"), "{kept:#?}");
    let workspace = triaged.workspace.to_string();
    assert!(
        kept.iter().all(|line| line.contains(&workspace)),
        "{kept:#?}"
    );
}

#[tokio::test]
async fn a_workspace_on_its_way_to_the_archive_is_not_logged_as_kept() {
    let (log, _logging) = logging();
    let triaged = Triaged::answered().await;
    let shared = Arc::clone(&triaged.fixture.shared);
    offered(&triaged.fixture, &[(1, "Waiting")]);
    triaged.fixture.tick(T0 + MINUTE).await;
    triaged.fixture.wait_ended("triage").await;
    let paused = pause_at(&triaged.fixture, PauseAt::BeforeLastLook);
    let ticking = Arc::clone(&shared);
    triaged.fixture.at(T0 + 2 * MINUTE);
    let tick = tokio::spawn(async move { tick_once(&ticking, T0 + 2 * MINUTE).await });
    timeout(PATIENCE, paused.reached.notified()).await.unwrap();

    assert!(archive_unmarked(&shared, triaged.fixture.project).is_empty());

    paused.resume.notify_one();
    tick.await.unwrap();
    assert!(!live(&triaged.fixture, triaged.workspace));
    assert_eq!(kept(&log), Vec::<String>::new());
}

#[tokio::test]
async fn a_workspace_the_user_archives_is_not_logged_as_kept() {
    let (log, _logging) = logging();
    let triaged = Triaged::answered().await;
    let shared = &triaged.fixture.shared;
    let work = |work| workspaces::change(shared, triaged.workspace, |entry| entry.work = work);
    work(WorkState::Archiving);

    assert!(triaged.stays().await);

    assert_eq!(kept(&log), Vec::<String>::new());
    work(WorkState::Ready);
    triaged.fixture.tick(T0 + 3 * MINUTE).await;
    assert!(!live(&triaged.fixture, triaged.workspace));
}
