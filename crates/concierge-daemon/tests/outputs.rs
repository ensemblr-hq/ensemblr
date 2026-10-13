//! Outputs driven through `concierge-client`: the fake `claude` from phase 2
//! calls file tools and runs shell commands that really write files, and
//! the Task's file list has to match what's on disk.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use concierge_client::{ClientError, EntryKind, FailureKind, OutputInfo, TurnOutcome, Update};
use concierge_core::{AccessLevel, ApprovalMode, OutputChange, TaskId};
use support::{HANDSHAKE, Harness, turn_finished, updates_until};

/// One tool call: Claude asks for it, `command` does what the tool would,
/// and the result comes back.
fn tool_call(call: &str, tool: &str, input: &str, command: &str, failed: bool) -> String {
    tool_call_in("null", call, tool, input, command, failed)
}

/// [`tool_call`] by the subagent whose own call is `parent`, or by Claude
/// itself when `parent` is `null`.
fn tool_call_in(
    parent: &str,
    call: &str,
    tool: &str,
    input: &str,
    command: &str,
    failed: bool,
) -> String {
    let mut steps = String::new();
    writeln!(
        steps,
        r#"> {{"type":"assistant","message":{{"id":"m-{call}","content":[{{"type":"tool_use","id":"{call}","name":"{tool}","input":{input}}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":{parent}}}"#
    )
    .unwrap();
    if !command.is_empty() {
        writeln!(steps, "run {command}").unwrap();
    }
    writeln!(
        steps,
        r#"> {{"type":"user","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{call}","content":"done","is_error":{failed}}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":{parent}}}"#
    )
    .unwrap();
    steps
}

/// The init line that starts a turn.
const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";

/// The result line that ends a turn.
const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"ok\",\"session_id\":\"{{session_id}}\"}\n";

/// The paths of the Outputs among `updates`, in the order they came.
fn streamed_outputs(updates: &[Update]) -> Vec<&Path> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::Entry { entry } => match &entry.kind {
                EntryKind::Output { path, .. } => Some(path.as_path()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn quoted(path: &Path) -> String {
    format!("'{}'", path.display())
}

fn output(path: PathBuf, change: OutputChange) -> OutputInfo {
    OutputInfo {
        path,
        change,
        work_file: false,
        elsewhere: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn work_files_reach_clients_marked_and_a_deleted_file_leaves_the_list() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let scratch = harness.scratch(task.id);
    let report = scratch.join("report.md");
    let snapshots = scratch.join("forms").join(".playwright-cli");
    let snapshot = snapshots.join("page-1.yml");
    harness.play(&format!(
        "{HANDSHAKE}<\n{INIT}{}{RESULT}",
        tool_call(
            "b",
            "Bash",
            r#"{"command":"playwright"}"#,
            &format!(
                "mkdir -p {} && printf 'page: 1' > {} && printf '# Gaps' > {}",
                quoted(&snapshots),
                quoted(&snapshot),
                quoted(&report)
            ),
            false,
        )
    ));
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "check the forms", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(
        scratch.join(".work").is_dir(),
        "the Task has no work folder"
    );
    let streamed: Vec<(&Path, bool)> = updates
        .iter()
        .filter_map(|update| match update {
            Update::Entry { entry } => match &entry.kind {
                EntryKind::Output {
                    path, work_file, ..
                } => Some((path.as_path(), *work_file)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(
        streamed,
        [(snapshot.as_path(), true), (report.as_path(), false)]
    );
    let work_file = OutputInfo {
        work_file: true,
        ..output(snapshot, OutputChange::Created)
    };
    assert_eq!(
        client.outputs(task.id).await.unwrap(),
        [
            work_file.clone(),
            output(report.clone(), OutputChange::Created)
        ]
    );

    fs::remove_file(&report).unwrap();

    assert_eq!(client.outputs(task.id).await.unwrap(), [work_file]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_outputs_match_the_files_a_task_wrote_through_its_file_tools_and_the_shell() {
    let harness = Harness::start("");
    let folder = harness.folder("Notes");
    let notes = folder.join("notes.md");
    fs::write(&notes, "Groceries\n").unwrap();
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
    let scratch = harness.scratch(task.id);
    let report = scratch.join("report.md");
    let chart = scratch.join("charts").join("plot.svg");
    let never = scratch.join("never.md");
    let mut scenario = format!(
        "{HANDSHAKE}<\n> {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{{{session_id}}}}\"}}\n"
    );
    scenario.push_str(&tool_call(
        "write-1",
        "Write",
        &format!(
            r##"{{"file_path":"{}","content":"# Report"}}"##,
            report.display()
        ),
        &format!("printf '# Report' > {}", quoted(&report)),
        false,
    ));
    scenario.push_str(&tool_call(
        "edit-1",
        "Edit",
        &format!(r#"{{"file_path":"{}"}}"#, notes.display()),
        &format!("printf 'Milk\\n' >> {}", quoted(&notes)),
        false,
    ));
    scenario.push_str(&tool_call(
        "bash-1",
        "Bash",
        r#"{"command":"plot"}"#,
        &format!(
            "mkdir -p {} && printf '<svg/>' > {}",
            quoted(&scratch.join("charts")),
            quoted(&chart)
        ),
        false,
    ));
    scenario.push_str(&tool_call(
        "write-2",
        "Write",
        &format!(r#"{{"file_path":"{}"}}"#, never.display()),
        "",
        true,
    ));
    scenario.push_str(
        "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"Done\",\"session_id\":\"{{session_id}}\"}\n",
    );
    harness.play(&scenario);

    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "write it up", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    let outputs = client.outputs(task.id).await.unwrap();
    let mut expected = vec![
        output(chart, OutputChange::Created),
        output(notes, OutputChange::Changed),
        output(report, OutputChange::Created),
    ];
    expected.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(outputs, expected);
    for listed in &outputs {
        assert!(
            listed.path.is_file(),
            "{} isn't on disk",
            listed.path.display()
        );
    }
    assert!(!never.exists());
    // Each Output reached the Task's subscribers once, before the turn ended.
    assert_eq!(streamed_outputs(&updates).len(), 3, "{updates:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_left_alone_by_a_later_turn_isnt_an_output_of_it_again() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let scratch = harness.scratch(task.id);
    let first = scratch.join("first.txt");
    let second = scratch.join("second.txt");
    let turn = |file: &Path| {
        format!(
            "<\n> {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{{{session_id}}}}\"}}\n{}> {{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"ok\",\"session_id\":\"{{{{session_id}}}}\"}}\n",
            tool_call(
                "b",
                "Bash",
                r#"{"command":"touch"}"#,
                &format!("printf x > {}", quoted(file)),
                false
            )
        )
    };
    harness.play(&format!("{HANDSHAKE}{}{}", turn(&first), turn(&second)));
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "one", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    client
        .send_message(task.id, "two", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(streamed_outputs(&updates), [second.as_path()]);
    assert_eq!(
        client.outputs(task.id).await.unwrap(),
        [
            output(first, OutputChange::Created),
            output(second, OutputChange::Created)
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagents_file_tools_make_outputs_and_enter_history_under_its_call() {
    let harness = Harness::start("");
    let folder = harness.folder("Notes");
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
    let summary = folder.join("summary.md");
    harness.play(&format!(
        "{HANDSHAKE}<\n{INIT}{}{RESULT}",
        tool_call_in(
            r#""agent-1""#,
            "sub-1",
            "Write",
            &format!(r#"{{"file_path":"{}"}}"#, summary.display()),
            &format!("printf done > {}", quoted(&summary)),
            false,
        )
    ));
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "summarise", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    // Nothing makes the fake wait for the daemon to read the call before it
    // writes, so whether the file counts as made or changed here is a race;
    // only which file it is is certain.
    let outputs = client.outputs(task.id).await.unwrap();
    let paths: Vec<&Path> = outputs.iter().map(|output| output.path.as_path()).collect();
    assert_eq!(paths, [summary.as_path()]);
    let calls: Vec<Option<&str>> = updates
        .iter()
        .filter_map(|update| match update {
            Update::Entry { entry } if matches!(entry.kind, EntryKind::ToolCall { .. }) => {
                Some(entry.subagent.as_deref())
            }
            _ => None,
        })
        .collect();
    assert_eq!(calls, [Some("agent-1")], "{updates:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn files_written_before_claude_crashed_are_still_outputs() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let partial = harness.scratch(task.id).join("partial.csv");
    harness.play(&format!(
        "{HANDSHAKE}<\n{INIT}run mkdir -p {} && printf a,b > {}\nexit 1\n",
        quoted(&harness.scratch(task.id)),
        quoted(&partial)
    ));
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "export", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(
        updates.iter().any(|update| matches!(
            update,
            Update::TurnFinished {
                outcome: TurnOutcome::Failed { .. }
            }
        )),
        "{updates:?}"
    );
    assert_eq!(streamed_outputs(&updates), [partial.as_path()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_outputs_of_an_unknown_task_are_refused() {
    let harness = Harness::start("");
    let client = harness.client().await;

    let error = client
        .outputs("0190f0e2-6c1e-7b1a-9f00-00000000ffff".parse().unwrap())
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::UnknownTask),
        "{error:?}"
    );
}

/// Runs one turn of `task` that writes each of `files`, in the shell.
async fn write_files(
    harness: &Harness,
    client: &concierge_client::Client,
    task: TaskId,
    files: &[&Path],
) {
    let command = files
        .iter()
        .map(|file| {
            format!(
                "mkdir -p {} && printf x > {}",
                quoted(file.parent().unwrap()),
                quoted(file)
            )
        })
        .collect::<Vec<_>>()
        .join(" && ");
    harness.play(&format!(
        "{HANDSHAKE}<\n{INIT}{}{RESULT}",
        tool_call("b", "Bash", r#"{"command":"write"}"#, &command, false)
    ));
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "write", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

fn modified_at(path: &Path, seconds: u64) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_projects_outputs_are_its_tasks_files_newest_first_without_work_files_or_deleted_ones() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let new_task = || {
        client.create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
    };
    let first = new_task().await.unwrap();
    let second = new_task().await.unwrap();
    let outside = client.create_task(ApprovalMode::Auto).await.unwrap();
    let old = harness.scratch(first.id).join("old.md");
    let gone = harness.scratch(first.id).join("gone.md");
    let new = harness.scratch(second.id).join("new.md");
    let work = harness
        .scratch(second.id)
        .join("forms")
        .join(".playwright-cli")
        .join("page.yml");
    let elsewhere = harness.scratch(outside.id).join("elsewhere.md");
    write_files(&harness, &client, first.id, &[&old, &gone]).await;
    write_files(&harness, &client, second.id, &[&new, &work]).await;
    write_files(&harness, &client, outside.id, &[&elsewhere]).await;
    modified_at(&old, 1_000);
    modified_at(&new, 2_000);
    fs::remove_file(&gone).unwrap();
    // Archived Tasks keep their Outputs in the Project's list.
    client.archive(second.id).await.unwrap();

    let outputs = client.project_outputs(project.id).await.unwrap();

    let listed: Vec<_> = outputs
        .iter()
        .map(|output| {
            (
                output.task,
                output.path.as_path(),
                output.change,
                output.modified,
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            (
                second.id,
                new.as_path(),
                OutputChange::Created,
                Some(2_000_000)
            ),
            (
                first.id,
                old.as_path(),
                OutputChange::Created,
                Some(1_000_000)
            ),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_outputs_of_an_unknown_project_are_refused() {
    let harness = Harness::start("");
    let client = harness.client().await;

    let error = client
        .project_outputs("0190f0e2-6c1e-7b1a-9f00-00000000ffff".parse().unwrap())
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::UnknownProject),
        "{error:?}"
    );
}
