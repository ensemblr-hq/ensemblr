//! What the user and an Orchestrator do to a sub-agent mid-run: a
//! follow-up skips the queue, and a promotion makes the sub-agent a root
//! its parent no longer steers.

use ensemblr_control::{Code, Op};
use ensemblr_core::control::Lineage;
use ensemblr_protocol::{Request, Response};
use serde_json::json;

use super::{code, world};
use crate::ops;

#[tokio::test]
async fn a_follow_up_reaches_a_running_sub_agent_at_once() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/long").await;
    world
        .until("it runs a turn", |shared| {
            super::super::running(shared, child)
        })
        .await;

    let followed = world
        .call(
            &world.origin(root),
            Op::SendFollowUp,
            json!({"agentSessionId": child.to_string(), "prompt": "Also look at the docs."}),
        )
        .await
        .unwrap();

    assert_eq!(followed["delivered"], "steered");
    assert_eq!(world.detail(child).queue, Vec::new());
    world.close();
}

#[tokio::test]
async fn a_promoted_sub_agent_is_a_root_its_parent_no_longer_steers() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/long").await;
    assert_eq!(world.record(child).lineage.depth, 1);
    world
        .until("it runs a turn", |shared| {
            super::super::running(shared, child)
        })
        .await;

    let promoted = ops::handle(&world.shared, Request::PromoteSession { session: child }).await;

    let Ok(Response::Session { summary }) = promoted else {
        panic!("{promoted:?}");
    };
    assert_eq!(summary.depth, 0);
    assert_eq!(world.record(child).lineage, Lineage::ROOT);
    world
        .until("its turn stopped and its Harness let go", |shared| {
            !super::super::running(shared, child) && shared.sessions.commands(child).is_none()
        })
        .await;
    let steered = world
        .call(
            &world.origin(root),
            Op::SendFollowUp,
            json!({"agentSessionId": child.to_string(), "prompt": "Carry on."}),
        )
        .await;
    assert_eq!(code(&steered), Some(Code::DeniedScope));
    let again = ops::handle(&world.shared, Request::PromoteSession { session: child }).await;
    assert!(
        matches!(again, Ok(Response::Session { ref summary }) if summary.depth == 0),
        "{again:?}"
    );
    world.close();
}
