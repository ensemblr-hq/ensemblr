//! Concierge Skills and a Project's Memory reaching the Harness, driven
//! through `concierge-client`, with the fake `claude` recording what it's
//! given (ADR 0090).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;

use concierge_client::{Client, ClientError, FailureKind, Update};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use support::{HANDSHAKE, Harness, REPLY, turn_finished, updates_until};

const REPORT: &str =
    "---\nname: weekly-report\ndescription: Writes the weekly report\n---\nSteps.\n";

async fn turn(client: &Client, task: TaskId, text: &str) -> Vec<Update> {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await
}

fn refused(error: &ClientError) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == FailureKind::InvalidRequest)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_enabled_skill_is_written_for_the_harnesses_and_a_disabled_one_taken_away() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let file = harness.data().join("skills/skills/weekly-report/SKILL.md");

    let saved = client.save_skill(None, REPORT).await.unwrap();

    assert_eq!(saved.concierge.len(), 1);
    assert!(saved.concierge[0].enabled);
    assert_eq!(saved.directory, harness.data().join("skills"));
    assert_eq!(fs::read_to_string(&file).unwrap(), REPORT);
    assert!(
        harness
            .data()
            .join("skills/.claude-plugin/plugin.json")
            .exists()
    );

    client
        .set_skill_enabled("weekly-report", false)
        .await
        .unwrap();
    assert!(!file.exists());
    client
        .set_skill_enabled("weekly-report", true)
        .await
        .unwrap();
    assert!(file.exists());

    client.delete_skill("weekly-report").await.unwrap();
    assert!(!file.exists());
    assert_eq!(client.skills().await.unwrap().concierge, Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_a_skill_keeps_it_off_and_refuses_a_name_in_use() {
    let harness = Harness::start("");
    let client = harness.client().await;
    client.save_skill(None, REPORT).await.unwrap();
    client
        .set_skill_enabled("weekly-report", false)
        .await
        .unwrap();
    let other = "---\nname: other\ndescription: Another\n---\n";
    client.save_skill(None, other).await.unwrap();

    let renamed = REPORT.replace("weekly-report", "monthly-report");
    let skills = client
        .save_skill(Some("weekly-report".to_owned()), renamed.clone())
        .await
        .unwrap();

    let names: Vec<(&str, bool)> = skills
        .concierge
        .iter()
        .map(|skill| (skill.name.as_str(), skill.enabled))
        .collect();
    assert_eq!(names, [("monthly-report", false), ("other", true)]);
    assert_eq!(client.read_skill("monthly-report").await.unwrap(), renamed);
    let taken = client
        .save_skill(Some("monthly-report".to_owned()), other)
        .await
        .unwrap_err();
    assert!(refused(&taken), "{taken:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_skill_never_takes_the_place_of_one_already_called_so() {
    let harness = Harness::start("");
    let client = harness.client().await;
    client.save_skill(None, REPORT).await.unwrap();
    let other = REPORT.replace("description:", "description: Another");

    let taken = client.save_skill(None, other.clone()).await.unwrap_err();
    assert!(refused(&taken), "{taken:?}");
    assert_eq!(client.read_skill("weekly-report").await.unwrap(), REPORT);

    // Saved again under its own name, it changes.
    client
        .save_skill(Some("weekly-report".to_owned()), other.clone())
        .await
        .unwrap();
    assert_eq!(client.read_skill("weekly-report").await.unwrap(), other);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_text_that_isnt_a_skill_and_an_unknown_skill_are_refused() {
    let harness = Harness::start("");
    let client = harness.client().await;

    for error in [
        client
            .save_skill(None, "# No front matter")
            .await
            .unwrap_err(),
        client
            .save_skill(None, "---\nname: Bad Name\ndescription: x\n---\n")
            .await
            .unwrap_err(),
        client.read_skill("missing").await.unwrap_err(),
        client.set_skill_enabled("missing", true).await.unwrap_err(),
        client.delete_skill("missing").await.unwrap_err(),
    ] {
        assert!(refused(&error), "{error:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_code_gets_the_skills_as_a_plugin_and_the_projects_memory_as_its_auto_memory() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    client.save_skill(None, REPORT).await.unwrap();
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap();
    client.move_task(task.id, Some(project.id)).await.unwrap();

    turn(&client, task.id, "hello").await;

    let arguments = harness.arguments();
    let plugin = format!("--plugin-dir={}", harness.data().join("skills").display());
    assert!(arguments.contains(&plugin), "{arguments:?}");
    let memory = harness.data().join("memory").join(project.id.to_string());
    let settings = arguments
        .iter()
        .find_map(|argument| argument.strip_prefix("--settings="))
        .unwrap();
    let settings: serde_json::Value = serde_json::from_str(settings).unwrap();
    assert_eq!(
        settings["autoMemoryDirectory"],
        memory.display().to_string(),
        "{settings}"
    );
    assert!(memory.is_dir(), "made before claude starts");
}
