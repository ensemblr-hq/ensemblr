//! Which issues a description's closing lines may close, against the fake
//! Linear and Kaneo.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::integrations::{
    IssueLink, KaneoIssueId, KaneoIssueRef, KaneoOrganizationId, KaneoProjectId, LinearIssueId,
    LinearIssueRef, LinearOrganizationId, LinearTeamId, LinkKind, LinkTracker,
};
use ensemblr_core::review::closing::ClosingFate::{
    self, AlreadyDone, Ambiguous, Completes, Failed, NotFound, OutOfScope, OverLimit,
};
use ensemblr_core::review::closing::{ClosingIssues, ClosingReason};
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue};
use ensemblr_core::{ProjectId, Tracker};
use ensemblr_kaneo::fake::{Failure as KaneoFailure, FakeKaneo};
use ensemblr_linear::fake::{Failure, FakeLinear};
use serde_json::{Value, json};
use tokio::time::Instant;

use super::{Plan, Scope, close, plan};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::integrations::kaneo::tests::{connect, fake as kaneo_fake};
use crate::integrations::linear::tests::{sign_in, world};
use crate::integrations::links::tests::{damage, pick};

/// Returns a deadline only a hang reaches.
fn later() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

/// Returns the name and fate of each further issue of `plan`, in order.
fn fates(plan: &Plan) -> Vec<(&str, ClosingFate)> {
    plan.issues
        .issues
        .iter()
        .map(|issue| (issue.name.as_str(), issue.fate))
        .collect()
}

/// Returns the fixture's Project and the folder its checkout is in.
fn project_of(fixture: &Fixture) -> (ProjectId, PathBuf) {
    let records = fixture.shared.state.records();
    let project = records.workspaces[&fixture.workspace].workspace.project;
    (project, records.projects[&project].place.path.clone())
}

/// Returns the scope of the fixture's Project, its Workspace made from
/// `linked`.
fn scope(fixture: &Fixture, linked: Option<LinkedIssue>) -> Scope {
    let (project, root) = project_of(fixture);
    Scope {
        project,
        root,
        linked,
        reads: Arc::default(),
    }
}

/// Writes `text` as the settings of the fixture Project's checkout.
fn settings(fixture: &Fixture, text: &str) {
    let (_, root) = project_of(fixture);
    std::fs::create_dir_all(root.join(".ensemblr")).unwrap();
    std::fs::write(root.join(".ensemblr/settings.toml"), text).unwrap();
}

/// Returns the linked issue `id` of Acme, the fake's `org-a`.
fn linear_linked(id: &str, identifier: &str) -> LinkedIssue {
    LinkedIssue {
        url: format!("https://linear.app/acme/issue/{identifier}"),
        tracker: Tracker::Linear(Box::new(LinearIssueRef {
            organization: LinearOrganizationId::new("org-a"),
            issue: LinearIssueId::new(id),
            identifier: identifier.to_owned(),
            team: LinearTeamId::new("team-a"),
        })),
    }
}

/// A daemon signed in to Acme, whose team the Project's Issue links name.
async fn acme() -> (FakeLinear, Fixture) {
    let (fake, fixture) = world().await;
    sign_in(&fixture.shared, &fake, "org-a").await;
    settings(&fixture, "[linear]\nteams = ['team-a']\n");
    (fake, fixture)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_of_the_issue_links_is_closed_and_a_closed_one_is_left() {
    let (fake, fixture) = acme().await;
    let shared = &fixture.shared;

    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;
    assert_eq!(fates(&planned), [("ENG-2", Completes)]);
    assert_eq!(
        planned.issues.issues[0].url.as_deref(),
        Some("https://linear.app/acme/issue/ENG-2")
    );

    let done = close(shared, planned, later()).await;
    assert_eq!(done.issues[0].fate, Completes);
    assert_eq!(fake.state_of("a-2").as_deref(), Some("completed"));

    let again = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;
    assert_eq!(fates(&again), [("ENG-2", AlreadyDone)]);
    close(shared, again, later()).await;
    let writes = fake
        .requests()
        .iter()
        .filter(|request| request.operation.as_deref() == Some("IssueUpdate"))
        .count();
    assert_eq!(writes, 1, "a done issue is left alone");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_outside_the_links_is_closed_only_as_a_sub_issue_of_the_linked_one() {
    let (fake, fixture) = acme().await;
    let shared = &fixture.shared;
    settings(&fixture, "[linear]\nteams = ['another-team']\n");
    let linked = linear_linked("a-1", "ENG-1");

    let planned = plan(
        shared,
        &scope(&fixture, Some(linked.clone())),
        "Closes ENG-2",
        later(),
    )
    .await;
    assert_eq!(fates(&planned), [("ENG-2", OutOfScope)]);
    close(shared, planned, later()).await;
    assert_eq!(fake.state_of("a-2").as_deref(), Some("backlog"));

    fake.make_sub_issue("a-2", "a-1");
    let planned = plan(
        shared,
        &scope(&fixture, Some(linked)),
        "Closes ENG-2",
        later(),
    )
    .await;
    assert_eq!(fates(&planned), [("ENG-2", Completes)]);
    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;
    assert_eq!(
        fates(&planned),
        [("ENG-2", OutOfScope)],
        "without a linked issue"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_without_links_or_with_an_unreadable_pick_takes_nothing() {
    let (_fake, fixture) = acme().await;
    let shared = &fixture.shared;
    let (project, _) = project_of(&fixture);

    settings(&fixture, "");
    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;
    assert_eq!(fates(&planned), [("ENG-2", OutOfScope)]);

    let link = IssueLink {
        kind: LinkKind::Container,
        id: "team-a".to_owned(),
        name: String::new(),
        teams: Vec::new(),
    };
    pick(shared, project, LinkTracker::Linear, Some(&[link]), 1).await;
    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;
    assert_eq!(fates(&planned), [("ENG-2", Completes)], "the pick counts");
    damage(shared, &project.to_string(), LinkTracker::Linear);
    settings(&fixture, "[linear]\nteams = ['team-a']\n");
    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;
    assert_eq!(fates(&planned), [("ENG-2", OutOfScope)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_linked_issue_is_left_out_however_it_is_written_and_repeats_count_once() {
    let (_fake, fixture) = acme().await;
    let shared = &fixture.shared;
    let linked = linear_linked("a-1", "ENG-1");
    let text = "Closes ENG-1, ENG-2\nCloses eng-2\n\
                Closes https://linear.app/acme/issue/ENG-1/the-title\n\
                Closes https://linear.app/acme/issue/ENG-2/the-title";

    let planned = plan(shared, &scope(&fixture, Some(linked)), text, later()).await;

    assert_eq!(fates(&planned), [("ENG-2", Completes)]);
}

/// Returns a closing line for each of `ENG-n`, `n` among `numbers`.
fn closing_keys(numbers: std::ops::RangeInclusive<u32>) -> String {
    let lines: Vec<String> = numbers.map(|n| format!("Closes ENG-{n}")).collect();
    lines.join("\n") + "\n"
}

#[tokio::test(flavor = "multi_thread")]
async fn only_25_references_count_and_the_others_are_named_up_to_100() {
    let (_fake, fixture) = acme().await;
    let shared = &fixture.shared;
    let text = closing_keys(101..=125) + "Closes ENG-2\n";

    let planned = plan(shared, &scope(&fixture, None), &text, later()).await;

    assert_eq!(planned.issues.issues.len(), 26);
    assert!(
        planned.issues.issues[..25]
            .iter()
            .all(|i| i.fate == NotFound)
    );
    assert_eq!(planned.issues.issues[25].fate, OverLimit);
    assert_eq!(planned.issues.unnamed, 0);

    let many = closing_keys(101..=220);
    let planned = plan(shared, &scope(&fixture, None), &many, later()).await;
    assert_eq!(planned.issues.issues.len(), 100);
    assert_eq!(planned.issues.unnamed, 20);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_two_accounts_know_stays_open_and_a_page_settles_it() {
    let (fake, fixture) = acme().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-b").await;

    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-1", later()).await;
    assert_eq!(fates(&planned), [("ENG-1", Ambiguous)]);

    let page = "Closes https://linear.app/acme/issue/ENG-1/fix-it";
    let planned = plan(shared, &scope(&fixture, None), page, later()).await;
    assert_eq!(fates(&planned), [("ENG-1", Completes)]);

    let elsewhere = "Closes https://example.test/notes";
    let planned = plan(shared, &scope(&fixture, None), elsewhere, later()).await;
    assert_eq!(fates(&planned), [("https://example.test/notes", NotFound)]);
    assert_eq!(planned.issues.issues[0].url, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_that_cant_answer_leaves_the_issue_open() {
    let (fake, fixture) = acme().await;
    let shared = &fixture.shared;
    fake.fail("org-a", Failure::Http500);

    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;

    assert_eq!(fates(&planned), [("ENG-2", Failed)]);
    assert_eq!(
        planned.issues.issues[0].reason,
        Some(ClosingReason::Unreachable)
    );
}

/// Adds the open task `id`, `KAN-number`, to `fake`'s project.
fn task(fake: &FakeKaneo, id: &str, number: u32, status: &str) {
    fake.set(
        &format!("/task/{id}"),
        json!({"id":id,"projectId":"project","number":number,"title":"Task","status":status,
               "priority":"high","createdAt":"2026-01-01",
               "ticketId":format!("KAN-{number}"),"workspaceSlug":"org"}),
    );
}

/// A daemon connected to Kaneo, with `KAN-2` open and `KAN-3` done.
async fn kaneo() -> (FakeKaneo, Fixture) {
    let fake = kaneo_fake().await;
    task(&fake, "t2", 2, "to-do");
    task(&fake, "t3", 3, "done");
    let fixture = Fixture::with_config(|_| {}).await;
    connect(&fixture.shared, &fake).await;
    (fake, fixture)
}

/// Returns the linked Kaneo issue `issue`.
fn kaneo_linked(issue: &str) -> LinkedIssue {
    LinkedIssue {
        url: "https://kaneo.example.test/org/task/KAN-1".to_owned(),
        tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
            organization: KaneoOrganizationId::new("org"),
            issue: KaneoIssueId::new(issue),
            key: "KAN-1".to_owned(),
            project: KaneoProjectId::new("project"),
        })),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn kaneo_issues_close_within_the_links_and_a_done_one_is_left() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    settings(&fixture, "[kaneo]\nprojects = ['kan']\n");
    let text = format!(
        "Closes KAN-2, KAN-3, KAN-9\nCloses {}/org/task/KAN-2",
        fake.endpoints.web
    );

    let planned = plan(shared, &scope(&fixture, None), &text, later()).await;
    assert_eq!(
        fates(&planned),
        [
            ("KAN-2", Completes),
            ("KAN-3", AlreadyDone),
            ("KAN-9", NotFound)
        ]
    );

    let done = close(shared, planned, later()).await;
    assert_eq!(done.issues[0].fate, Completes);
    assert_eq!(fake.column_of("t2").as_deref(), Some("shipped"));
    assert_eq!(fake.column_of("t3").as_deref(), Some("done"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_done_column_kaneo_does_not_mark_final_counts_as_completed() {
    let fake = kaneo_fake().await;
    fake.set(
        "/column/project",
        json!([
            {"id":"d","projectId":"project","name":"Done","slug":"done","position":0,
             "isFinal":false,"createdAt":"x","updatedAt":"x"},
            {"id":"s","projectId":"project","name":"Shipped","slug":"shipped","position":1,
             "isFinal":true,"createdAt":"x","updatedAt":"x"}
        ]),
    );
    task(&fake, "t3", 3, "done");
    let fixture = Fixture::with_config(|_| {}).await;
    connect(&fixture.shared, &fake).await;
    settings(&fixture, "[kaneo]\nprojects = ['kan']\n");
    let shared = &fixture.shared;

    let planned = plan(shared, &scope(&fixture, None), "Closes KAN-3", later()).await;
    assert_eq!(fates(&planned), [("KAN-3", AlreadyDone)]);
    let linked = kaneo_linked("t3");
    let done = shared
        .review
        .merge
        .closer(&linked)
        .complete(shared, &linked)
        .await;
    assert_eq!(done.unwrap(), IssueCloseOut::AlreadyDone);
    assert_eq!(fake.column_of("t3").as_deref(), Some("done"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_sub_task_of_the_linked_issue_is_closed_outside_the_links() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    let linked = kaneo_linked("issue");

    let planned = plan(
        shared,
        &scope(&fixture, Some(linked.clone())),
        "Closes KAN-2",
        later(),
    )
    .await;
    assert_eq!(fates(&planned), [("KAN-2", OutOfScope)]);

    fake.set(
        "/task-relation",
        json!([{"id":"r","sourceTaskId":"issue","targetTaskId":"t2",
                "relationType":"subtask","createdAt":"2026-01-01"}]),
    );
    let planned = plan(
        shared,
        &scope(&fixture, Some(linked)),
        "Closes KAN-2",
        later(),
    )
    .await;
    assert_eq!(fates(&planned), [("KAN-2", Completes)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_linear_and_in_kaneo_stays_open() {
    let (_fake, fixture) = acme().await;
    let shared = &fixture.shared;
    let kaneo = kaneo_fake().await;
    kaneo.set(
        "/project",
        json!([{"id":"project","workspaceId":"org","slug":"ENG","name":"Project",
                "createdAt":"2026-01-01","position":0,"lastTaskNumber":2}]),
    );
    kaneo.set(
        "/task/t2",
        json!({"id":"t2","projectId":"project","number":2,"title":"Task","status":"to-do",
               "priority":"high","createdAt":"2026-01-01","ticketId":"ENG-2",
               "workspaceSlug":"org"}),
    );
    connect(shared, &kaneo).await;

    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;

    assert_eq!(fates(&planned), [("ENG-2", Ambiguous)]);
}

/// Returns the fate and reason of each of `issues`.
fn outcomes(issues: &ClosingIssues) -> Vec<(ClosingFate, Option<ClosingReason>)> {
    issues
        .issues
        .iter()
        .map(|issue| (issue.fate, issue.reason))
        .collect()
}

/// Returns how many of `fake`'s requests after the first `before` contain
/// `part`.
fn asked(fake: &FakeKaneo, before: usize, part: &str) -> usize {
    fake.requests()[before..]
        .iter()
        .filter(|request| request.contains(part))
        .count()
}

/// Makes each of `KAN-101` to `KAN-125` an open sub-task of the task `issue`,
/// and returns a closing line for each.
fn sub_tasks(fake: &FakeKaneo) -> String {
    let relations = (101..=125)
        .map(|n| {
            task(fake, &format!("s{n}"), n, "to-do");
            json!({"id":format!("r{n}"),"sourceTaskId":"issue","targetTaskId":format!("s{n}"),
                   "relationType":"subtask","createdAt":"2026-01-01"})
        })
        .collect();
    fake.set("/task-relation", Value::Array(relations));
    (101..=125).fold(String::new(), |text, n| text + &format!("Closes KAN-{n}\n"))
}

#[tokio::test(flavor = "multi_thread")]
async fn twenty_five_kaneo_sub_tasks_are_previewed_and_closed_in_one_request_window() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    let text = sub_tasks(&fake);
    let linked = kaneo_linked("issue");
    plan(shared, &scope(&fixture, None), "Closes KAN-2", later()).await;
    let before = fake.requests().len();

    plan(
        shared,
        &scope(&fixture, Some(linked.clone())),
        &text,
        later(),
    )
    .await;
    let planned = plan(shared, &scope(&fixture, Some(linked)), &text, later()).await;
    let done = close(shared, planned, later()).await;

    assert_eq!(outcomes(&done), [(Completes, None); 25]);
    assert_eq!(asked(&fake, before, "/task-relation/"), 2, "once a plan");
    assert_eq!(asked(&fake, before, "PATCH "), 25);
    assert_eq!(asked(&fake, before, "/column/"), 2, "once a plan");
    assert_eq!(asked(&fake, before, "GET /task/s"), 0);
    assert!(fake.requests().len() < 100, "{}", fake.requests().len());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_the_request_limit_refuses_is_made_again() {
    let (fake, fixture) = kaneo().await;
    settings(&fixture, "[kaneo]\nprojects = ['kan']\n");
    let planned = plan(
        &fixture.shared,
        &scope(&fixture, None),
        "Closes KAN-2",
        later(),
    )
    .await;
    fake.fail(KaneoFailure::RateLimitedFor(3));
    let before = fake.requests().len();
    let shared = Arc::clone(&fixture.shared);
    let closing = tokio::spawn(async move { close(&shared, planned, later()).await });

    while asked(&fake, before, "PATCH ") == 0 && !closing.is_finished() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    fake.heal();

    assert_eq!(outcomes(&closing.await.unwrap()), [(Completes, None)]);
    assert_eq!(fake.column_of("t2").as_deref(), Some("shipped"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_whose_turn_comes_after_the_deadline_stays_open_and_says_so() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    settings(&fixture, "[kaneo]\nprojects = ['kan']\n");
    let planned = plan(shared, &scope(&fixture, None), "Closes KAN-2", later()).await;
    let before = fake.requests().len();

    let done = close(shared, planned, Instant::now()).await;

    assert_eq!(outcomes(&done), [(Failed, Some(ClosingReason::TimedOut))]);
    assert_eq!(asked(&fake, before, "PATCH "), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_limit_that_outlasts_the_deadline_is_the_reason() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    settings(&fixture, "[kaneo]\nprojects = ['kan']\n");
    let planned = plan(shared, &scope(&fixture, None), "Closes KAN-2", later()).await;
    fake.fail(KaneoFailure::RateLimitedFor(60));

    let soon = Instant::now() + Duration::from_secs(1);
    let done = close(shared, planned, soon).await;

    assert_eq!(
        outcomes(&done),
        [(Failed, Some(ClosingReason::RateLimited))]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_that_fails_or_has_no_account_says_why() {
    let (fake, fixture) = acme().await;
    let shared = &fixture.shared;

    let planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;
    fake.fail("org-a", Failure::Http500);
    let done = close(shared, planned, later()).await;
    assert_eq!(
        outcomes(&done),
        [(Failed, Some(ClosingReason::Unreachable))]
    );
    fake.heal("org-a");

    let mut planned = plan(shared, &scope(&fixture, None), "Closes ENG-2", later()).await;
    let Tracker::Linear(reference) = &mut planned.close[0].1.tracker else {
        panic!("not Linear's");
    };
    reference.organization = LinearOrganizationId::new("org-gone");
    let done = close(shared, planned, later()).await;
    assert_eq!(
        outcomes(&done),
        [(Failed, Some(ClosingReason::NotConnected))]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_made_after_the_last_sync_is_looked_for_once_a_plan() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    settings(&fixture, "[kaneo]\nprojects = ['new']\n");
    plan(shared, &scope(&fixture, None), "Closes KAN-2", later()).await;
    let before = fake.requests().len();
    let planned = plan(
        shared,
        &scope(&fixture, None),
        "Closes ENG-9, ENG-8",
        later(),
    )
    .await;
    assert_eq!(fates(&planned), [("ENG-9", NotFound), ("ENG-8", NotFound)]);
    assert_eq!(asked(&fake, before, "GET /project?"), 1);
    assert_eq!(asked(&fake, before, "/column/"), 0, "no sync");

    fake.set(
        "/project",
        json!([
            {"id":"project","workspaceId":"org","slug":"KAN","name":"Project",
             "createdAt":"2026-01-01","position":0,"lastTaskNumber":1},
            {"id":"late","workspaceId":"org","slug":"NEW","name":"Late",
             "createdAt":"2026-01-02","position":1,"lastTaskNumber":1}
        ]),
    );
    fake.set(
        "/column/late",
        json!([{"id":"f","projectId":"late","name":"Done","slug":"done","position":0,
                "isFinal":true,"createdAt":"x","updatedAt":"x"}]),
    );
    fake.set(
        "/task/n1",
        json!({"id":"n1","projectId":"late","number":1,"title":"Task","status":"to-do",
               "priority":"high","createdAt":"2026-01-02","ticketId":"NEW-1",
               "workspaceSlug":"org"}),
    );

    let planned = plan(shared, &scope(&fixture, None), "Closes NEW-1", later()).await;

    assert_eq!(fates(&planned), [("NEW-1", Completes)]);
}

/// Returns a column of the fake's one project.
fn column(id: &str, slug: &str, position: u32, is_final: bool) -> Value {
    json!({"id":id,"projectId":"project","name":slug,"slug":slug,"position":position,
           "isFinal":is_final,"createdAt":"x","updatedAt":"x"})
}

#[tokio::test(flavor = "multi_thread")]
async fn a_column_marked_final_after_the_last_sync_counts_and_is_written_to() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    settings(&fixture, "[kaneo]\nprojects = ['kan']\n");
    task(&fake, "t4", 4, "live");
    fake.set(
        "/column/project",
        json!([
            column("todo", "to-do", 0, false),
            column("l", "live", 1, true),
            column("first", "shipped", 3, true)
        ]),
    );

    let planned = plan(
        shared,
        &scope(&fixture, None),
        "Closes KAN-4, KAN-2",
        later(),
    )
    .await;
    assert_eq!(
        fates(&planned),
        [("KAN-4", AlreadyDone), ("KAN-2", Completes)]
    );
    close(shared, planned, later()).await;

    assert_eq!(fake.column_of("t4").as_deref(), Some("live"));
    assert_eq!(fake.column_of("t2").as_deref(), Some("live"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_finished_while_the_request_limit_is_waited_out_is_left_alone() {
    let (fake, fixture) = kaneo().await;
    settings(&fixture, "[kaneo]\nprojects = ['kan']\n");
    let planned = plan(
        &fixture.shared,
        &scope(&fixture, None),
        "Closes KAN-2",
        later(),
    )
    .await;
    fake.fail(KaneoFailure::RateLimitedFor(3));
    let before = fake.requests().len();
    let shared = Arc::clone(&fixture.shared);
    let closing = tokio::spawn(async move { close(&shared, planned, later()).await });

    while asked(&fake, before, "PATCH ") == 0 && !closing.is_finished() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    task(&fake, "t2", 2, "done");
    fake.heal();

    assert_eq!(outcomes(&closing.await.unwrap()), [(AlreadyDone, None)]);
    assert_eq!(asked(&fake, before, "PATCH "), 1);
    assert_eq!(fake.column_of("t2").as_deref(), Some("done"));
}

#[tokio::test(start_paused = true)]
async fn no_attempt_is_made_once_the_deadline_has_passed() {
    let mut calls = 0;
    let deadline = Instant::now() + Duration::from_secs(4);
    let refused = super::past_limit(deadline, || {
        calls += 1;
        std::future::ready(Err::<(), _>(ClosingReason::RateLimited))
    });
    let late = tokio::time::advance(Duration::from_secs(10));

    let (answer, ()) = tokio::join!(refused, late);

    assert_eq!(answer, Err(ClosingReason::RateLimited));
    assert_eq!(calls, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slug_changed_since_the_last_sync_is_looked_for() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    settings(&fixture, "[kaneo]\nprojects = ['new']\n");
    plan(shared, &scope(&fixture, None), "Closes KAN-2", later()).await;
    fake.set(
        "/project",
        json!([{"id":"project","workspaceId":"org","slug":"NEW","name":"Project",
                "createdAt":"2026-01-01","position":0,"lastTaskNumber":2}]),
    );
    fake.set(
        "/task/t2",
        json!({"id":"t2","projectId":"project","number":2,"title":"Task","status":"to-do",
               "priority":"high","createdAt":"2026-01-01","ticketId":"NEW-2",
               "workspaceSlug":"org"}),
    );

    let planned = plan(shared, &scope(&fixture, None), "Closes NEW-2", later()).await;

    assert_eq!(fates(&planned), [("NEW-2", Completes)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_without_a_done_column_is_the_reason() {
    let (fake, fixture) = kaneo().await;
    let shared = &fixture.shared;
    settings(&fixture, "[kaneo]\nprojects = ['kan']\n");
    fake.set(
        "/column/project",
        json!([column("todo", "to-do", 0, false)]),
    );

    let planned = plan(shared, &scope(&fixture, None), "Closes KAN-2", later()).await;
    let before = fake.requests().len();
    let done = close(shared, planned, later()).await;

    assert_eq!(
        outcomes(&done),
        [(Failed, Some(ClosingReason::NoDoneState))]
    );
    assert_eq!(asked(&fake, before, "PATCH "), 0);
}
