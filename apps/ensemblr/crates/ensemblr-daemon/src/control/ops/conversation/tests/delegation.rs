//! What the user and an Orchestrator do to a sub-agent mid-run: a
//! follow-up skips the queue, a promotion makes the sub-agent a root its
//! parent no longer steers, and a closed sub-agent's tab opens again for
//! its own tree only.

use ensemblr_control::{Code, Op, Origin, Reply};
use ensemblr_core::SessionId;
use ensemblr_core::control::Lineage;
use ensemblr_protocol::{Request, Response};
use serde_json::json;

use super::{World, code, world};
use crate::ops;

/// `tab`'s chat tab brought forward by `origin`, past the dispatcher.
async fn focus(world: &World, origin: &Origin, tab: SessionId) -> Reply {
    let args = ensemblr_control::args::parse(Op::FocusTab, json!({"chatTabId": tab.to_string()}));
    let Ok(args) = args else {
        panic!("focus_tab's arguments don't parse");
    };
    crate::control::ops::run(&world.shared, origin, args).await
}

/// Closes `tab` as `closer` does, once its first turn has ended.
async fn close(world: &World, closer: SessionId, tab: SessionId) {
    world.settled(tab).await;
    let answer = world
        .call(
            &world.origin(closer),
            Op::CloseTab,
            json!({"chatTabId": tab.to_string()}),
        )
        .await
        .unwrap();
    assert_eq!(answer["closed"], true, "{answer}");
}

#[tokio::test]
async fn closing_a_sub_agent_closes_its_own_sub_agents_with_it() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let manager = world.child(root, "fake/hello").await;
    let leaf = world.child(manager, "fake/hello").await;
    let sibling = world.child(root, "fake/hello").await;
    for tab in [manager, leaf, sibling] {
        world.settled(tab).await;
    }

    let answer = world
        .call(
            &world.origin(root),
            Op::CloseTab,
            json!({"chatTabId": manager.to_string()}),
        )
        .await
        .unwrap();

    assert_eq!(answer["closed"], true, "{answer}");
    assert_eq!(answer["alsoClosed"], json!([leaf.to_string()]), "{answer}");
    assert!(world.record(leaf).closed, "the leaf went with its manager");
    assert!(!world.record(sibling).closed, "another branch stays open");
    world.close();
}

#[tokio::test]
async fn closing_a_manager_the_user_closed_already_still_closes_its_leaves() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let manager = world.child(root, "fake/hello").await;
    let leaf = world.child(manager, "fake/hello").await;
    for tab in [manager, leaf] {
        world.settled(tab).await;
    }
    // The user's ×, which closes that tab alone.
    let closed = ops::handle(&world.shared, Request::CloseSession { session: manager }).await;
    assert!(matches!(closed, Ok(Response::Closed { .. })), "{closed:?}");

    let answer = world
        .call(
            &world.origin(root),
            Op::CloseTab,
            json!({"chatTabId": manager.to_string()}),
        )
        .await
        .unwrap();

    assert_eq!(answer["alsoClosed"], json!([leaf.to_string()]), "{answer}");
    assert!(world.record(leaf).closed, "the leaf went too");
    world.close();
}

#[tokio::test]
async fn steering_a_closed_sub_agent_opens_its_tab_again_and_sends() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/hello").await;
    close(&world, root, child).await;

    let followed = world
        .call(
            &world.origin(root),
            Op::SendFollowUp,
            json!({"agentSessionId": child.to_string(), "prompt": "One more thing."}),
        )
        .await
        .unwrap();

    assert_eq!(
        (&followed["reopened"], &followed["delivered"]),
        (&json!(true), &json!("started"))
    );
    assert!(!world.record(child).closed, "its tab is open again");
    world.close();
}

#[tokio::test]
async fn a_refused_steer_leaves_a_closed_sub_agent_closed() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let first = world.child(root, "fake/hello").await;
    let second = world.child(root, "fake/hello").await;
    let leaf = world.child(second, "fake/hello").await;
    close(&world, second, leaf).await;

    for steerer in [first, root] {
        let refused = world
            .call(
                &world.origin(steerer),
                Op::SendFollowUp,
                json!({"agentSessionId": leaf.to_string(), "prompt": "Carry on."}),
            )
            .await;
        assert_eq!(code(&refused), Some(Code::NotFound), "{refused:?}");
    }
    assert!(world.record(leaf).closed, "a refused steer opens nothing");
    world.close();
}

#[tokio::test]
async fn focus_opens_a_closed_sub_agent_of_the_callers_tree_again_but_never_a_root() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let other = world.root("fake/hello", None, None).await;
    let manager = world.child(root, "fake/hello").await;
    let leaf = world.child(manager, "fake/hello").await;
    close(&world, manager, leaf).await;
    close(&world, root, manager).await;
    let closed_root = world
        .call(
            &world.origin(root),
            Op::CloseTab,
            json!({"chatTabId": other.to_string()}),
        )
        .await
        .unwrap();
    assert_eq!(closed_root["closed"], true, "{closed_root}");
    let me = world.origin(root);

    for tab in [manager, leaf] {
        let focused = focus(&world, &me, tab).await.unwrap();
        assert_eq!(focused["reopened"], true, "{focused}");
        assert!(!world.record(tab).closed, "its tab is open again");
    }
    let refused = focus(&world, &me, other).await.unwrap();
    assert_eq!(refused["focused"], false, "{refused}");
    assert!(refused.get("reopened").is_none(), "{refused}");
    assert!(world.record(other).closed, "a closed root stays closed");
    world.close();
}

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
