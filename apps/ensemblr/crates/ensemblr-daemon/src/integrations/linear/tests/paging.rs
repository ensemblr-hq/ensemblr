//! Lists Linear cuts at a page: an issue's comments read past their first
//! page, and metadata that says when a table goes on.

use ensemblr_control::Op;
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_core::modes::SessionModes;
use serde_json::json;

use ensemblr_protocol::{IntegrationsResponse, Response};

use super::{R, handle, run, sign_in, world};
use crate::integrations::linear;
use crate::shared::Shared;

/// The issues [`linear::backlog`] of `shared` lists.
pub(super) fn backlog(shared: &Shared) -> Vec<TrackerIssue> {
    linear::backlog(shared)
        .into_iter()
        .map(|(issue, _)| issue)
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issues_comments_past_its_detail_page_are_read_too() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.comment_on("a-1", 170);
    let acme = sign_in(shared, &fake, "org-a").await;
    let origin = fixture.root(SessionModes::OFF);

    let read = run(
        shared,
        &origin,
        Op::LinearGetIssue,
        json!({"issueId": "ENG-1", "accountId": acme.to_string()}),
    )
    .await;

    assert_eq!(read["status"], "ok", "{read}");
    // Every comment was read; the agent's payload budget keeps the newest.
    let comments = read["issue"]["comments"].as_array().unwrap();
    let omitted = read["omittedComments"].as_u64().unwrap();
    assert_eq!(
        u64::try_from(comments.len()).unwrap() + omitted,
        170,
        "{read}"
    );
    assert_eq!(comments.last().unwrap()["body"], "170");
    let pages = fake
        .requests()
        .iter()
        .filter(|request| request.operation.as_deref() == Some("IssueComments"))
        .map(|request| request.variables["after"].clone())
        .collect::<Vec<_>>();
    assert_eq!(pages, [json!("50"), json!("150")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn metadata_says_truncated_when_a_table_goes_on_past_its_page() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.more_labels("org-a");
    let acme = sign_in(shared, &fake, "org-a").await;
    let bolt = sign_in(shared, &fake, "org-b").await;
    let origin = fixture.root(SessionModes::OFF);
    let metadata = |account: String| {
        run(
            shared,
            &origin,
            Op::LinearGetMetadata,
            json!({"accountId": account}),
        )
    };

    let whole = metadata(bolt.to_string()).await;
    let cut = metadata(acme.to_string()).await;

    assert_eq!(whole["status"], "ok", "{whole}");
    assert_eq!(whole["truncated"], false, "{whole}");
    assert_eq!(whole["teams"][0]["key"], "ENG", "{whole}");
    assert_eq!(cut["truncated"], true, "{cut}");
}

/// The detail of `ENG-1` as the Issues view reads it: whether more comments
/// follow the ones read.
async fn comments_incomplete(
    shared: &std::sync::Arc<Shared>,
    account: ensemblr_core::integrations::LinearAccountId,
) -> bool {
    let Response::Integrations(IntegrationsResponse::Issue { detail }) = handle(
        shared,
        R::Issue {
            account: Some(ensemblr_core::integrations::TrackerAccountRef::Linear(
                account,
            )),
            issue: "a-1".to_owned(),
        },
    )
    .await
    .unwrap() else {
        panic!("expected an issue");
    };
    detail.comments_incomplete
}

/// A detail says more comments follow only when the paging stopped before
/// Linear ran out of them.
#[tokio::test(flavor = "multi_thread")]
async fn a_detail_says_more_comments_follow_only_when_the_paging_stopped_short() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.comment_on("a-1", 170);
    let acme = sign_in(shared, &fake, "org-a").await;

    assert!(!comments_incomplete(shared, acme).await);

    fake.comment_on("a-1", 2_000);
    assert!(comments_incomplete(shared, acme).await);
}
