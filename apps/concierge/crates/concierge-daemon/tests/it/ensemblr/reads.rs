//! A Task with the Bridge reads its linked Ensemblr Projects' clone and
//! Workspaces where Ensemblr's mint names them, and never writes them
//! (ADR 0187).
use super::*;
use crate::support::agents::{Tools, brief, calls, claude_making, is_call};
use crate::support::quick;

/// A daemon with a sandbox that reaches `ensemblr`, whose `claude` answers one
/// message.
fn sandboxed(ensemblr: &FakeEnsemblr) -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    })
}

/// Whether the stand-in sandbox's `arguments` show `path` read-only.
fn shown_read_only(arguments: &str, path: &std::path::Path) -> bool {
    let path = path.display();
    if cfg!(target_os = "macos") {
        arguments.contains(&format!("(deny file-write* (subpath \"{path}\"))"))
    } else {
        arguments.contains(&format!("--ro-bind\n{path}\n{path}"))
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_access_task_reads_its_linked_clone_and_workspaces_and_never_writes_them() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = sandboxed(&ensemblr);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client
        .create_task_at(
            AccessLevel::FolderAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    enable(&client, task).await;
    let (checkout, workspaces) = ensemblr.make_places();

    say(&client, task, "hello").await;

    let arguments = harness
        .sandbox_arguments()
        .expect("Folder access runs in the sandbox")
        .join("\n");
    for path in [&checkout, &workspaces] {
        assert!(shown_read_only(&arguments, path), "{path:?}: {arguments}");
    }
    let prompt = harness.system_prompt();
    assert!(
        prompt.contains(&format!(
            "Read their files with your own tools, and never write them: \"Shop\" is cloned at \
             \"{}\" and its Workspaces are in \"{}\".",
            checkout.display(),
            workspaces.display()
        )),
        "{prompt}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sandboxed_task_reads_nothing_of_its_linked_projects() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = sandboxed(&ensemblr);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    enable(&client, task).await;
    let (checkout, _) = ensemblr.make_places();

    say(&client, task, "hello").await;

    let arguments = harness
        .sandbox_arguments()
        .expect("Sandboxed runs in the sandbox")
        .join("\n");
    assert!(
        !arguments.contains(&checkout.display().to_string()),
        "{arguments}"
    );
    assert!(!harness.system_prompt().contains("Read their files"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_the_task_does_not_link_is_not_read_whatever_ensemblr_answers() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = sandboxed(&ensemblr);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client
        .create_task_at(
            AccessLevel::FolderAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    enable(&client, task).await;
    let (checkout, _) = ensemblr.make_places();
    let unlinked = ensemblr.answer_unrequested_project("unlinked-id", "Unlinked");

    say(&client, task, "hello").await;

    let arguments = harness
        .sandbox_arguments()
        .expect("Folder access runs in the sandbox")
        .join("\n");
    assert!(shown_read_only(&arguments, &checkout), "{arguments}");
    let unlinked = unlinked.display().to_string();
    assert!(!arguments.contains(&unlinked), "{arguments}");
    assert!(!harness.system_prompt().contains(&unlinked));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_access_task_reads_a_linked_clone_outside_ensemblrs_root_and_never_writes_it() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = sandboxed(&ensemblr);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = full_access_task(&client).await;
    enable(&client, task).await;
    let (checkout, workspaces) = ensemblr.make_places();

    say(&client, task, "hello").await;

    let arguments = harness
        .sandbox_arguments()
        .expect("Full access runs in the sandbox when a path is read only")
        .join("\n");
    for path in [&checkout, &workspaces] {
        assert!(shown_read_only(&arguments, path), "{path:?}: {arguments}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_of_the_task_never_writes_a_linked_clone_and_gets_no_ensemblr_server() {
    let ensemblr = FakeEnsemblr::start().await;
    let asked = brief(HarnessKind::ClaudeCode, "Check the totals");
    let turn = Gate::new();
    let harness = Harness::with(&Fake {
        scenario: &claude_making(&[calls("toolu_s", "start_agent", &asked), turn.wait()]),
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = full_access_task(&client).await;
    enable(&client, task).await;
    let (checkout, workspaces) = ensemblr.make_places();
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "Share the work", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_call("toolu_s")).await;
    assert!(harness.mcp_servers().contains_key("ensemblr"));
    let tools = Tools::of_claude(&harness);
    harness.play(&quick());

    tools.call("start_agent", &asked).await.unwrap();

    assert_eq!(harness.started().len(), 2);
    let arguments = harness
        .sandbox_arguments()
        .expect("Full access runs in the sandbox when a path is read only")
        .join("\n");
    for path in [&checkout, &workspaces] {
        assert!(shown_read_only(&arguments, path), "{path:?}: {arguments}");
    }
    assert!(!harness.mcp_servers().contains_key("ensemblr"));
    assert_eq!(ensemblr.mints().len(), 1, "an agent got a token of its own");
    turn.open();
}

/// Full access keeps a read-only Folder read-only in the sandbox, and this
/// machine has none: the launch is refused.
#[tokio::test(flavor = "multi_thread")]
async fn a_launch_refused_by_a_local_check_mints_no_token() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: "",
        sandbox: false,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = full_access_task(&client).await;
    let photos = harness.directory.path().join("Photos");
    std::fs::create_dir(&photos).unwrap();
    client
        .attach_folder_as(task, &photos, concierge_core::FolderMode::ReadOnly)
        .await
        .unwrap();
    enable(&client, task).await;

    say(&client, task, "hello").await;

    assert_eq!(ensemblr.mints(), Vec::new());
}
