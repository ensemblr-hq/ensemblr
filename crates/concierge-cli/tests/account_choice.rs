//! `--account`, `concierge account default` and `concierge move` against an
//! in-process daemon signed in to no Account, where everything lives on
//! This Machine only (ADR 0097).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use support::{Harness, text};

#[tokio::test(flavor = "multi_thread")]
async fn the_default_account_is_this_machine_only_without_an_account() {
    let harness = Harness::start("");

    let shown = harness.concierge(&["account", "default"]).await;
    let set = harness
        .concierge(&["account", "default", "this-machine"])
        .await;

    assert!(shown.status.success(), "{shown:?}");
    assert_eq!(text(&shown.stdout), "Default Account: This Machine only\n");
    assert!(set.status.success(), "{set:?}");
    assert_eq!(text(&set.stdout), "Default Account: This Machine only\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_goes_where_account_says_and_an_unknown_account_is_refused() {
    let harness = Harness::start("");

    let made = harness
        .concierge(&["--account", "this-machine", "project", "create", "Taxes"])
        .await;
    let refused = harness
        .concierge(&["project", "create", "Work", "--account", "ada@example.com"])
        .await;

    assert!(made.status.success(), "{made:?}");
    let client = harness.client().await;
    let projects = client.list_projects().await.unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(
        projects[0].account,
        concierge_core::AccountChoice::ThisMachineOnly
    );
    assert!(!refused.status.success());
    let error = text(&refused.stderr);
    assert!(error.contains("isn't signed in to any Account"), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_a_thing_where_it_lives_already_says_so() {
    let harness = Harness::start("");
    let made = harness.concierge(&["project", "create", "Taxes"]).await;
    assert!(made.status.success(), "{made:?}");

    let moved = harness
        .concierge(&["move", "project", "Taxes", "--to", "this-machine"])
        .await;
    let unknown_kind = harness
        .concierge(&["move", "folder", "Taxes", "--to", "this-machine"])
        .await;

    assert!(!moved.status.success());
    let error = text(&moved.stderr);
    assert!(
        error.contains("lives in This Machine only already"),
        "{error}"
    );
    assert!(!unknown_kind.status.success());
}
