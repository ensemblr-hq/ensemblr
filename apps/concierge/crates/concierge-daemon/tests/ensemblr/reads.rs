//! A Task with the Bridge reads its linked Ensemblr Projects' clone and
//! Workspaces where Ensemblr's mint names them, and never writes them
//! (ADR 0187).
use super::*;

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
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    running(&client).await;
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

    send_and_finish(&client, task).await;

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
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    running(&client).await;
    let task = client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    enable(&client, task).await;
    let (checkout, _) = ensemblr.make_places();

    send_and_finish(&client, task).await;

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
