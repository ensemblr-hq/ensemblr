//! Phase 12's conversation ops through the socket, on the fake Harness
//! (Builder C). A control tool's own permission request is answered
//! without asking the user, since the control layer judges the call
//! itself. The rest drive the tools the way an agent does, a scripted tool
//! step the fake posts to the control server.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::path::Path;
use std::sync::Arc;

use ensemblr_client::{QuestionAnswer, QuestionReply, SessionState};
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::timeline::EntryKind;
use ensemblr_fake_harness::{FakeConfig, Script};
use support::sessions::{Follow, World, fake};

/// The fake, making its control calls, with each of `scripts` too.
fn with(scripts: &[(&str, &str)]) -> FakeConfig {
    let mut config = fake(1000.0);
    config.control_calls = true;
    let all = Arc::make_mut(&mut config.scripts);
    for (name, text) in scripts {
        let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
        all.insert((*name).to_owned(), script);
    }
    config
}

/// A tool step calling the control tool `op` with `input`.
fn control(op: &str, input: &serde_json::Value) -> String {
    serde_json::json!({
        "step": "tool",
        "name": format!("mcp__ensemblr__ensemblr_{op}"),
        "input": input,
        "result": "scripted",
        "permission": {"wait_ms": 30_000_000, "on_timeout": "deny"},
    })
    .to_string()
}

/// The outputs of `follow`'s tool results, in order.
fn results(follow: &Follow) -> Vec<(String, bool)> {
    follow
        .kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            EntryKind::ToolResult {
                output, is_error, ..
            } => Some((output.clone(), *is_error)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_control_tools_permission_request_is_answered_without_asking() {
    let status = control("get_workspace_status", &serde_json::json!({}));
    let world = World::new(with(&[("status", &status)]), None).await;
    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let session = world.open("status", "What's the status?").await.id;
    let mut follow = world.follow(session).await;

    follow.until_idle().await;

    let asked = follow
        .kinds()
        .into_iter()
        .any(|kind| matches!(kind, EntryKind::ApprovalRequested { .. }));
    assert!(!asked, "{:?}", follow.kinds());
    assert_ne!(follow.view.summary.state, SessionState::AwaitingApproval);
    assert_eq!(results(&follow).len(), 1);
    world.shutdown().await;
}

#[tokio::test]
async fn a_child_spawns_a_leaf_and_the_leaf_may_not_spawn() {
    let child =
        serde_json::json!({"prompt": "Delegate it.", "model": "fake/manager", "wait": true});
    let leaf = serde_json::json!({"prompt": "Do it.", "model": "fake/leaf", "wait": true});
    let deeper = serde_json::json!({"prompt": "Deeper.", "model": "fake/hello"});
    let scripts = [
        ("root", control("start_conversation", &child)),
        ("manager", control("start_conversation", &leaf)),
        ("leaf", control("start_conversation", &deeper)),
    ];
    let scripts: Vec<(&str, &str)> = scripts
        .iter()
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    let world = World::new(with(&scripts), None).await;
    let root = world.open("root", "Start.").await.id;
    let mut follow = world.follow(root).await;

    follow.until_idle().await;

    let [(answer, failed)] = results(&follow).try_into().unwrap();
    assert!(!failed, "{answer}");
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(answer["result"], "completed");
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let leaf = summaries
        .sessions()
        .iter()
        .find(|summary| summary.model.as_deref() == Some("fake/leaf"))
        .map(|summary| summary.id)
        .unwrap();
    drop(summaries);
    let mut leaf = world.follow(leaf).await;
    leaf.until_idle().await;
    let [(refused, failed)] = results(&leaf).try_into().unwrap();
    assert!(failed && refused.contains("denied-scope"), "{refused}");
    world.shutdown().await;
}

#[tokio::test]
async fn a_new_sub_agent_opens_after_its_ranked_siblings() {
    let spawn = control(
        "start_conversation",
        &serde_json::json!({"prompt": "Do it.", "model": "fake/hello", "wait": true}),
    );
    let script = [
        spawn.as_str(),
        spawn.as_str(),
        r#"{"step":"end"}"#,
        spawn.as_str(),
    ]
    .join("\n");
    let world = World::new(with(&[("root", &script)]), None).await;
    let root = world.open("root", "Start two Managers.").await.id;
    let mut follow = world.follow(root).await;
    follow.until_idle().await;

    let before = world.client.subscribe_workspaces().await.unwrap();
    let mut siblings: Vec<_> = before
        .sessions()
        .iter()
        .filter(|summary| summary.parent == Some(root))
        .map(|summary| summary.id)
        .collect();
    siblings.sort_unstable();
    let [first, second]: [_; 2] = siblings.try_into().unwrap();
    drop(before);
    let moved = world.client.move_session(first, None).await.unwrap();
    assert_ne!(moved.rank, "");

    world
        .client
        .send_message(root, "Start one more Manager.")
        .await
        .unwrap();
    follow
        .until(|view| {
            view.entries
                .iter()
                .filter(|entry| matches!(entry.kind, EntryKind::ToolResult { .. }))
                .count()
                == 3
        })
        .await;
    let after = world.client.subscribe_workspaces().await.unwrap();
    let mut siblings: Vec<_> = after
        .sessions()
        .iter()
        .filter(|summary| summary.parent == Some(root))
        .collect();
    siblings.sort_by(|a, b| (&a.rank, a.id).cmp(&(&b.rank, b.id)));
    let [second_tab, moved_tab, new_tab]: [_; 3] = siblings.try_into().unwrap();
    assert_eq!((second_tab.id, moved_tab.id), (second, first));
    assert!(new_tab.rank > moved_tab.rank);
    drop(after);
    world.shutdown().await;
}

#[tokio::test]
async fn a_questionnaire_is_answered_through_the_client() {
    let ask = control(
        "ask_user_question",
        &serde_json::json!({"questions": [{
            "question": "Which parser?",
            "options": [{"label": "pest"}, {"label": "nom"}],
        }]}),
    );
    let world = World::new(with(&[("ask", &ask)]), None).await;
    let session = world.open("ask", "Ask me.").await.id;
    let mut follow = world.follow(session).await;
    follow.until(|view| !view.detail.questions.is_empty()).await;
    let asked = follow.view.detail.questions[0].request.clone();

    world
        .client
        .answer_question(
            session,
            asked,
            QuestionAnswer::Replies {
                replies: vec![QuestionReply {
                    picked: vec!["pest".to_owned()],
                    ..QuestionReply::default()
                }],
            },
        )
        .await
        .unwrap();

    follow.until_idle().await;
    let [(answer, failed)] = results(&follow).try_into().unwrap();
    assert!(!failed && answer.contains("pest"), "{answer}");
    world.shutdown().await;
}

#[tokio::test]
async fn a_summary_is_saved_in_the_workspace_and_listed_for_a_new_chat() {
    let summary = control(
        "set_summary",
        &serde_json::json!({"title": "Parser fixed", "summary": "Rewrote the lexer."}),
    );
    let world = World::new(with(&[("summary", &summary)]), None).await;
    let session = world.open("summary", "Summarise.").await.id;
    let mut follow = world.follow(session).await;

    follow.until_idle().await;

    let [(answer, failed)] = results(&follow).try_into().unwrap();
    assert!(!failed, "{answer}");
    assert!(answer.contains(".context/summaries/"), "{answer}");
    let listed = world.client.list_summaries(world.workspace).await.unwrap();
    let [saved] = listed.try_into().unwrap();
    assert_eq!(saved.session, Some(session));
    assert_eq!(saved.title, "Parser fixed");
    assert_eq!(
        saved.path,
        Path::new(".context/summaries").join(format!("{session}.md"))
    );
    world.shutdown().await;
}
