//! What a wait shows of a target that still runs: its live line, with the
//! Workspace's secrets taken out as a read's text has them.

use ensemblr_control::Op;
use serde_json::json;

use super::{World, world};

#[tokio::test]
async fn a_pending_targets_live_line_is_redacted() {
    let world: World = world().await;
    // `fake/long` says "Working." and then pauses, so it is still pending.
    let secret = ensemblr_secrets::Secret::from("Working.".to_owned());
    world
        .shared
        .integrations
        .secrets
        .redaction
        .remember(world.workspace, &[("API_KEY".to_owned(), secret)]);
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/long").await;
    world
        .until("the live line shows", |shared| {
            shared
                .live
                .hub
                .session(child)
                .is_some_and(|feed| feed.summary().last_line == "Working.")
        })
        .await;

    let waited = world
        .call(
            &world.origin(root),
            Op::WaitForAgents,
            json!({"timeoutMs": 100}),
        )
        .await
        .unwrap();

    assert_eq!(waited["pending"][0]["status"], "running", "{waited}");
    assert_eq!(waited["pending"][0]["lastMessage"], "[redacted:API_KEY]");
    world.close();
}
