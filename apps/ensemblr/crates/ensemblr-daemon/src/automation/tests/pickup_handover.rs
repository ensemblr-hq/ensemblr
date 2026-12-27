//! What happens once one pickup block hands an issue to another (ADR 0283):
//! the next block runs before its interval, and the first block's Workspace is
//! archived once a run of its own no longer finds the issue, unless something
//! in it works, would be lost or belongs to the user.

use std::sync::Arc;

use ensemblr_core::bundle::GitOid;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::review::ReviewEvent;
use ensemblr_core::review::pr::PrRef;
use ensemblr_core::terminal::TerminalId;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{
    BranchName, ChildWorktree, Lifecycle, MoveId, SessionId, WorkspaceId, WorktreeId, WorktreeName,
    WorktreeState,
};
use ensemblr_protocol::{
    AutomationRequest, LeftOutReason, NewSession, PickedUpState, PickupReport, Request,
    SessionState, StartTerminal, TerminalRequest, TerminalResponse, WorkState,
};
use tokio::time::Instant;

use super::fixture::{Fixture, MINUTE, T0, git, name};
use super::pickup::{labelled, logging, pause_at, picking_with};
use crate::PATIENCE;
use crate::automation::engine::TICK;
use crate::config::Config;
use crate::control::ops::conversation;
use crate::moves::hold;
use crate::ops;
use crate::outbox::ConnectionId;
use crate::state::Held;
use crate::terminals;
use crate::workspaces;
use crate::workspaces::pause::PauseAt;

/// A build block and a triage block, each its own marker.
pub(super) const TWO: &str = "[automations.build]\nevery = \"15m\"\nissues = \"Build\"\nprompt = \"/build\"\n\n\
     [automations.triage]\nevery = \"15m\"\nissues = \"Todo\"\nprompt = \"/triage\"\n";

/// The title no log may hold.
const TITLE: &str = "Rotate the leaked token";

/// A triage Workspace whose issue a build block then took over.
pub(super) struct Handed {
    /// The daemon and its Project.
    pub(super) fixture: Fixture,
    /// The Workspace the triage block made.
    pub(super) triage: WorkspaceId,
    /// That Workspace's Session.
    pub(super) session: SessionId,
    /// The Workspace the build block made.
    build: WorkspaceId,
}

impl Handed {
    /// The time the engine ticks at once the hand-over is made, at which no
    /// block is due by its interval.
    pub(super) const NOW: i64 = T0 + 3 * MINUTE;

    /// One engine tick at [`Self::NOW`].
    async fn tick(&self) {
        self.fixture.tick(Self::NOW).await;
    }

    /// Whether `workspace` still has its worktree.
    pub(super) fn live(&self, workspace: WorkspaceId) -> bool {
        live(&self.fixture, workspace)
    }

    /// Where the triage Workspace's worktree is.
    fn worktree(&self) -> std::path::PathBuf {
        let records = self.fixture.shared.state.records();
        records.workspaces[&self.triage].place.path.clone()
    }

    /// The triage Workspace's branch.
    fn branch(&self) -> String {
        let records = self.fixture.shared.state.records();
        let branch = &records.workspaces[&self.triage].workspace.branch;
        branch.as_str().to_owned()
    }
}

/// Whether `workspace` of `fixture` still has its worktree.
pub(super) fn live(fixture: &Fixture, workspace: WorkspaceId) -> bool {
    let records = fixture.shared.state.records();
    records.workspaces[&workspace].workspace.lifecycle == Lifecycle::Live
}

/// [`picking`] with the fake Harness's script named as the default model, which
/// a second Session of a Project takes its own from, on a daemon that has run
/// long enough to archive.
pub(super) async fn picking_the_script(settings: &str) -> Fixture {
    let fixture = just_started(settings).await;
    fixture.shared.automations.advance_monotonic(TICK);
    fixture
}

/// [`picking_the_script`], on a daemon that has just started.
async fn just_started(settings: &str) -> Fixture {
    picking_with(settings, |config| {
        default_to_the_script(&config);
        config
    })
    .await
}

/// Names the fake Harness's script `work` as `config`'s default model.
pub(super) fn default_to_the_script(config: &Config) {
    let file = config.places.config_file();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, r#"{"app":{"models":{"defaultModel":"fake/work"}}}"#).unwrap();
}

/// Gives the fake repository every label these tests mark issues with: a real
/// one keeps a label no issue carries.
pub(super) fn labels_exist(fixture: &Fixture) {
    let labels = ["Todo", "Build", "Waiting", "Done", "Docs", "Sort"];
    let labels: Vec<_> = labels
        .iter()
        .map(|name| serde_json::json!({ "name": name }))
        .collect();
    std::fs::write(
        fixture.temp.path().join("gh/labels.json"),
        serde_json::Value::from(labels).to_string(),
    )
    .unwrap();
}

/// Makes the fake `gh` hold issue #1 alone, labelled `label`.
pub(super) fn listed(fixture: &Fixture, label: &str) {
    let issue = serde_json::json!([{
        "number": 1,
        "title": TITLE,
        "url": "https://github.com/o/r/issues/1",
        "labels": [{"name": label}],
        "updatedAt": "2026-10-20T10:00:00Z",
        "author": {"login": "octocat"},
    }]);
    std::fs::write(
        fixture.temp.path().join("gh/issues-o-r.json"),
        issue.to_string(),
    )
    .unwrap();
    labelled(fixture, 1, &[label]);
    labels_exist(fixture);
}

/// Runs `block` now and returns the report of that run once it is over.
pub(super) async fn run_to_end(fixture: &Fixture, block: &str) -> PickupReport {
    fixture.run_now(block).await.unwrap();
    report_of(fixture, block).await
}

/// The report of `block`'s newest run, once it is over.
pub(super) async fn report_of(fixture: &Fixture, block: &str) -> PickupReport {
    fixture.wait_ended(block).await;
    fixture.view(block).await.latest.unwrap().pickup.unwrap()
}

/// Waits until the turn of `session` is over.
pub(super) async fn turn_over(fixture: &Fixture, session: SessionId) {
    let deadline = Instant::now() + PATIENCE;
    while conversation::ended_at(&fixture.shared, session).is_none()
        || conversation::turn_open(&fixture.shared, session)
    {
        assert!(Instant::now() < deadline, "the turn never ended");
        tokio::task::yield_now().await;
    }
}

/// A Project with [`TWO`] on whose issue #1 the triage block triaged: build ran
/// at [`T0`] and found nothing, triage ran a minute later and its Session is
/// done, and the issue is now marked for build.
pub(super) async fn triaged() -> (Fixture, WorkspaceId, SessionId) {
    triaged_on(picking_the_script(TWO).await).await
}

/// [`triaged`] on `fixture`, a daemon with [`TWO`].
async fn triaged_on(fixture: Fixture) -> (Fixture, WorkspaceId, SessionId) {
    fixture.enable_declared("build").await;
    fixture.enable_declared("triage").await;
    listed(&fixture, "Todo");
    assert_eq!(run_to_end(&fixture, "build").await.started, []);
    fixture.at(T0 + MINUTE);
    let report = run_to_end(&fixture, "triage").await;
    let picked = report.started[0].clone();
    turn_over(&fixture, picked.session).await;
    listed(&fixture, "Build");
    (fixture, picked.workspace, picked.session)
}

/// [`triaged`], after which one tick brought the build block forward and, its
/// Session done, the next one the triage block, which finds its issue gone.
pub(super) async fn handed_over() -> Handed {
    handed_over_on(triaged().await).await
}

/// [`handed_over`], from what [`triaged_on`] made.
async fn handed_over_on((fixture, triage, session): (Fixture, WorkspaceId, SessionId)) -> Handed {
    show(&fixture, Some(triage));
    fixture.tick(T0 + 2 * MINUTE).await;
    let report = report_of(&fixture, "build").await;
    let picked = report.started[0].clone();
    assert_eq!(picked.state, PickedUpState::Started, "{report:#?}");
    turn_over(&fixture, picked.session).await;
    fixture.tick(T0 + 5 * MINUTE / 2).await;
    assert_eq!(report_of(&fixture, "triage").await.started, []);
    show(&fixture, None);
    Handed {
        fixture,
        triage,
        session,
        build: picked.workspace,
    }
}

#[tokio::test]
async fn the_next_block_starts_at_the_next_tick_and_the_first_workspace_is_then_archived() {
    let (log, _logging) = logging();

    let handed = handed_over().await;
    assert!(handed.live(handed.triage) && handed.live(handed.build));
    handed.tick().await;

    assert!(!handed.live(handed.triage));
    assert!(handed.live(handed.build));
    let logged = log.text();
    assert_eq!(
        logged
            .matches("none of its issues is marked any more")
            .count(),
        1,
        "{logged}"
    );
    assert!(!logged.to_lowercase().contains("leaked"), "{logged}");
}

#[tokio::test]
async fn a_daemon_that_has_just_started_archives_nothing_until_a_tick_has_passed() {
    let handed = handed_over_on(triaged_on(just_started(TWO).await).await).await;
    handed.tick().await;
    assert!(handed.live(handed.triage));

    handed.fixture.shared.automations.advance_monotonic(TICK);
    handed.tick().await;

    assert!(!handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restored_workspace_is_not_archived_again() {
    let handed = handed_over().await;
    handed.tick().await;
    let restore = Request::RestoreWorkspace {
        workspace: handed.triage,
    };
    ops::handle(&handed.fixture.shared, restore).await.unwrap();

    handed.tick().await;

    assert!(handed.live(handed.triage));
}

/// Something in the triage Workspace that keeps it, and that can be undone.
#[derive(Debug, Clone, Copy)]
enum Keeps {
    Pin,
    OpenInAnApp,
    QueuedMessage,
    ReservedTurn,
    TerminalProgram,
    UntrackedFile,
    SwitchedBranch,
    DetachedHead,
    CommitOutsideTheBase,
    ChildWorktree,
    Move,
    BlockOff,
}

/// Every [`Keeps`].
const KEEPS: [Keeps; 12] = [
    Keeps::Pin,
    Keeps::OpenInAnApp,
    Keeps::QueuedMessage,
    Keeps::ReservedTurn,
    Keeps::TerminalProgram,
    Keeps::UntrackedFile,
    Keeps::SwitchedBranch,
    Keeps::DetachedHead,
    Keeps::CommitOutsideTheBase,
    Keeps::ChildWorktree,
    Keeps::Move,
    Keeps::BlockOff,
];

/// Tells the daemon that an app's window shows `workspace`.
pub(super) fn show(fixture: &Fixture, workspace: Option<WorkspaceId>) {
    let request = ensemblr_protocol::ReviewRequest::AppVisibility {
        workspace,
        active: false,
    };
    crate::review::connection_request(&fixture.shared, ConnectionId(9), &request).unwrap();
}

/// Holds the triage Workspace of `handed` for a Move, or lets it go.
fn moving(handed: &Handed, on: bool) {
    let shared = &handed.fixture.shared;
    if !on {
        shared.state.holds().remove(&handed.triage);
        return;
    }
    let held = Held {
        mv: MoveId::from_uuid(uuid::Uuid::from_u128(1)),
        to: crate::environment::facts(shared).environment,
        before: WorkState::Ready,
        package: None,
        touched: Instant::now(),
    };
    hold::hold(shared, handed.triage, held).unwrap();
}

/// Gives the triage Workspace of `handed` a live Child worktree, or takes it
/// away.
fn child(handed: &Handed, on: bool) {
    let id = WorktreeId::from_uuid(uuid::Uuid::from_u128(2));
    let shared = &handed.fixture.shared;
    if !on {
        workspaces::change(shared, handed.triage, |entry| {
            entry.workspace.children.remove(&id);
        });
        return;
    }
    let record = ChildWorktree {
        id,
        name: WorktreeName::new("Side".to_owned()).unwrap(),
        slug: "side".to_owned(),
        branch: BranchName::new("side".to_owned()).unwrap(),
        fork: GitOid::parse(&"1".repeat(40)).unwrap(),
        cut_by: None,
        state: WorktreeState::Live,
    };
    workspaces::change(shared, handed.triage, |entry| {
        entry.workspace.children.insert(id, record);
    });
}

/// Puts a message in the queue of the triage Session of `handed`, or takes it
/// out.
fn queued(handed: &Handed, on: bool) {
    let sql = if on {
        "INSERT INTO queued_messages (session, position, text, parked) VALUES (?1, 1, 'x', 1)"
    } else {
        "DELETE FROM queued_messages WHERE session = ?1"
    };
    let session = handed.session.to_string();
    let mut store = handed.fixture.shared.state.store();
    store
        .local(|transaction| {
            transaction.execute(sql, rusqlite::params![session])?;
            Ok(())
        })
        .unwrap();
}

/// Starts a terminal in the triage Workspace of `handed` that runs a program,
/// and waits until the dock names it.
async fn terminal_runs(handed: &Handed) -> TerminalId {
    let shared = &handed.fixture.shared;
    let start = TerminalRequest::Start {
        workspace: handed.triage,
        start: StartTerminal::Command {
            line: "sleep 600".to_owned(),
        },
        worktree: None,
    };
    let started = terminals::handle(shared, start).await;
    let Ok(ensemblr_protocol::Response::Terminal(TerminalResponse::Started { info })) = started
    else {
        panic!("no terminal: {started:?}");
    };
    let deadline = Instant::now() + PATIENCE;
    loop {
        let list = TerminalRequest::List {
            workspace: handed.triage,
        };
        let Ok(ensemblr_protocol::Response::Terminal(TerminalResponse::List { terminals })) =
            terminals::handle(shared, list).await
        else {
            panic!("no list");
        };
        if terminals.iter().any(|info| info.command.is_some()) {
            return info.id;
        }
        assert!(Instant::now() < deadline, "the program never ran");
        tokio::task::yield_now().await;
    }
}

/// Puts `keeps` in the triage Workspace of `handed`, ticks, checks the
/// Workspace stayed and undoes it.
async fn kept_while(handed: &Handed, keeps: Keeps) {
    let branch = handed.branch();
    let terminal = put(handed, keeps).await;

    handed.tick().await;

    assert!(handed.live(handed.triage), "{keeps:?}");
    undo(handed, keeps, &branch, terminal).await;
}

/// Puts `keeps` in the triage Workspace of `handed` and returns the terminal it
/// started, if it did.
async fn put(handed: &Handed, keeps: Keeps) -> Option<TerminalId> {
    let worktree = handed.worktree();
    match keeps {
        Keeps::Pin => pin(handed, true).await,
        Keeps::OpenInAnApp => show(&handed.fixture, Some(handed.triage)),
        Keeps::QueuedMessage => queued(handed, true),
        Keeps::ReservedTurn => reserve(handed, true),
        Keeps::TerminalProgram => return Some(terminal_runs(handed).await),
        Keeps::UntrackedFile => std::fs::write(worktree.join("notes.txt"), "x").unwrap(),
        Keeps::SwitchedBranch => drop(git(&worktree, &["switch", "-q", "-c", "other"])),
        Keeps::DetachedHead => drop(git(&worktree, &["checkout", "-q", "--detach"])),
        Keeps::CommitOutsideTheBase => {
            drop(git(
                &worktree,
                &["commit", "-q", "--allow-empty", "-m", "x"],
            ));
        }
        Keeps::ChildWorktree => child(handed, true),
        Keeps::Move => moving(handed, true),
        Keeps::BlockOff => {
            let disable = AutomationRequest::Disable {
                project: handed.fixture.project,
                automation: name("triage"),
            };
            handed.fixture.request(disable).await.unwrap();
        }
    }
    None
}

/// Takes `keeps` out of the triage Workspace of `handed` again, whose branch
/// was `branch` and whose `terminal` [`put`] started.
async fn undo(handed: &Handed, keeps: Keeps, branch: &str, terminal: Option<TerminalId>) {
    let worktree = handed.worktree();
    match keeps {
        Keeps::Pin => pin(handed, false).await,
        Keeps::OpenInAnApp => show(&handed.fixture, None),
        Keeps::QueuedMessage => queued(handed, false),
        Keeps::ReservedTurn => reserve(handed, false),
        Keeps::TerminalProgram => {
            let stop = TerminalRequest::Stop {
                terminal: terminal.unwrap(),
                close: true,
            };
            terminals::handle(&handed.fixture.shared, stop)
                .await
                .unwrap();
        }
        Keeps::UntrackedFile => std::fs::remove_file(worktree.join("notes.txt")).unwrap(),
        Keeps::SwitchedBranch | Keeps::DetachedHead => {
            drop(git(&worktree, &["switch", "-q", branch]));
        }
        Keeps::CommitOutsideTheBase => drop(git(&worktree, &["reset", "-q", "--hard", "HEAD~1"])),
        Keeps::ChildWorktree => child(handed, false),
        Keeps::Move => moving(handed, false),
        Keeps::BlockOff => handed.fixture.enable_declared("triage").await,
    }
}

/// Pins the triage Workspace of `handed`, or unpins it.
pub(super) async fn pin(handed: &Handed, pinned: bool) {
    let request = Request::SetPinned {
        workspace: handed.triage,
        pinned,
    };
    ops::handle(&handed.fixture.shared, request).await.unwrap();
}

/// Says the triage Session of `handed` has a turn reserved, or not.
fn reserve(handed: &Handed, running: bool) {
    let modes = &handed.fixture.shared.agent.modes;
    modes.change(handed.session, |facts| facts.running = running);
    assert!(modes.facts(handed.session).is_some(), "the Session runs");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_works_holds_work_or_was_taken_over_keeps_the_workspace() {
    let handed = handed_over().await;

    for keeps in KEEPS {
        kept_while(&handed, keeps).await;
    }
    let deadline = Instant::now() + PATIENCE;
    while handed.live(handed.triage) {
        assert!(Instant::now() < deadline, "with everything undone it goes");
        handed.tick().await;
        tokio::task::yield_now().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_the_user_wrote_keeps_the_workspace() {
    let handed = handed_over().await;
    send(&handed).await;
    turn_over(&handed.fixture, handed.session).await;

    handed.tick().await;

    assert!(handed.live(handed.triage));
}

/// Sends a message to the triage Session of `handed`, as the user does.
pub(super) async fn send(handed: &Handed) {
    let request = Request::SendMessage {
        session: handed.session,
        message: Message::text("One more thing"),
        how: SendHow::Auto,
        prompt_id: None,
    };
    ops::handle(&handed.fixture.shared, request).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_outside_the_pickups_tree_keeps_the_workspace() {
    let handed = handed_over().await;
    let request = Request::StartSession(NewSession {
        workspace: handed.triage,
        id: None,
        model: None,
        thinking: None,
        prompt: None,
        prompt_id: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    });
    ops::handle(&handed.fixture.shared, request).await.unwrap();

    handed.tick().await;

    assert!(handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recorded_pull_request_keeps_the_workspace() {
    let handed = handed_over().await;
    let branch = BranchName::new(handed.branch()).unwrap();
    let pr = PrRef {
        number: 7,
        url: "https://github.com/o/r/pull/7".to_owned(),
        head: branch,
        base: BranchName::new("main".to_owned()).unwrap(),
    };
    let linked = ReviewEvent::PullRequestLinked { pr };
    crate::review::records::record(&handed.fixture.shared, handed.triage, linked, |_| Ok(()))
        .unwrap();

    handed.tick().await;

    assert!(handed.live(handed.triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_or_a_move_that_comes_while_the_archive_is_decided_wins() {
    for message in [true, false] {
        let handed = handed_over().await;
        let paused = pause_at(&handed.fixture, PauseAt::BeforeArchive);
        let shared = Arc::clone(&handed.fixture.shared);
        let tick = tokio::spawn(async move {
            crate::automation::engine::tick_once(&shared, Handed::NOW).await;
        });
        paused.reached.notified().await;

        if message {
            send(&handed).await;
        } else {
            moving(&handed, true);
        }
        paused.resume.notify_one();
        tick.await.unwrap();

        assert!(handed.live(handed.triage), "message: {message}");
    }
}

#[tokio::test(flavor = "multi_thread")]
/// An own stop only checks its pickup and never starts a command block.
async fn an_own_stop_checks_its_pickup_and_never_runs_a_command() {
    let settings = format!(
        "{TWO}\n[automations.nightly]\nevery = \"15m\"\ncommand = \"true\"\ntimeout = \"30s\"\n"
    );
    let fixture = picking_the_script(&settings).await;
    fixture.enable_declared("triage").await;
    fixture.enable_declared("nightly").await;
    listed(&fixture, "Todo");
    fixture.run_now("nightly").await.unwrap();
    fixture.wait_ended("nightly").await;
    fixture.at(T0 + MINUTE);
    let report = run_to_end(&fixture, "triage").await;
    turn_over(&fixture, report.started[0].session).await;

    fixture.tick(T0 + 2 * MINUTE).await;

    assert_eq!((fixture.runs("triage"), fixture.runs("nightly")), (2, 1));
}

#[tokio::test(flavor = "multi_thread")]
/// A parked issue is checked promptly without moving the pickup interval.
async fn a_parked_ticket_lets_its_workspace_go_before_the_blocks_next_interval() {
    let (fixture, triage, _) = triaged().await;
    listed(&fixture, "Waiting");

    fixture.tick(T0 + 2 * MINUTE).await;
    fixture.wait_ended("build").await;
    fixture.tick(T0 + 3 * MINUTE).await;
    fixture.tick(T0 + 4 * MINUTE).await;

    assert_eq!((fixture.runs("build"), fixture.runs("triage")), (2, 2));
    assert!(!live(&fixture, triage));

    fixture.tick(T0 + 17 * MINUTE).await;
    fixture.wait_ended("triage").await;
    fixture.tick(T0 + 18 * MINUTE).await;
    assert!(!live(&fixture, triage));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_block_due_by_its_interval_goes_before_one_brought_forward() {
    let settings = format!(
        "{TWO}\n[automations.docs]\nevery = \"2m\"\nissues = \"Docs\"\nprompt = \"/docs\"\n"
    );
    let fixture = picking_the_script(&settings).await;
    for block in ["build", "triage", "docs"] {
        fixture.enable_declared(block).await;
    }
    listed(&fixture, "Todo");
    run_to_end(&fixture, "build").await;
    fixture.at(T0 + MINUTE);
    let report = run_to_end(&fixture, "triage").await;
    turn_over(&fixture, report.started[0].session).await;

    fixture.tick(T0 + 2 * MINUTE).await;
    fixture.wait_ended("docs").await;
    assert_eq!((fixture.runs("docs"), fixture.runs("build")), (1, 1));

    fixture.tick(T0 + 2 * MINUTE + 1_000).await;
    fixture.wait_ended("build").await;
    assert_eq!((fixture.runs("docs"), fixture.runs("build")), (1, 2));
}

#[tokio::test]
/// An archived pickup still hands over once; the next stop only checks its block.
async fn a_workspace_archived_before_the_next_block_was_brought_forward_still_brings_it_once() {
    let settings = TWO.replacen("15m", "1h", 1);
    let (fixture, triage, _) = triaged_on(picking_the_script(&settings).await).await;

    fixture.tick(T0 + 16 * MINUTE).await;
    assert_eq!(report_of(&fixture, "triage").await.started, []);
    assert!(live(&fixture, triage));
    assert_eq!(fixture.runs("build"), 1);

    fixture.tick(T0 + 17 * MINUTE).await;
    assert!(!live(&fixture, triage));
    assert_eq!(report_of(&fixture, "build").await.started.len(), 1);

    fixture.tick(T0 + 18 * MINUTE).await;
    assert_eq!(fixture.runs("build"), 3);
    assert!(report_of(&fixture, "build").await.started.is_empty());
}

/// Archives the triage Workspace of [`triaged`] as the user does, at once, its
/// Session showing `state` if one is given, ticks, and returns how often the
/// build block has run.
async fn build_runs_after_the_user_archives(state: Option<SessionState>) -> i64 {
    let (fixture, triage, session) = triaged().await;
    if let Some(state) = state {
        let feed = fixture.shared.live.hub.session(session).unwrap();
        feed.set_state(&fixture.shared.live.hub, state);
    }
    let archive = Request::ArchiveWorkspace { workspace: triage };
    ops::handle(&fixture.shared, archive).await.unwrap();
    assert!(!live(&fixture, triage));

    fixture.tick(T0 + 2 * MINUTE).await;

    fixture.runs("build")
}

#[tokio::test]
async fn a_workspace_the_user_archives_at_once_still_brings_the_next_block_forward() {
    assert_eq!(build_runs_after_the_user_archives(None).await, 2);
}

#[tokio::test]
async fn an_archived_session_that_failed_brings_nothing_forward() {
    let failed = SessionState::Failed {
        failure: TurnFailure::Crash { exit: None },
    };

    assert_eq!(build_runs_after_the_user_archives(Some(failed)).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_early_run_holds_the_projects_tick_until_it_is_over() {
    let (fixture, _, _) = triaged().await;
    let paused = pause_at(&fixture, PauseAt::AfterRecord);
    let shared = Arc::clone(&fixture.shared);
    fixture.at(T0 + 2 * MINUTE);
    let tick = tokio::spawn(async move {
        crate::automation::engine::tick_once(&shared, T0 + 2 * MINUTE).await;
    });
    paused.reached.notified().await;

    assert!(!fixture.shared.automations.claim_tick(fixture.project));

    paused.resume.notify_one();
    tick.await.unwrap();
    assert!(fixture.latest("build").unwrap().outcome.ended());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_ticket_sent_back_and_forth_ends_with_two_live_workspaces_and_no_further_start() {
    let handed = handed_over().await;
    handed.tick().await;
    let fixture = &handed.fixture;
    listed(fixture, "Todo");
    let again = run_to_end(fixture, "triage").await;
    let third = again.started[0].clone();
    turn_over(fixture, third.session).await;
    listed(fixture, "Build");
    fixture.at(Handed::NOW + MINUTE);

    let held = run_to_end(fixture, "build").await;
    assert_eq!(run_to_end(fixture, "triage").await.started, []);
    fixture.tick(Handed::NOW + 2 * MINUTE).await;
    listed(fixture, "Todo");
    let held_again = run_to_end(fixture, "triage").await;

    let taken = |report: &PickupReport| report.left_out[0].reason.clone();
    assert_eq!(held.started, []);
    assert_eq!(
        taken(&held),
        LeftOutReason::Taken {
            workspace: handed.build
        }
    );
    assert_eq!(held_again.started, []);
    assert_eq!(
        taken(&held_again),
        LeftOutReason::Taken {
            workspace: third.workspace
        }
    );
    assert!(handed.live(handed.build) && handed.live(third.workspace));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_implement_workspace_that_took_over_from_triage_stays_once_its_ticket_moved() {
    let handed = handed_over().await;
    handed.tick().await;
    listed(&handed.fixture, "Done");
    handed.fixture.at(Handed::NOW + MINUTE);

    let report = run_to_end(&handed.fixture, "build").await;
    handed.fixture.tick(Handed::NOW + 2 * MINUTE).await;

    assert_eq!(report.left_out, []);
    assert!(handed.live(handed.build));
}
