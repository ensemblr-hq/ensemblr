//! Projects and Folders driven through `concierge-client`, with the fake
//! `claude` from phase 2 recording where it runs and what it's given.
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
use std::path::{Path, PathBuf};

use concierge_client::{
    AutomationSpec, Client, ClientError, FailureKind, PermissionAnswer, TaskStatus, TriggerSpec,
    TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{Hello, HelloReply};
use concierge_protocol::{ClientFrame, PROTOCOL_VERSION, Request, RequestId};
use support::{HANDSHAKE, Harness, REPLY, eventually, turn_finished, updates_until};
use tokio::net::UnixStream;

/// Reads the message, asks to write a file, reads the answer and ends the
/// turn.
const ASKS_TO_WRITE: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"/tmp/note.txt"},"tool_use_id":"call-1"}}
<
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

/// Sends `text` to `task` and waits for the turn to end.
async fn turn(client: &Client, task: TaskId, text: &str) -> Vec<Update> {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await
}

fn add_dir(path: &Path) -> String {
    format!("--add-dir={}", path.display())
}

fn refused_as(error: &ClientError, kind: FailureKind) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == kind)
}

#[tokio::test(flavor = "multi_thread")]
async fn two_tasks_in_a_project_run_in_its_directory_where_its_instructions_are() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let directory = harness.project_directory(project.id);

    let instructions = client.open_instructions(project.id).await.unwrap();
    fs::write(&instructions, "Answer in German.").unwrap();
    let mut seen = Vec::new();
    for text in ["first", "second"] {
        let task = client
            .create_task_at(
                AccessLevel::FullAccess,
                ApprovalMode::Auto,
                Some(project.id),
                Vec::new(),
            )
            .await
            .unwrap();
        turn(&client, task.id, text).await;
        seen.push(harness.working_directory());
        assert_eq!(task.project, Some(project.id));
    }

    // Claude Code loads the working directory's CLAUDE.md and keeps its
    // auto-memory by the working directory, so both Tasks share them.
    assert_eq!(instructions, directory.join("CLAUDE.md"));
    assert_eq!(seen, [directory.clone(), directory]);
    assert_eq!(
        fs::read_to_string(client.open_instructions(project.id).await.unwrap()).unwrap(),
        "Answer in German."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tasks_directories_are_made_for_the_file_manager_before_it_has_run() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let alone = client
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let in_project = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();

    let directories = client.task_directories(alone.id).await.unwrap();
    assert_eq!(directories.scratch, harness.scratch(alone.id));
    assert_eq!(directories.project, None);
    assert!(directories.scratch.is_dir());

    let directories = client.task_directories(in_project.id).await.unwrap();
    assert_eq!(directories.scratch, harness.scratch(in_project.id));
    assert_eq!(
        directories.project,
        Some(harness.project_directory(project.id))
    );
    assert!(directories.scratch.is_dir());

    let unknown: TaskId = "0190f0e2-6c1e-7b1a-9f00-00000000beef".parse().unwrap();
    assert!(refused_as(
        &client.task_directories(unknown).await.unwrap_err(),
        FailureKind::UnknownTask
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_a_project_keeps_its_directory_and_so_its_memory() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();
    turn(&client, task.id, "remember this").await;
    let before = harness.working_directory();

    let renamed = client
        .rename_project(project.id, "Taxes 2026")
        .await
        .unwrap();
    let later = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();
    turn(&client, later.id, "what did I say?").await;

    assert_eq!(renamed.name, "Taxes 2026");
    assert_eq!(renamed.id, project.id);
    assert_eq!(harness.working_directory(), before);
    assert_eq!(before, harness.project_directory(project.id));
    let projects = client.list_projects().await.unwrap();
    assert_eq!(projects, [renamed]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cowork_task_gets_its_folder_with_add_dir_and_the_claude_md_option() {
    let harness = Harness::start("");
    let folder = harness.folder("Receipts");
    fs::write(folder.join("CLAUDE.md"), "Receipts are in CHF.").unwrap();
    let client = harness.client().await;
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            vec![folder.clone()],
        )
        .await
        .unwrap();
    let option = harness.directory.path().join("option");
    harness.play(&format!(
        "{HANDSHAKE}run printf %s \"$CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD\" > '{}'\n{REPLY}",
        option.display()
    ));

    turn(&client, task.id, "sum the receipts").await;

    let arguments = harness.arguments();
    assert!(arguments.contains(&add_dir(&folder)), "{arguments:?}");
    assert!(
        arguments.contains(&add_dir(&harness.scratch(task.id))),
        "{arguments:?}"
    );
    assert_eq!(fs::read_to_string(option).unwrap(), "1");
    // A Folder is never the working directory: a Chat at Full access runs
    // at home.
    assert_eq!(harness.working_directory(), harness.home());
    assert_eq!(task.folders, [folder]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_reaches_its_projects_folders_then_its_own() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let shared = harness.folder("Taxes");
    let own = harness.folder("Bank");
    let client = harness.client().await;
    let project = client
        .create_project("Taxes", vec![shared.clone()])
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            vec![own.clone()],
        )
        .await
        .unwrap();

    turn(&client, task.id, "hello").await;

    let directories: Vec<String> = harness
        .arguments()
        .into_iter()
        .filter(|argument| argument.starts_with("--add-dir="))
        .collect();
    assert_eq!(
        directories,
        [
            add_dir(&shared),
            add_dir(&own),
            add_dir(&harness.scratch(task.id))
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn attaching_a_folder_starts_claude_again_with_it_and_resumes_the_session() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{REPLY}"));
    let folder = harness.folder("Taxes");
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    turn(&client, task.id, "first").await;
    let first = harness.arguments();
    let session = first
        .iter()
        .find_map(|argument| argument.strip_prefix("--session-id="))
        .unwrap()
        .to_owned();

    client.attach_folder(task.id, &folder).await.unwrap();
    turn(&client, task.id, "second").await;

    let second = harness.arguments();
    assert!(!first.contains(&add_dir(&folder)), "{first:?}");
    assert!(second.contains(&add_dir(&folder)), "{second:?}");
    assert!(
        second.contains(&format!("--resume={session}")),
        "{second:?}"
    );
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].folders, std::slice::from_ref(&folder));

    client.detach_folder(task.id, &folder).await.unwrap();
    turn(&client, task.id, "third").await;
    assert!(!harness.arguments().contains(&add_dir(&folder)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_attached_mid_turn_waits_for_the_turn_to_end_before_claude_starts_again() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let folder = harness.folder("Taxes");
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;

    client.attach_folder(task.id, &folder).await.unwrap();
    client
        .answer_permission(task.id, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    let finished = updates_until(&mut subscription, turn_finished).await;
    let during = harness.arguments();
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();

    assert!(finished.contains(&Update::TurnFinished {
        outcome: TurnOutcome::Completed
    }));
    assert!(!during.contains(&add_dir(&folder)), "{during:?}");
    eventually(|| harness.arguments().contains(&add_dir(&folder))).await;
    assert!(
        harness
            .arguments()
            .iter()
            .any(|argument| argument.starts_with("--resume=")),
        "{:?}",
        harness.arguments()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_folder_attached_later_reaches_its_running_tasks_on_their_next_message() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{REPLY}"));
    let folder = harness.folder("Receipts");
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();
    turn(&client, task.id, "first").await;

    let attached = client
        .attach_project_folder(project.id, &folder)
        .await
        .unwrap();
    turn(&client, task.id, "second").await;

    assert_eq!(attached.folders, std::slice::from_ref(&folder));
    assert!(harness.arguments().contains(&add_dir(&folder)));
    let detached = client
        .detach_project_folder(project.id, &folder)
        .await
        .unwrap();
    assert_eq!(detached.folders, Vec::<PathBuf>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_is_gone_fails_the_task_with_what_to_do() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let folder = harness.folder("Old");
    let client = harness.client().await;
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            vec![folder.clone()],
        )
        .await
        .unwrap();
    fs::remove_dir(&folder).unwrap();

    let updates = turn(&client, task.id, "hello").await;

    let failed = updates.iter().find_map(|update| match update {
        Update::TurnFinished {
            outcome: TurnOutcome::Failed { message },
        } => Some(message.clone()),
        _ => None,
    });
    let message = failed.expect("the turn to fail");
    assert!(message.contains("isn't there any more"), "{message}");
    let listed = client.list_tasks(false).await.unwrap();
    assert!(
        matches!(&listed[0].status, TaskStatus::Failed { message } if message.contains("detach it")),
        "{:?}",
        listed[0].status
    );
    // The Folder can still be detached by the path it had.
    client.detach_folder(task.id, &folder).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn project_and_folder_requests_that_make_no_sense_are_refused() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let missing = harness.directory.path().join("missing");
    let file = harness.directory.path().join("file.txt");
    fs::write(&file, "").unwrap();
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let other = "0190f0e2-6c1e-7b1a-9f00-00000000ffff".parse().unwrap();

    let blank = client.create_project("  ", Vec::new()).await.unwrap_err();
    let not_a_folder = client
        .attach_project_folder(project.id, &file)
        .await
        .unwrap_err();
    let gone = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            None,
            vec![missing.clone()],
        )
        .await
        .unwrap_err();
    let relative = client
        .create_project("Bank", vec!["Documents".into()])
        .await
        .unwrap_err();
    let not_attached = client
        .detach_project_folder(project.id, &missing)
        .await
        .unwrap_err();
    let unknown = [
        client.rename_project(other, "Garden").await.unwrap_err(),
        client.open_instructions(other).await.unwrap_err(),
        client
            .create_task_at(
                AccessLevel::FullAccess,
                ApprovalMode::Ask,
                Some(other),
                Vec::new(),
            )
            .await
            .unwrap_err(),
    ];

    for error in [&blank, &not_a_folder, &gone, &relative, &not_attached] {
        assert!(refused_as(error, FailureKind::InvalidRequest), "{error:?}");
    }
    for error in &unknown {
        assert!(refused_as(error, FailureKind::UnknownProject), "{error:?}");
    }
    assert_eq!(client.list_projects().await.unwrap().len(), 1);
    assert_eq!(client.list_tasks(true).await.unwrap().len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_and_its_folders_survive_a_daemon_restart() {
    let mut harness = Harness::start("");
    let folder = harness.folder("Taxes");
    let client = harness.client().await;
    let project = client
        .create_project("Taxes", vec![folder.clone()])
        .await
        .unwrap();
    drop(client);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;

    assert!(harness.project_directory(project.id).is_dir());
    assert_eq!(client.list_projects().await.unwrap(), [project]);
}

#[tokio::test(flavor = "multi_thread")]
async fn projects_keep_the_order_they_are_given() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let mut made = Vec::new();
    for name in ["Gamma", "alpha", "Beta"] {
        made.push(client.create_project(name, Vec::new()).await.unwrap().id);
    }
    let [gamma, alpha, beta] = made[..] else {
        unreachable!("three Projects were made")
    };
    let order = async || {
        client
            .list_projects()
            .await
            .unwrap()
            .into_iter()
            .map(|project| project.id)
            .collect::<Vec<_>>()
    };
    // Never placed: by name.
    assert_eq!(order().await, [alpha, beta, gamma]);

    client.place_project(gamma, Some(alpha)).await.unwrap();
    assert_eq!(order().await, [gamma, alpha, beta]);
    client.place_project(gamma, None).await.unwrap();
    assert_eq!(order().await, [alpha, beta, gamma]);
    client.place_project(beta, Some(alpha)).await.unwrap();
    assert_eq!(order().await, [beta, alpha, gamma]);

    // A new Project comes after the ones the user placed.
    let delta = client.create_project("Delta", Vec::new()).await.unwrap().id;
    assert_eq!(order().await, [beta, alpha, gamma, delta]);
    client.place_project(delta, Some(beta)).await.unwrap();
    assert_eq!(order().await, [delta, beta, alpha, gamma]);

    let unknown = "0190f0e2-6c1e-7b1a-9f00-00000000beef".parse().unwrap();
    let refused = client.place_project(unknown, None).await.unwrap_err();
    assert!(refused_as(&refused, FailureKind::UnknownProject));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_project_lets_its_tasks_go_and_takes_its_directory() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let kept = client.create_project("Garden", Vec::new()).await.unwrap();
    let task = client
        .create_task_with(ApprovalMode::Auto, Some(project.id), Vec::new())
        .await
        .unwrap()
        .id;
    let archived = client
        .create_task_with(ApprovalMode::Auto, Some(project.id), Vec::new())
        .await
        .unwrap()
        .id;
    client.archive(archived).await.unwrap();
    turn(&client, task, "first").await;
    assert_eq!(
        harness.working_directory(),
        harness.project_directory(project.id)
    );
    let automation = client
        .create_automation(AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the receipts".to_owned(),
            project: Some(project.id),
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::TerminalCommand,
            machines: None,
        })
        .await
        .unwrap();

    // An Automation that runs in it would lose its place.
    let refused = client.delete_project(project.id).await.unwrap_err();
    assert!(
        refused_as(&refused, FailureKind::InvalidRequest),
        "{refused}"
    );
    client.delete_automation(automation.id).await.unwrap();
    client.delete_project(project.id).await.unwrap();

    assert_eq!(client.list_projects().await.unwrap(), [kept]);
    assert!(!harness.project_directory(project.id).exists());
    for gone in [task, archived] {
        let info = client
            .list_tasks(true)
            .await
            .unwrap()
            .into_iter()
            .find(|info| info.id == gone)
            .expect("the Task stays");
        assert_eq!(info.project, None);
    }
    // The Task carries on outside any Project, in the same conversation.
    turn(&client, task, "second").await;
    assert_eq!(harness.working_directory(), harness.home());

    let refused = client.delete_project(project.id).await.unwrap_err();
    assert!(refused_as(&refused, FailureKind::UnknownProject));
    let refused = client
        .create_task_with(ApprovalMode::Auto, Some(project.id), Vec::new())
        .await
        .unwrap_err();
    assert!(refused_as(&refused, FailureKind::UnknownProject));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_deleted_by_a_client_that_hangs_up_at_once_still_loses_its_directory() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let instructions = client.open_instructions(project.id).await.unwrap();
    fs::write(&instructions, "Answer in German.").unwrap();
    let directory = harness.project_directory(project.id);
    assert!(directory.is_dir());

    // Asks and hangs up without waiting: the daemon reads the request and
    // then the end of the stream, which drops the requests still waiting,
    // before the directory has gone.
    let mut stream = UnixStream::connect(harness.socket()).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: "a client that hangs up".to_owned(),
    };
    write_message(&mut stream, &hello).await.unwrap();
    let reply: Option<HelloReply> = read_message(&mut stream).await.unwrap();
    assert!(
        matches!(reply, Some(HelloReply::Welcome { .. })),
        "{reply:?}"
    );
    let frame = ClientFrame {
        id: RequestId(1),
        request: Request::DeleteProject {
            project: project.id,
        },
    };
    write_message(&mut stream, &frame).await.unwrap();
    drop(stream);

    eventually(|| !directory.exists()).await;
    assert_eq!(client.list_projects().await.unwrap(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_projects_instructions_preview_is_empty_until_there_are_some_and_makes_no_file() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let file = harness.project_directory(project.id).join("CLAUDE.md");

    let before = client.preview_instructions(project.id).await.unwrap();
    assert_eq!((before.text.as_str(), before.truncated), ("", false));
    assert!(!file.exists());

    fs::write(&file, "Answer in German.").unwrap();
    let after = client.preview_instructions(project.id).await.unwrap();
    assert_eq!(after.text, "Answer in German.");

    fs::write(&file, "x".repeat(20_000)).unwrap();
    let long = client.preview_instructions(project.id).await.unwrap();
    assert!(long.truncated);
    assert_eq!(long.text.len(), 16 * 1024);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_projects_memory_is_the_directory_the_daemon_keeps_for_every_harness() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let memory_directory = harness.data().join("memory").join(project.id.to_string());

    let empty = client.project_memory(project.id).await.unwrap();
    assert_eq!(empty.directory, memory_directory);
    assert_eq!(empty.files.len(), 0);

    fs::create_dir_all(&memory_directory).unwrap();
    fs::write(
        memory_directory.join("tone.md"),
        "---\ndescription: Keep it short\n---\n",
    )
    .unwrap();
    fs::write(memory_directory.join("MEMORY.md"), "- [tone](tone.md)\n").unwrap();
    let memory = client.project_memory(project.id).await.unwrap();

    let listed: Vec<_> = memory
        .files
        .iter()
        .map(|file| {
            (
                file.path.file_name().unwrap().to_str().unwrap(),
                file.description.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [("MEMORY.md", None), ("tone.md", Some("Keep it short"))]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_codes_earlier_memory_comes_in_once_and_a_memory_deleted_since_stays_deleted() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let old = ensemblr_sandbox::claude_projects_entry(
        &harness.home(),
        &harness.project_directory(project.id),
    )
    .join("memory");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("MEMORY.md"), "- [tone](tone.md)\n").unwrap();
    fs::write(old.join("tone.md"), "Keep it short.\n").unwrap();

    let imported = client.project_memory(project.id).await.unwrap();

    assert_eq!(imported.files.len(), 2, "{imported:?}");
    assert_eq!(
        client
            .read_memory_file(project.id, "tone.md")
            .await
            .unwrap(),
        "Keep it short.\n"
    );
    fs::remove_dir_all(&imported.directory).unwrap();
    let after = client.project_memory(project.id).await.unwrap();
    assert_eq!(after.files.len(), 0, "the import doesn't run again");
    assert!(old.join("tone.md").exists(), "Claude Code's copy stays");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_user_writes_reads_and_deletes_a_memory_file_and_the_index_forgets_it() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();

    client
        .write_memory_file(
            project.id,
            "MEMORY.md",
            "- [Tone](tone.md)\n- [Units](units.md)\n",
        )
        .await
        .unwrap();
    let written = client
        .write_memory_file(project.id, "tone.md", "---\ndescription: Short\n---\n")
        .await
        .unwrap();
    assert_eq!(written.files.len(), 2);
    assert_eq!(written.files[1].description.as_deref(), Some("Short"));

    let left = client
        .delete_memory_file(project.id, "tone.md")
        .await
        .unwrap();

    assert_eq!(left.files.len(), 1);
    assert_eq!(
        client
            .read_memory_file(project.id, "MEMORY.md")
            .await
            .unwrap(),
        "- [Units](units.md)\n"
    );
    for error in [
        client
            .read_memory_file(project.id, "tone.md")
            .await
            .unwrap_err(),
        client
            .write_memory_file(project.id, "../up.md", "x")
            .await
            .unwrap_err(),
        client
            .delete_memory_file(project.id, "notes.txt")
            .await
            .unwrap_err(),
    ] {
        assert!(refused_as(&error, FailureKind::InvalidRequest), "{error:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_instructions_preview_and_memory_of_an_unknown_project_are_refused() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let other = "0190f0e2-6c1e-7b1a-9f00-00000000ffff".parse().unwrap();

    for error in [
        client.preview_instructions(other).await.unwrap_err(),
        client.project_memory(other).await.unwrap_err(),
    ] {
        assert!(refused_as(&error, FailureKind::UnknownProject), "{error:?}");
    }
}
