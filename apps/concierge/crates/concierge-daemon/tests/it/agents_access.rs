//! What the agents a Task's agent starts reach (ADR 0325): at most what the
//! Task does, each in a sandbox and with a state folder of its own, and no
//! longer than the Task itself does.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::collections::HashSet;
use std::path::PathBuf;

use concierge_client::{
    Client, ConnectorChangeSpec, ConnectorScope, TaskInfo, TaskSubscription, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, ConnectorSetting, Harness as TaskHarness};
use serde_json::Value;

use crate::support::agents::{
    Tools, answered, brief, calls, claude_making, is_call, never_answers, row, runs,
};
use crate::support::{Fake, Gate, Harness, alive, eventually, history, notices, updates_until};

/// A Task on Claude Code that started an agent, which goes on after the
/// Task's turn.
struct WithAgent {
    harness: Harness,
    client: Client,
    task: TaskInfo,
    subscription: TaskSubscription,
    /// The agent's process.
    agent: u32,
}

/// A daemon with a stand-in sandbox and a Codex, and a Task in it at `level`
/// with `folders` whose agent makes a call for each of `briefs`. Returns them
/// with the tools the calls go to, and what ends the turn.
async fn calling(
    level: AccessLevel,
    folders: &[&str],
    briefs: &[Value],
) -> (Harness, Client, TaskInfo, TaskSubscription, Tools, Gate) {
    let turn = Gate::new();
    let ids: Vec<String> = (0..briefs.len())
        .map(|index| format!("toolu_{index}"))
        .collect();
    let steps: Vec<String> = ids
        .iter()
        .zip(briefs)
        .map(|(id, asked)| calls(id, "start_agent", asked))
        .chain([turn.wait()])
        .chain(ids.iter().map(|id| answered(id, "Started", false)))
        .collect();
    let harness = Harness::with(&Fake {
        scenario: &claude_making(&steps),
        sandbox: true,
        codex: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let folders: Vec<PathBuf> = folders.iter().map(|name| harness.folder(name)).collect();
    let task = client
        .create_task_at(level, ApprovalMode::Auto, None, folders)
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Share the work", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_call(ids.last().unwrap())).await;
    let tools = Tools::of_claude(&harness);
    (harness, client, task, subscription, tools, turn)
}

/// A Task at `level` with `folders` whose own turn is over while the agent it
/// started works.
async fn with_agent(level: AccessLevel, folders: &[&str]) -> WithAgent {
    let asked = brief(TaskHarness::ClaudeCode, "Read the receipts");
    let (harness, client, task, mut subscription, tools, turn) =
        calling(level, folders, std::slice::from_ref(&asked)).await;
    harness.play(&never_answers());
    tools.call("start_agent", &asked).await.unwrap();
    turn.open();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::TurnFinished { .. })
    })
    .await;
    let agent = *harness.started().last().unwrap();
    assert!(alive(agent));
    WithAgent {
        harness,
        client,
        task,
        subscription,
        agent,
    }
}

impl WithAgent {
    /// Waits until the agent is gone, process and all, and its row reads as
    /// stopped.
    async fn until_stopped(&mut self) {
        updates_until(&mut self.subscription, runs(&[])).await;
        eventually(|| !alive(self.agent)).await;
        let entries = history(&self.client, self.task.id).await.unwrap();
        assert_eq!(row(&entries, "toolu_0").unwrap().result, None);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_runs_at_the_tasks_access_level_in_a_sandbox_of_its_own() {
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let asked = brief(TaskHarness::Codex, "Check the totals");
        let (harness, _client, task, mut subscription, tools, _turn) =
            calling(level, &["receipts"], std::slice::from_ref(&asked)).await;
        let own = harness.sandbox_arguments();

        tools.call("start_agent", &asked).await.unwrap();

        updates_until(&mut subscription, runs(&[])).await;
        let agents = harness.sandbox_arguments();
        assert_eq!(
            agents.is_some(),
            level != AccessLevel::FullAccess,
            "{level}"
        );
        let Some(agents) = agents else {
            continue;
        };
        assert_ne!(Some(&agents), own.as_ref(), "{level}: it ran in the Task's");
        // Its sandbox shows its own state folder, and the Folder only at a
        // level that reaches Folders.
        let given = agents.join("\n");
        let state = harness.data().join("agents").join(task.id.to_string());
        assert!(
            given.contains(&state.display().to_string()),
            "{level}: {given}"
        );
        let folder = harness.folder("receipts").display().to_string();
        assert_eq!(
            given.contains(&folder),
            level != AccessLevel::Sandboxed,
            "{level}: {given}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_two_agents_share_a_state_folder_with_each_other_or_the_task() {
    let briefs = [
        brief(TaskHarness::Codex, "Read the receipts"),
        brief(TaskHarness::Codex, "Read the invoices"),
    ];
    let (harness, client, task, mut subscription, tools, _turn) =
        calling(AccessLevel::FullAccess, &[], &briefs).await;

    for asked in &briefs {
        tools.call("start_agent", asked).await.unwrap();
        updates_until(&mut subscription, runs(&[])).await;
    }

    let states = harness.data().join("agents").join(task.id.to_string());
    let folders: HashSet<PathBuf> = std::fs::read_dir(&states)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(folders.len(), 2, "{folders:?}");
    client.delete_task(task.id).await.unwrap();
    eventually(|| !states.exists()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lower_access_level_stops_the_agents_at_once() {
    let mut task = with_agent(AccessLevel::HomeAccess, &[]).await;

    task.client
        .set_access_level(task.task.id, AccessLevel::FolderAccess)
        .await
        .unwrap();

    task.until_stopped().await;
    let notices = notices(&task.client, task.task.id).await;
    assert!(
        notices
            .iter()
            .any(|(text, _)| text.contains("stopped because")),
        "{notices:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_detached_folder_stops_the_agents_that_had_it() {
    let mut task = with_agent(AccessLevel::FolderAccess, &["receipts"]).await;
    let folder = task.harness.folder("receipts");

    task.client
        .detach_folder(task.task.id, folder)
        .await
        .unwrap();

    task.until_stopped().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_turned_off_stops_the_agents_that_had_it() {
    let mut task = with_agent(AccessLevel::FullAccess, &[]).await;

    task.client
        .set_connectors(
            ConnectorScope::Task { task: task.task.id },
            false,
            vec![ConnectorChangeSpec {
                connector: Some("linear".to_owned()),
                setting: Some(ConnectorSetting::Off),
            }],
        )
        .await
        .unwrap();

    task.until_stopped().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn archiving_or_deleting_the_task_or_quitting_the_daemon_ends_its_agents() {
    let archived = with_agent(AccessLevel::FullAccess, &[]).await;
    archived.client.archive(archived.task.id).await.unwrap();
    assert!(!alive(archived.agent));

    let deleted = with_agent(AccessLevel::FullAccess, &[]).await;
    deleted.client.delete_task(deleted.task.id).await.unwrap();
    assert!(!alive(deleted.agent));

    let mut quit = with_agent(AccessLevel::FullAccess, &[]).await;
    quit.harness.stop().await;
    assert!(!alive(quit.agent));
}
