//! A batch block's start step by step (ADR 0281): every issue of the batch is
//! recorded, left out and settled with the others.

use ensemblr_core::{BranchName, SessionId, Source, WorkspaceId};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use ensemblr_protocol::{
    AutomationRunView, LeftOutReason, NewSession, PickedUpState, PickupReport, Request, RunOutcome,
    SessionState, StartProblem,
};

use super::fixture::{Fixture, git, name};
use super::pickup::{
    DONE, PICKUP, ended, entry, from_issues, labelled, leave_running, pause_at, picking,
    picking_with, playing, ready, run, stored, wait_until_sent,
};
use super::pickup_starts::by_hand;
use crate::PATIENCE;
use crate::automation::pickup::{active, holds_an_issue};
use crate::automation::{engine, store};
use crate::config::Config;
use crate::workspaces::{self, pause::PauseAt};

/// A batch block, `build`, of the label `Ready`.
const BATCH: &str =
    "[automations.build]\nevery = \"1m\"\nissues = \"Ready\"\nprompt = \"/build\"\nbatch = true\n";

/// The identifiers of the issues `report` started.
fn started(report: &PickupReport) -> Vec<&str> {
    let started = report.started.iter();
    started
        .map(|picked| picked.issue.identifier.as_str())
        .collect()
}

/// The identifier of each issue `report` left out, with the reason.
fn left_out(report: &PickupReport) -> Vec<(&str, &LeftOutReason)> {
    let left = report.left_out.iter();
    left.map(|left| (left.issue.identifier.as_str(), &left.reason))
        .collect()
}

/// The states of the starts in `report`.
fn states(report: &PickupReport) -> Vec<PickedUpState> {
    let started = report.started.iter();
    started.map(|picked| picked.state.clone()).collect()
}

/// The live Workspaces made for a batch.
fn of_batches(fixture: &Fixture) -> Vec<WorkspaceId> {
    let records = fixture.shared.state.records();
    records
        .workspaces
        .values()
        .filter(|entry| !entry.workspace.issues.is_empty())
        .map(|entry| entry.workspace.id)
        .collect()
}

/// Waits until `session` has been sent its message and its turn is over.
async fn wait_idle(fixture: &Fixture, session: SessionId) {
    wait_until_sent(fixture, session).await;
    let idle = async {
        while fixture
            .shared
            .live
            .hub
            .session(session)
            .is_none_or(|feed| feed.summary().state != SessionState::Idle)
            || !active(&fixture.shared, fixture.project).is_empty()
        {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(PATIENCE, idle)
        .await
        .expect("the turn ends");
}

/// Runs a batch of two issues and turns its automation off while its start is
/// held at `at`. Returns the fixture and the run as it ended, with its report.
async fn turned_off_at(at: PauseAt) -> (Fixture, AutomationRunView, PickupReport) {
    let fixture = picking(BATCH).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    fixture.enable_declared("build").await;
    let held = pause_at(&fixture, at);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    store::disable(
        &mut fixture.shared.state.store(),
        fixture.project,
        name("build"),
    )
    .unwrap();
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;
    (fixture, run, report)
}

#[tokio::test(flavor = "multi_thread")]
async fn one_session_in_one_workspace_takes_every_free_issue() {
    let journal = FakeJournal::default();
    let kept = journal.clone();
    let fixture = picking_with(BATCH, move |config| Config {
        fake: Some(FakeConfig {
            journal: Some(kept),
            ..playing(DONE)
        }),
        ..config
    })
    .await;
    ready(&fixture, &[(1, "One"), (3, "Three"), (2, "Leaked token")]);
    let held = by_hand(&fixture).await;

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(started(&report), ["#2", "#3"]);
    assert_eq!(
        left_out(&report),
        [("#1", &LeftOutReason::Taken { workspace: held })]
    );
    let first = &report.started[0];
    for picked in &report.started {
        assert_eq!(picked.state, PickedUpState::Started);
        assert_eq!(
            (picked.workspace, picked.session),
            (first.workspace, first.session)
        );
    }
    assert_eq!(of_batches(&fixture), [first.workspace]);
    let (workspace, folder) = {
        let records = fixture.shared.state.records();
        let entry = &records.workspaces[&first.workspace];
        (entry.workspace.clone(), entry.place.slug.clone())
    };
    assert_eq!(workspace.source, Source::DefaultBranch);
    assert_eq!(workspace.sessions.len(), 1);
    assert_eq!(
        workspace.name.as_str(),
        format!("build {}", folder.replace('-', " "))
    );
    assert!(
        workspace
            .branch
            .as_str()
            .ends_with(&format!("build-{folder}")),
        "{workspace:?}"
    );
    assert_eq!(workspace.base.expect("a Base branch").as_str(), "main");
    let urls: Vec<_> = workspace.issues.iter().map(|issue| &issue.url).collect();
    assert_eq!(
        urls,
        [
            "https://github.com/o/r/issues/2",
            "https://github.com/o/r/issues/3"
        ]
    );

    wait_idle(&fixture, first.session).await;
    let sent: Vec<String> = journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 1);
    let message = "/build https://github.com/o/r/issues/2 https://github.com/o/r/issues/3";
    assert_eq!(sent[0].lines().next(), Some(message), "{}", sent[0]);
    assert_eq!(sent[0].matches("<attached_link").count(), 2, "{}", sent[0]);
    assert!(!sent[0].to_lowercase().contains("leaked"), "{}", sent[0]);

    labelled(&fixture, 2, &["building"]);
    assert!(
        holds_an_issue(&fixture.shared, None).await,
        "#3 is still ready"
    );
    labelled(&fixture, 3, &["building"]);
    assert!(!holds_an_issue(&fixture.shared, None).await);
}

/// Runs `block` on one issue, archives its Workspace with its branch deleted and
/// runs it again. Returns the branch of each run's Workspace.
async fn branches_of_two_runs(block: &str) -> [BranchName; 2] {
    let settings = format!("[git]\ndelete_local_branch_on_archive = true\n\n{block}");
    let fixture = picking(&settings).await;
    let branch_of = |workspace| {
        let records = fixture.shared.state.records();
        records.workspaces[&workspace].workspace.branch.clone()
    };
    ready(&fixture, &[(1, "One")]);
    let (_, report) = run(&fixture).await;
    let first = report.started[0].clone();
    wait_idle(&fixture, first.session).await;
    let archived = branch_of(first.workspace);
    workspaces::archive(&fixture.shared, first.workspace)
        .await
        .unwrap();
    let branches = git(&fixture.users_checkout(), &["branch", "--list"]);
    assert!(!branches.contains(archived.as_str()), "{branches}");

    fixture.run_now("build").await.unwrap();
    let (_, report) = ended(&fixture).await;
    [archived, branch_of(report.started[0].workspace)]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pickup_never_takes_the_branch_an_archived_workspace_deleted() {
    for block in [BATCH, PICKUP] {
        let [archived, next] = branches_of_two_runs(block).await;

        assert_ne!(archived, next, "{block}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_taken_while_git_runs_makes_nothing_and_the_others_wait() {
    let fixture = picking(BATCH).await;
    ready(&fixture, &[(1, "One"), (2, "Two"), (3, "Three")]);
    fixture.enable_declared("build").await;
    let held = pause_at(&fixture, PauseAt::AfterMake);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    let made = by_hand(&fixture).await;
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started, []);
    assert_eq!(
        left_out(&report),
        [
            ("#1", &LeftOutReason::Taken { workspace: made }),
            ("#2", &LeftOutReason::OverLimit),
            ("#3", &LeftOutReason::OverLimit),
        ]
    );
    assert_eq!(of_batches(&fixture), []);
    assert_eq!(from_issues(&fixture), [made]);

    fixture.run_now("build").await.unwrap();
    let (_, next) = ended(&fixture).await;
    assert_eq!(started(&next), ["#2", "#3"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_holds_at_most_twenty_issues() {
    let fixture = picking(BATCH).await;
    let issues: Vec<(u64, &str)> = (1..=21).map(|number| (number, "One")).collect();
    ready(&fixture, &issues);

    let (_, report) = run(&fixture).await;

    let expected: Vec<String> = (1..=20).map(|number| format!("#{number}")).collect();
    assert_eq!(started(&report), expected);
    assert_eq!(left_out(&report), [("#21", &LeftOutReason::OverLimit)]);
    assert_eq!(of_batches(&fixture).len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_off_between_the_workspace_and_its_session_fails_every_issue() {
    let (_fixture, run, report) = turned_off_at(PauseAt::AfterRecord).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    let why = StartProblem::Interrupted;
    let not_started = PickedUpState::NotStarted { why };
    assert_eq!(states(&report), [not_started.clone(), not_started]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_off_before_the_workspace_is_recorded_leaves_no_start() {
    let (fixture, run, report) = turned_off_at(PauseAt::AfterMake).await;

    assert_eq!(run.outcome, RunOutcome::Cancelled);
    assert_eq!(report.started, []);
    assert_eq!(of_batches(&fixture), []);
    let worktrees = git(&fixture.users_checkout(), &["worktree", "list"]);
    assert_eq!(worktrees.lines().count(), 2, "{worktrees}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_daemons_batch_is_settled_issue_by_issue() {
    let fixture = picking(BATCH).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    let (_, report) = run(&fixture).await;
    let sent = report.started[0].clone();
    wait_idle(&fixture, sent.session).await;
    let id = || uuid::Uuid::now_v7();
    let (unmade, unopened) = (WorkspaceId::from_uuid(id()), SessionId::from_uuid(id()));
    let batch = |workspace, session| (1..=2).map(move |number| entry(number, workspace, session));
    let before = leave_running(&fixture, batch(unmade, unopened).collect());
    let between = leave_running(&fixture, batch(sent.workspace, unopened).collect());
    let after = leave_running(&fixture, batch(sent.workspace, sent.session).collect());

    engine::sweep(&fixture.shared);

    let report = |run| stored(&fixture, run).pickup.unwrap();
    assert_eq!(report(before).started, []);
    assert_eq!(
        left_out(&report(before)),
        [
            ("#1", &LeftOutReason::Interrupted),
            ("#2", &LeftOutReason::Interrupted)
        ]
    );
    let why = StartProblem::Interrupted;
    let not_started = PickedUpState::NotStarted { why };
    assert_eq!(states(&report(between)), [not_started.clone(), not_started]);
    assert_eq!(stored(&fixture, between).outcome, RunOutcome::Failed);
    assert_eq!(
        states(&report(after)),
        [PickedUpState::Started, PickedUpState::Started]
    );
}

/// Checks that replay retains pickup provenance when Session startup failed.
#[tokio::test(flavor = "multi_thread")]
async fn pickup_name_survives_restart_without_a_session() {
    let (fixture, _, report) = turned_off_at(PauseAt::AfterRecord).await;
    let workspace = report.started[0].workspace;
    assert!(
        fixture.shared.state.records().workspaces[&workspace]
            .workspace
            .sessions
            .is_empty()
    );
    let restarted = crate::shared::Shared::open(
        Config::new(ensemblr_core::paths::Places::under(
            &fixture.temp.path().join("dirs"),
        ))
        .without_file_watching(),
    )
    .unwrap();
    let ensemblr_protocol::Response::Workspaces { workspaces, .. } =
        workspaces::list(&restarted, Some(fixture.project), false)
    else {
        panic!("workspace list")
    };
    let summary = workspaces
        .iter()
        .find(|summary| summary.id == workspace)
        .unwrap();
    let pickup = summary
        .pickup
        .as_ref()
        .expect("persisted pickup without a Session");
    assert_eq!(pickup.automation, name("build"));
    assert_eq!(pickup.issues.len(), 2);
    assert!(pickup.released, "it holds no issue");
}

/// Waits until the list the daemon publishes says `released` of the batch in
/// `workspace`.
///
/// # Panics
///
/// When it doesn't within [`PATIENCE`].
async fn published_released(fixture: &Fixture, workspace: WorkspaceId, released: bool) {
    let said = || {
        let summaries = fixture.shared.live.hub.summaries();
        summaries
            .into_iter()
            .find(|summary| summary.id == workspace)
            .and_then(|summary| summary.pickup)
            .is_some_and(|pickup| pickup.released == released)
    };
    tokio::time::timeout(PATIENCE, async {
        while !said() {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the published list says it");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interrupted_batch_is_published_as_released_until_a_session_opens() {
    let (fixture, _, report) = turned_off_at(PauseAt::AfterRecord).await;
    let workspace = report.started[0].workspace;
    published_released(&fixture, workspace, true).await;

    let opened = Request::StartSession(NewSession {
        workspace,
        id: None,
        model: None,
        thinking: None,
        prompt: None,
        prompt_id: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    });
    crate::ops::answer(&fixture.shared, opened).await.unwrap();

    published_released(&fixture, workspace, false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn batch_history_survives_workspace_removal() {
    let fixture = picking(BATCH).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    let (run, report) = run(&fixture).await;
    let first = &report.started[0];
    wait_idle(&fixture, first.session).await;
    workspaces::archive(&fixture.shared, first.workspace)
        .await
        .unwrap();
    workspaces::delete(&fixture.shared, first.workspace)
        .await
        .unwrap();
    let answer = fixture
        .request(ensemblr_protocol::AutomationRequest::Runs {
            project: fixture.project,
            automation: name("build"),
            before: None,
        })
        .await;
    let ensemblr_protocol::AutomationResponse::Runs { runs, .. } = answer.unwrap() else {
        panic!("expected a history page");
    };
    let kept = runs.iter().find(|kept| kept.id == run.id).unwrap();
    assert_eq!(kept.pickup.as_ref(), Some(&report));
    assert!(
        !fixture
            .shared
            .state
            .records()
            .workspaces
            .contains_key(&first.workspace)
    );
}
