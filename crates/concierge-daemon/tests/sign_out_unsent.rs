//! Signing out of an Account deletes its stream here (ADR 0097), so a
//! sign-out that would lose changes its server doesn't hold is refused,
//! unless the user signs out on this Machine only.
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::ClientError;
use support::Harness;
use support::server::{Server, open};

const ADA: &str = "ada@example.com";

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_out_that_would_lose_unsent_changes_is_refused_unless_on_this_machine_only() {
    let mut server = Server::start(open()).await;
    let harness = Harness::start("");
    let client = harness.client().await;
    let account = server.sign_in(&client, ADA).await.account;

    server.stop().await;
    let project = client
        .create_project("Written while the server is down", Vec::new())
        .await
        .unwrap()
        .id;

    let refused = client.sign_out_account(account).await.unwrap_err();
    let ClientError::Daemon(failure) = refused else {
        panic!("not a refusal: {refused:?}");
    };
    assert!(failure.message.contains("reached"), "{failure:?}");
    assert!(
        failure.message.contains("sign out on this Machine only"),
        "{failure:?}"
    );
    let projects = client.list_projects().await.unwrap();
    assert!(projects.iter().any(|info| info.id == project));
    assert_eq!(client.accounts().await.unwrap().accounts.len(), 1);

    // On this Machine only, the user chose to lose them.
    let status = client.forget_account(account).await.unwrap();
    assert_eq!(status.accounts.len(), 0, "{status:?}");
}
