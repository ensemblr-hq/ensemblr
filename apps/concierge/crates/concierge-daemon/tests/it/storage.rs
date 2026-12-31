//! Storage driven through `concierge-client` (ADR 0051): what Concierge
//! keeps on disk, deleted Tasks included, and moving it to the trash only
//! where the daemon recorded it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::support::{Fake, HANDSHAKE, Harness, turn_finished, updates_until};
use concierge_client::{
    Client, StorageItem, StorageItemKind, StorageReport, TaskInfo, TaskStorage,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness as TaskHarness, OutputChange, TaskId};
use ensemblr_sandbox::claude_projects_entry;

/// A turn whose `claude` writes `report.md` in the Scratch and
/// `summary.md` beside `notes`, and adds a line to `notes`, through its
/// file tools.
fn writing_turn(scratch: &Path, notes: &Path) -> String {
    let mut scenario = format!(
        "{HANDSHAKE}<\n> {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{{{session_id}}}}\"}}\n"
    );
    let report = scratch.join("report.md");
    let summary = notes.with_file_name("summary.md");
    for (call, tool, path, command) in [
        (
            "write-1",
            "Write",
            &report,
            format!("printf '# Report' > '{}'", report.display()),
        ),
        (
            "edit-1",
            "Edit",
            &notes.to_owned(),
            format!("printf 'Milk\\n' >> '{}'", notes.display()),
        ),
        // The test writes it after the turn: the daemon tells created from
        // changed by whether the file was there when it read the call, and
        // the fake would race it.
        ("write-2", "Write", &summary, String::new()),
    ] {
        writeln!(
            scenario,
            r#"> {{"type":"assistant","message":{{"id":"m-{call}","content":[{{"type":"tool_use","id":"{call}","name":"{tool}","input":{{"file_path":"{}"}}}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":null}}"#,
            path.display()
        )
        .unwrap();
        if !command.is_empty() {
            writeln!(scenario, "run {command}").unwrap();
        }
        writeln!(
            scenario,
            r#"> {{"type":"user","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{call}","content":"done","is_error":false}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":null}}"#
        )
        .unwrap();
    }
    scenario.push_str(
        "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"Done\",\"session_id\":\"{{session_id}}\"}\n",
    );
    scenario
}

/// The entry Claude Code keeps for `task`'s Scratch, with a transcript in
/// it.
fn scratch_entry(harness: &Harness, task: TaskId) -> PathBuf {
    let entry = claude_projects_entry(&harness.home(), &harness.scratch(task));
    fs::create_dir_all(&entry).unwrap();
    fs::write(entry.join("session.jsonl"), "{}\n").unwrap();
    entry
}

/// `task` as `report` lists it.
fn listed(report: &StorageReport, task: TaskId) -> &TaskStorage {
    report
        .tasks
        .iter()
        .find(|listed| listed.id == task)
        .unwrap_or_else(|| panic!("{task} isn't listed: {report:?}"))
}

/// The item at `path` in `task`.
fn item<'a>(task: &'a TaskStorage, path: &Path) -> &'a StorageItem {
    task.items
        .iter()
        .find(|item| item.path == path)
        .unwrap_or_else(|| panic!("{} isn't listed: {task:?}", path.display()))
}

/// What the home trash holds, by name: Finder's `.Trash` on macOS.
fn trashed(harness: &Harness) -> Vec<String> {
    let files = if cfg!(target_os = "macos") {
        harness.home().join(".Trash")
    } else {
        harness.home().join(".local/share/Trash/files")
    };
    let mut names: Vec<String> = fs::read_dir(files).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        },
    );
    names.sort();
    names
}

/// Makes `path` look last changed an hour ago.
fn age(path: &Path) {
    let hour_ago = SystemTime::now() - Duration::from_secs(3600);
    fs::File::open(path)
        .unwrap()
        .set_modified(hour_ago)
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn muse_storage_counts_shared_models_once_and_keeps_them_out_of_task_deletion() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        muse: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let shared = harness.data().join("muse/shared");
    fs::create_dir_all(&shared).unwrap();
    fs::write(shared.join("models.json"), b"catalogue").unwrap();
    let mut tasks = Vec::new();
    for contents in [b"one".as_slice(), b"second".as_slice()] {
        let task = client
            .create_task_on(
                Some(TaskHarness::Muse),
                Some(AccessLevel::FullAccess),
                Some(ApprovalMode::Ask),
                None,
                Vec::new(),
                Some(Vec::new()),
            )
            .await
            .unwrap();
        let data = harness.data().join("muse").join(task.id.to_string());
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("session.jsonl"), contents).unwrap();
        tasks.push(task.id);
    }
    let report = client.storage().await.unwrap();
    assert_eq!(report.totals.muse_sessions, 18);
    assert!(
        report
            .tasks
            .iter()
            .all(|task| task.items.iter().all(|item| item.path != shared))
    );
    client.delete_task(tasks[0]).await.unwrap();
    assert_eq!(fs::read(shared.join("models.json")).unwrap(), b"catalogue");
    assert_eq!(client.storage().await.unwrap().totals.muse_sessions, 15);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_task_stays_in_storage_and_its_scratch_session_and_picked_outputs_go_to_the_trash()
 {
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
    harness.play(&writing_turn(&scratch, &notes));
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "write it up", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    fs::write(folder.join("summary.md"), "Done").unwrap();
    let entry = scratch_entry(&harness, task.id);

    let live = client.storage().await.unwrap();
    let listed_live = listed(&live, task.id);
    assert_eq!(listed_live.deleted, None);
    assert!(!item(listed_live, &scratch).removable);
    assert!(!item(listed_live, &entry).removable);
    let output = item(listed_live, &notes);
    assert!(output.exists && output.removable && !output.cleanup);
    let summary = folder.join("summary.md");
    assert!(matches!(
        item(listed_live, &summary).kind,
        StorageItemKind::Output {
            change: OutputChange::Created,
            ..
        }
    ));
    assert!(matches!(
        item(listed_live, &scratch.join("report.md")).kind,
        StorageItemKind::Output {
            in_scratch: true,
            ..
        }
    ));
    let refused = client.trash_files(vec![scratch.clone()]).await.unwrap();
    assert_eq!(refused.trashed, Vec::<PathBuf>::new());
    assert!(
        refused.refused[0].reason.contains("still uses it"),
        "{refused:?}"
    );
    assert!(scratch.exists());
    assert_eq!(
        client.task_storage(task.id).await.unwrap().items,
        listed_live.items
    );

    // Both picked, but only the file the Task created goes: it changed
    // `notes`, which was there before it.
    client
        .delete_task_trashing(task.id, vec![notes.clone(), summary.clone()])
        .await
        .unwrap();

    let kept = listed(&client.storage().await.unwrap(), task.id).clone();
    assert!(!scratch.exists(), "{kept:?}");
    assert!(!entry.exists(), "{kept:?}");
    assert!(!summary.exists(), "{kept:?}");
    assert!(notes.exists());
    let after = client.storage().await.unwrap();
    let deleted = listed(&after, task.id);
    assert!(deleted.deleted.is_some());
    assert!(
        !item(deleted, &summary).exists,
        "an Output stays listed when gone"
    );
    assert!(item(deleted, &notes).exists);
    let in_trash = trashed(&harness);
    for name in [task.id.to_string(), "summary.md".to_owned()] {
        assert!(in_trash.contains(&name), "{name} not in {in_trash:?}");
    }
    assert_eq!(client.list_tasks(false).await.unwrap(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn cleaning_up_deleted_tasks_takes_their_scratch_and_session_and_the_totals_drop_by_it() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let kept = client
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let gone = client
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    client.delete_task(gone.id).await.unwrap();
    // What a deletion before Storage left behind.
    for task in [kept.id, gone.id] {
        let scratch = harness.scratch(task);
        fs::create_dir_all(scratch.join("attachments")).unwrap();
        fs::write(scratch.join("draft.md"), [b'x'; 100]).unwrap();
        fs::write(scratch.join("attachments/a.png"), [b'x'; 50]).unwrap();
        scratch_entry(&harness, task);
    }
    let home_notes = harness.home().join("notes.md");
    fs::write(&home_notes, "mine").unwrap();

    let before = client.storage().await.unwrap();
    let cleanup: Vec<PathBuf> = before
        .deleted_task_cleanup()
        .iter()
        .map(|item| item.path.clone())
        .collect();
    let expected = vec![
        harness.scratch(gone.id),
        claude_projects_entry(&harness.home(), &harness.scratch(gone.id)),
    ];
    assert_eq!(cleanup.len(), 2, "{cleanup:?}");
    for path in &expected {
        assert!(
            cleanup.contains(path),
            "{} not in {cleanup:?}",
            path.display()
        );
    }
    assert_eq!(before.totals.attachments, 100);
    let size: u64 = before
        .deleted_task_cleanup()
        .iter()
        .map(|item| item.size)
        .sum();

    let outcome = client.trash_files(cleanup).await.unwrap();

    assert_eq!(outcome.trashed.len(), 2, "{outcome:?}");
    assert_eq!(outcome.refused, [], "{outcome:?}");
    assert_eq!(outcome.freed, size);
    // The database is measured too, and nothing here writes to it.
    let files = |totals: concierge_client::StorageTotals| totals.sum() - totals.database;
    assert_eq!(
        files(outcome.report.totals),
        files(before.totals) - size,
        "{:?} then {:?}",
        before.totals,
        outcome.report.totals
    );
    assert!(harness.scratch(kept.id).exists());
    assert!(home_notes.exists());
    assert_eq!(
        outcome.report.deleted_task_cleanup(),
        Vec::<&StorageItem>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_task_leaves_the_list_once_nothing_it_made_is_left_on_disk() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let mut tasks = Vec::new();
    for _ in 0..3 {
        let task = client
            .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
            .await
            .unwrap();
        tasks.push(task.id);
    }
    let [live, empty, leftover] = tasks[..] else {
        unreachable!("three Tasks were created");
    };
    client.delete_task(empty).await.unwrap();
    client.delete_task(leftover).await.unwrap();
    // What a deletion before Storage left behind: an empty file takes no
    // space, but it is there.
    let scratch = harness.scratch(leftover);
    fs::create_dir_all(&scratch).unwrap();
    fs::write(scratch.join("draft.md"), "").unwrap();

    let before = client.storage().await.unwrap();

    assert_eq!(before.hidden_deleted_tasks, 1, "{before:?}");
    assert!(
        before.tasks.iter().all(|task| task.id != empty),
        "{before:?}"
    );
    assert!(listed(&before, live).deleted.is_none());
    assert_eq!(listed(&before, leftover).size, 0);

    let outcome = client.trash_files(vec![scratch.clone()]).await.unwrap();

    assert_eq!(outcome.trashed, [scratch], "{outcome:?}");
    assert_eq!(outcome.report.hidden_deleted_tasks, 2, "{outcome:?}");
    let ids: Vec<TaskId> = outcome.report.tasks.iter().map(|task| task.id).collect();
    assert_eq!(ids, [live]);
    // The history keeps the deleted Task: its files can still be asked for.
    assert!(client.task_storage(empty).await.unwrap().deleted.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn orphans_are_settled_scratch_folders_and_entries_no_task_owns() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let unknown = "01a12951-fd26-70dc-990e-146688953de6";
    let orphan = harness.data().join("scratch").join(unknown);
    fs::create_dir_all(&orphan).unwrap();
    age(&orphan);
    let fresh = harness
        .data()
        .join("scratch/01a12952-0000-7000-8000-000000000000");
    fs::create_dir_all(&fresh).unwrap();
    fs::create_dir_all(harness.data().join("scratch/not-a-task")).unwrap();
    let entry = claude_projects_entry(&harness.home(), &orphan);
    fs::create_dir_all(&entry).unwrap();
    fs::write(entry.join("x.jsonl"), "{}\n").unwrap();
    let theirs = harness.home().join(".claude/projects/-home-someone-else");
    fs::create_dir_all(&theirs).unwrap();

    let report = client.storage().await.unwrap();

    let paths: Vec<&Path> = report
        .orphans
        .iter()
        .map(|item| item.path.as_path())
        .collect();
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert!(paths.contains(&orphan.as_path()) && paths.contains(&entry.as_path()));
    let mut picked: Vec<PathBuf> = report
        .removable_orphans()
        .iter()
        .map(|item| item.path.clone())
        .collect();
    // Asking twice moves it once.
    picked.push(orphan.clone());
    let outcome = client.trash_files(picked).await.unwrap();
    assert_eq!(outcome.trashed.len(), 2, "{outcome:?}");
    assert_eq!(outcome.refused, [], "{outcome:?}");
    assert!(!orphan.exists() && !entry.exists());
    assert!(fresh.exists() && theirs.exists());
    assert_eq!(outcome.report.orphans, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_moves_nothing_it_did_not_record() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let mine = harness.home().join("unrecorded.txt");
    fs::write(&mine, "keep").unwrap();
    let database = harness.data().join("concierge.db");

    let outcome = client
        .trash_files(vec![
            mine.clone(),
            database.clone(),
            harness.home(),
            PathBuf::from("relative/x"),
        ])
        .await
        .unwrap();

    assert_eq!(outcome.trashed, Vec::<PathBuf>::new(), "{outcome:?}");
    assert_eq!(outcome.refused.len(), 4);
    assert!(mine.exists() && database.exists());
    assert_eq!(trashed(&harness), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_speech_model_goes_to_the_trash_and_its_total_with_it() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let models = harness.data().join("models");
    fs::create_dir_all(&models).unwrap();
    fs::write(models.join("ggml-base.en-q8_0.bin"), [0_u8; 4096]).unwrap();

    let report = client.storage().await.unwrap();
    let model = report.speech_model.clone().unwrap();
    assert_eq!(model.kind, StorageItemKind::SpeechModel);
    assert_eq!(report.totals.speech_models, 4096);

    let outcome = client.trash_files(vec![model.path]).await.unwrap();

    assert_eq!(outcome.freed, 4096);
    assert!(!models.exists());
    assert_eq!(outcome.report.speech_model, None);
    assert_eq!(outcome.report.totals.speech_models, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tasks_work_folder_is_listed_on_its_own_and_its_work_files_are_not() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let scratch = harness.scratch(task.id);
    let work = scratch.join(".work");
    let report = scratch.join("report.md");
    harness.play(&format!(
        "{HANDSHAKE}<\n> {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{{{session_id}}}}\"}}\n\
         run printf 'page: 1' > '{}' && printf '# Gaps' > '{}'\n\
         > {{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"Done\",\"session_id\":\"{{{{session_id}}}}\"}}\n",
        work.join("page-1.yml").display(),
        report.display()
    ));
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "check the forms", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert_eq!(client.outputs(task.id).await.unwrap().len(), 2);

    let storage = client.storage().await.unwrap();
    let live = listed(&storage, task.id);
    let folder = item(live, &work);
    assert_eq!(folder.kind, StorageItemKind::WorkFolder);
    assert!(folder.exists && folder.directory && folder.removable && !folder.cleanup);
    assert!(folder.size > 0);
    assert!(item(live, &report).exists);
    assert!(
        live.items
            .iter()
            .all(|item| !item.path.starts_with(&work) || item.path == work),
        "a Work file is listed on its own: {live:?}"
    );
    // The Scratch counts the work folder; the Task's size doesn't add it again.
    assert_eq!(live.size, item(live, &scratch).size);

    let outcome = client.trash_files(vec![work.clone()]).await.unwrap();

    assert_eq!(outcome.trashed, std::slice::from_ref(&work), "{outcome:?}");
    assert!(!work.exists() && scratch.exists());
    let after = listed(&outcome.report, task.id);
    assert!(
        after.items.iter().all(|item| item.path != work),
        "{after:?}"
    );
}

/// A Task on `harness` that has run one turn, made through `client`. Returns
/// it.
async fn task_after_a_turn(client: &Client, harness: TaskHarness) -> TaskInfo {
    let task = client
        .create_task_on(
            Some(harness),
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    task
}

/// A Codex Task of the daemon of `harness` that has run a turn, so Codex gave
/// it a thread, made through `client`. Returns the Task and the thread.
async fn codex_task(harness: &Harness, client: &Client) -> (TaskId, String) {
    let task = task_after_a_turn(client, TaskHarness::Codex).await;
    (task.id, harness.codex_threads().remove(0))
}

fn with_codex() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        ..Fake::default()
    })
}

/// What a Codex Task leaves: its state directory, and its rollout under
/// Codex's home. Also a state directory and a rollout of other Tasks, which
/// must never be touched.
struct CodexFiles {
    state: PathBuf,
    rollout: PathBuf,
    other_state: PathBuf,
    other_rollout: PathBuf,
}

fn codex_files(harness: &Harness, task: TaskId, thread: &str) -> CodexFiles {
    let sessions = harness.home().join(".codex/sessions/2026/01/02");
    let write = |path: PathBuf, text: &str| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    };
    let rollout_name = |thread: &str| format!("rollout-2026-01-02T03-04-05-{thread}.jsonl");
    CodexFiles {
        state: write(
            harness
                .data()
                .join("codex")
                .join(task.to_string())
                .join("state_5.sqlite"),
            "state",
        )
        .parent()
        .unwrap()
        .to_owned(),
        rollout: write(sessions.join(rollout_name(thread)), "{}\n{}\n"),
        other_state: write(
            harness.data().join("codex/someone-else/state_5.sqlite"),
            "state",
        ),
        other_rollout: write(
            sessions.join(rollout_name("00000000-0000-7000-8000-000000000000")),
            "{}\n",
        ),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_lists_its_state_directory_and_rollout_and_deleting_it_moves_both_to_the_trash()
 {
    let harness = with_codex();
    let client = harness.client().await;
    let (task, thread) = codex_task(&harness, &client).await;
    let files = codex_files(&harness, task, &thread);

    let live = client.storage().await.unwrap();
    let listed_live = listed(&live, task);
    for path in [&files.state, &files.rollout] {
        let found = item(listed_live, path);
        assert_eq!(found.kind, StorageItemKind::Codex);
        assert!(found.exists && found.size > 0);
        assert!(!found.removable && !found.cleanup, "{found:?}");
    }
    assert!(
        listed_live
            .items
            .iter()
            .all(|item| item.path != files.other_state && item.path != files.other_rollout),
        "{listed_live:?}"
    );
    assert!(live.totals.codex_sessions > 0);
    assert_eq!(live.totals.claude_sessions, 0);
    let refused = client
        .trash_files(vec![files.rollout.clone()])
        .await
        .unwrap();
    assert_eq!(refused.trashed, Vec::<PathBuf>::new());
    assert!(files.rollout.exists());

    client.delete_task(task).await.unwrap();

    assert!(!files.state.exists() && !files.rollout.exists());
    assert!(files.other_state.exists() && files.other_rollout.exists());
    let in_trash = trashed(&harness);
    for name in [
        "state_5.sqlite".to_owned(),
        files
            .rollout
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
    ] {
        let found = in_trash.contains(&name) || in_trash.contains(&task.to_string());
        assert!(found, "{name} not in {in_trash:?}");
    }
}

/// Another session of the user's own is never touched.
#[tokio::test(flavor = "multi_thread")]
async fn a_pi_task_lists_its_session_directory_and_deleting_it_moves_that_to_the_trash() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        pi: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = task_after_a_turn(&client, TaskHarness::Pi).await;
    let sessions = harness.home().join(".pi/agent/sessions");
    let mut own: Vec<PathBuf> = fs::read_dir(&sessions)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(own.len(), 1, "{own:?}");
    let own = own.remove(0);
    let other = sessions.join("--home--/2026-01-02T03-04-05-000Z_other.jsonl");
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    fs::write(&other, "{}\n").unwrap();

    let live = client.storage().await.unwrap();
    let found = item(listed(&live, task.id), &own);

    assert_eq!(found.kind, StorageItemKind::Pi);
    assert!(found.exists && found.directory && found.size > 0);
    assert!(!found.removable && !found.cleanup, "{found:?}");
    assert!(live.totals.pi_sessions > 0);
    assert_eq!(live.totals.claude_sessions, 0);

    client.delete_task(task.id).await.unwrap();

    assert!(!own.exists());
    assert!(other.exists());
    let name = own.file_name().unwrap().to_string_lossy().into_owned();
    assert!(trashed(&harness).contains(&name), "{:?}", trashed(&harness));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_codex_task_with_only_its_codex_files_left_is_listed_and_they_go_to_the_trash_from_their_roots()
 {
    let harness = with_codex();
    let client = harness.client().await;
    let (task, thread) = codex_task(&harness, &client).await;
    client.delete_task(task).await.unwrap();
    // What a deletion before Storage listed these left behind.
    let files = codex_files(&harness, task, &thread);

    let before = client.storage().await.unwrap();

    let deleted = listed(&before, task);
    assert!(deleted.deleted.is_some());
    assert_eq!(before.hidden_deleted_tasks, 0, "{before:?}");
    for path in [&files.state, &files.rollout] {
        let found = item(deleted, path);
        assert!(
            found.exists && found.removable && found.cleanup,
            "{found:?}"
        );
    }

    let outcome = client
        .trash_files(vec![
            files.state.clone(),
            files.rollout.clone(),
            files.other_state.clone(),
            files.other_rollout.clone(),
        ])
        .await
        .unwrap();

    let mut moved = outcome.trashed.clone();
    moved.sort();
    let mut expected = vec![files.state.clone(), files.rollout.clone()];
    expected.sort();
    assert_eq!(moved, expected, "{outcome:?}");
    assert_eq!(outcome.refused.len(), 2, "{outcome:?}");
    assert!(files.other_state.exists() && files.other_rollout.exists());
    assert_eq!(outcome.report.hidden_deleted_tasks, 1, "{outcome:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_code_task_lists_no_codex_files_and_counts_none() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let task = client
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let entry = scratch_entry(&harness, task.id);
    // Files where a Codex Task's would be belong to no Claude Code Task.
    fs::create_dir_all(harness.data().join("codex").join(task.id.to_string())).unwrap();
    fs::write(
        harness
            .data()
            .join("codex")
            .join(task.id.to_string())
            .join("x"),
        "x",
    )
    .unwrap();

    let report = client.storage().await.unwrap();

    let found = listed(&report, task.id);
    assert_eq!(item(found, &entry).kind, StorageItemKind::ClaudeCode);
    assert!(
        found
            .items
            .iter()
            .all(|item| item.kind != StorageItemKind::Codex)
    );
    assert_eq!(report.totals.codex_sessions, 0);
    assert!(report.totals.claude_sessions > 0);
}
