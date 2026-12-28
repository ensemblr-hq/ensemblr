//! A merge closes the further issues its description's closing lines name
//! (ADR 0300): each once, whoever merges, and one that fails stops no other.

use std::str::FromStr as _;
use std::sync::Arc;

use ensemblr_core::integrations::{
    KaneoIssueId, KaneoIssueRef, KaneoOrganizationId, KaneoProjectId, LinearIssueId,
    LinearIssueRef, LinearOrganizationId, LinearTeamId,
};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::closing::ClosingFate::{AlreadyDone, Completes, Failed, NotFound};
use ensemblr_core::review::closing::{ClosingFate, ClosingIssues};
use ensemblr_core::review::events::CloseOut;
use ensemblr_core::review::merge::{
    IssueCloseOut, LinkedIssue, MergeMethod, MergeOrigin, MergeOutcome,
};
use ensemblr_core::{Source, Tracker};
use ensemblr_kaneo::fake::FakeKaneo;
use ensemblr_linear::fake::{FakeLinear, Issue, org};
use serde_json::json;

use super::{Closing, LinkedIssueCloser, close_out, merge, preview};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::integrations::kaneo::tests::{connect, fake as kaneo_fake};
use crate::integrations::linear::tests::sign_in;
use crate::integrations::tracker::AccountCloser;
use crate::review::forge::fixture::{World, git};
use crate::review::forge::refresh;
use crate::shared::Shared;

/// Returns the name and fate of each of `issues`, in order.
fn fates(issues: &ClosingIssues) -> Vec<(&str, ClosingFate)> {
    issues
        .issues
        .iter()
        .map(|issue| (issue.name.as_str(), issue.fate))
        .collect()
}

/// Makes `linked` the issue the Workspace `fixture` holds came from.
fn made_from(fixture: &Fixture, url: &str, tracker: Tracker) {
    let mut records = fixture.shared.state.records_mut();
    let entry = records.workspaces.get_mut(&fixture.workspace).unwrap();
    entry.workspace.source = Source::Issue {
        title: "The master".to_owned(),
        url: url.to_owned(),
        tracker,
    };
}

/// Closes out pull request `number` of `fixture`'s Workspace, `description`
/// being its own.
async fn closed(
    fixture: &Fixture,
    number: u64,
    description: &str,
    origin: MergeOrigin,
) -> CloseOut {
    close_out(
        &fixture.shared,
        fixture.workspace,
        number,
        description.to_owned(),
        origin,
    )
    .await
    .unwrap()
}

/// A daemon signed in to Acme, its Workspace made from `ENG-1`, with four
/// open sub-issues, `ENG-2` to `ENG-5`, and a canceled one, `ENG-6`. No Issue
/// links, so only the sub-issue rule reaches them.
async fn linear_master() -> (FakeLinear, Fixture) {
    let fake = FakeLinear::start().await.unwrap();
    let issues = (1..=6)
        .map(|n| Issue {
            id: format!("a-{n}"),
            identifier: format!("ENG-{n}"),
            team_id: "team-a".to_owned(),
            title: format!("Work {n}"),
            state_type: if n == 6 { "canceled" } else { "started" }.to_owned(),
            updated_at: "2026-10-01T00:00:00.000Z".to_owned(),
            ..Issue::default()
        })
        .collect();
    fake.seed(org("org-a", "Acme", "team-a", issues));
    let endpoints = fake.endpoints();
    let fixture = Fixture::with_config(|config| config.integrations.linear = Some(endpoints)).await;
    sign_in(&fixture.shared, &fake, "org-a").await;
    for n in 2..=6 {
        fake.make_sub_issue(&format!("a-{n}"), "a-1");
    }
    let tracker = Tracker::Linear(Box::new(LinearIssueRef {
        organization: LinearOrganizationId::new("org-a"),
        issue: LinearIssueId::new("a-1"),
        identifier: "ENG-1".to_owned(),
        team: LinearTeamId::new("team-a"),
    }));
    made_from(&fixture, "https://linear.app/acme/issue/ENG-1", tracker);
    (fake, fixture)
}

/// Returns how many issues `fake` was asked to change.
fn writes(fake: &FakeLinear) -> usize {
    fake.requests()
        .iter()
        .filter(|request| request.operation.as_deref() == Some("IssueUpdate"))
        .count()
}

const MASTER: &str = "Closes ENG-1\nCloses ENG-2\nCloses ENG-3, ENG-4 and ENG-5\nCloses ENG-6\n\
                      Closes https://linear.app/acme/issue/ENG-1/the-master";

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_closes_the_master_and_its_four_sub_issues_once_each() {
    let (fake, fixture) = linear_master().await;

    let done = closed(&fixture, 7, MASTER, MergeOrigin::Button).await;

    assert_eq!(done.issue, IssueCloseOut::Closed);
    assert_eq!(
        fates(&done.further),
        [
            ("ENG-2", Completes),
            ("ENG-3", Completes),
            ("ENG-4", Completes),
            ("ENG-5", Completes),
            ("ENG-6", AlreadyDone),
        ]
    );
    for n in 1..=5 {
        let state = fake.state_of(&format!("a-{n}"));
        assert_eq!(state.as_deref(), Some("completed"), "ENG-{n}");
    }
    assert_eq!(fake.state_of("a-6").as_deref(), Some("canceled"));
    assert_eq!(
        writes(&fake),
        5,
        "the linked issue once, the canceled one not at all"
    );

    let again = closed(&fixture, 7, "Closes ENG-6", MergeOrigin::Observed).await;
    assert_eq!(again, done, "a recorded close-out runs no more");
    assert_eq!(writes(&fake), 5);
}

/// Completes every issue through the accounts but `ENG-3`, which fails.
#[derive(Debug)]
struct Refusing;

impl LinkedIssueCloser for Refusing {
    /// Fails for `ENG-3`; else completes `issue` in `shared`.
    fn complete<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a> {
        if issue.url.ends_with("/ENG-3") {
            return Box::pin(async { Ok(IssueCloseOut::Failed) });
        }
        AccountCloser.complete(shared, issue)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_issue_that_fails_does_not_stop_the_others() {
    let (fake, fixture) = linear_master().await;
    let port: Arc<dyn LinkedIssueCloser> = Arc::new(Refusing);
    fixture.shared.review.merge.set_closers(port.clone(), port);

    let done = closed(&fixture, 7, MASTER, MergeOrigin::Button).await;

    assert_eq!(
        fates(&done.further),
        [
            ("ENG-2", Completes),
            ("ENG-3", Failed),
            ("ENG-4", Completes),
            ("ENG-5", Completes),
            ("ENG-6", AlreadyDone),
        ]
    );
    assert_eq!(
        done.further.issues[1].reason,
        Some(ensemblr_core::review::closing::ClosingReason::Rejected)
    );
    assert_eq!(fake.state_of("a-3").as_deref(), Some("started"));
    assert_eq!(fake.state_of("a-5").as_deref(), Some("completed"));
}

/// A daemon connected to Kaneo, its Workspace made from the open `KAN-1`,
/// with `KAN-2` to `KAN-5` its open sub-tasks. No Issue links, so only the
/// sub-task rule reaches them.
async fn kaneo_master() -> (FakeKaneo, Fixture) {
    let fake = kaneo_fake().await;
    for (id, number) in [("issue", 1), ("t2", 2), ("t3", 3), ("t4", 4), ("t5", 5)] {
        fake.set(
            &format!("/task/{id}"),
            json!({"id":id,"projectId":"project","number":number,"title":"Task",
                   "status":"to-do","priority":"high","createdAt":"2026-01-01",
                   "ticketId":format!("KAN-{number}"),"workspaceSlug":"org"}),
        );
    }
    let relations = ["t2", "t3", "t4", "t5"].map(|child| {
        json!({"id":format!("r-{child}"),"sourceTaskId":"issue","targetTaskId":child,
               "relationType":"subtask","createdAt":"2026-01-01"})
    });
    fake.set("/task-relation", json!(relations));
    let fixture = Fixture::with_config(|_| {}).await;
    connect(&fixture.shared, &fake).await;
    let tracker = Tracker::Kaneo(Box::new(KaneoIssueRef {
        organization: KaneoOrganizationId::new("org"),
        issue: KaneoIssueId::new("issue"),
        key: "KAN-1".to_owned(),
        project: KaneoProjectId::new("project"),
    }));
    let url = format!("{}/org/task/KAN-1", fake.endpoints.web);
    made_from(&fixture, &url, tracker);
    (fake, fixture)
}

#[tokio::test(flavor = "multi_thread")]
async fn kaneo_issues_close_once_each_whoever_merged() {
    for origin in [
        MergeOrigin::Button,
        MergeOrigin::Agent,
        MergeOrigin::Observed,
    ] {
        let (fake, fixture) = kaneo_master().await;

        let done = closed(
            &fixture,
            7,
            "Closes KAN-1, KAN-2, KAN-3, KAN-4, KAN-5",
            origin,
        )
        .await;

        assert_eq!(done.issue, IssueCloseOut::Closed, "{origin:?}");
        assert_eq!(
            fates(&done.further),
            [
                ("KAN-2", Completes),
                ("KAN-3", Completes),
                ("KAN-4", Completes),
                ("KAN-5", Completes),
            ],
            "{origin:?}"
        );
        let patched: Vec<_> = fake
            .requests()
            .into_iter()
            .filter(|request| request.starts_with("PATCH "))
            .collect();
        assert_eq!(patched.len(), 5, "{origin:?}: {patched:?}");
        assert_eq!(
            fake.column_of("t5").as_deref(),
            Some("shipped"),
            "{origin:?}"
        );
    }
}

/// Returns the head of the World's Workspace.
fn head(world: &World) -> CommitId {
    CommitId::from_str(&git(&world.worktree, &["rev-parse", "HEAD"])).unwrap()
}

/// Merges the World's pull request and returns the further issues the answer
/// names.
async fn merged(world: &World) -> ClosingIssues {
    let outcome = merge(
        &world.shared,
        world.workspace,
        MergeMethod::Squash,
        false,
        head(world),
        MergeOrigin::Button,
    )
    .await
    .unwrap();
    let MergeOutcome::Merged { further, .. } = outcome else {
        panic!("{outcome:?}");
    };
    further
}

#[tokio::test]
async fn the_preview_names_the_further_issues_and_closes_nothing() {
    let world = World::new().await;
    world.describe("Closes ENG-9");

    let preview = preview(&world.shared, world.workspace).await.unwrap();

    assert_eq!(fates(&preview.after.further), [("ENG-9", NotFound)]);
    let recorded = world
        .shared
        .review
        .records
        .read(world.workspace, |state| state.closed_out.len());
    assert_eq!(recorded, 0);
}

#[tokio::test]
async fn the_description_read_at_the_merge_counts_not_an_earlier_one() {
    let world = World::new().await;
    world.describe("Closes ENG-8");
    refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();

    world.describe("Closes ENG-9");

    assert_eq!(fates(&merged(&world).await), [("ENG-9", NotFound)]);
}

#[tokio::test]
async fn a_newer_request_on_the_branch_does_not_name_the_issues_of_the_merged_one() {
    let world = World::new().await;
    world.describe("Closes ENG-9");
    let file = |name: String| world.gh.join(name);
    let branch = &world.branch;
    let merged_text = std::fs::read_to_string(file(format!("pr-{branch}.merged.json"))).unwrap();
    std::fs::write(file("pr-7.json".to_owned()), &merged_text).unwrap();
    let mut newer: serde_json::Value = serde_json::from_str(&merged_text).unwrap();
    newer["number"] = 8.into();
    newer["url"] = "https://github.com/octocat/demo/pull/8".into();
    newer["body"] = "Closes ENG-8".into();
    world.write(&format!("pr-{branch}.merged.json"), &newer.to_string());

    assert_eq!(fates(&merged(&world).await), [("ENG-9", NotFound)]);
}

#[tokio::test]
async fn a_pull_request_already_merged_is_read_too() {
    let world = World::new().await;
    world.describe("Closes ENG-9");
    refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    world.merge_on_github();
    std::fs::copy(
        world.gh.join(format!("pr-{}.merged.json", world.branch)),
        world.gh.join(format!("pr-{}.json", world.branch)),
    )
    .unwrap();

    assert_eq!(fates(&merged(&world).await), [("ENG-9", NotFound)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_seen_on_the_forge_reads_the_description_of_that_read() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    world.describe("Closes ENG-9");
    refresh(shared, workspace, false).await.unwrap();
    std::fs::copy(
        world.gh.join(format!("pr-{}.merged.json", world.branch)),
        world.gh.join(format!("pr-{}.json", world.branch)),
    )
    .unwrap();

    refresh(shared, workspace, false).await.unwrap();

    let recorded = async {
        loop {
            let done = shared
                .review
                .records
                .read(workspace, |state| state.closed_out.values().next().cloned());
            if let Some(done) = done {
                return done;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    let done = tokio::time::timeout(crate::PATIENCE, recorded)
        .await
        .unwrap();
    assert_eq!(fates(&done.further), [("ENG-9", NotFound)]);
}
