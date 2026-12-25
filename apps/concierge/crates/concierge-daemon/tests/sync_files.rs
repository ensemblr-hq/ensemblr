//! What syncs as files between two Machines of one Account, each a daemon
//! with its own data directory and home, through one Sync server on loopback
//! (ADR 0074, 0075, 0076): a Task's Scratch and Claude Code transcript, a
//! Project's Instructions and Memory with a conflicting edit, and Folders
//! each Machine maps to a path of its own.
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
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use concierge_client::{Client, FolderTarget, TaskEvent, TaskListEvent, Update};
use concierge_core::{AccessLevel, ApprovalMode, ProjectId, TaskId};
use ensemblr_sandbox::claude_projects_entry;
use support::server::{Server, open};
use support::{HANDSHAKE, Harness, PATIENCE, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";

/// What starts a turn: the init line.
const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";

/// What ends it.
const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"ok\",\"session_id\":\"{{session_id}}\"}\n";

/// A turn that answers at once, with nothing written.
fn quick() -> String {
    format!(
        "{HANDSHAKE}<\n{INIT}> {{\"type\":\"assistant\",\"message\":{{\"id\":\"m1\",\"content\":[{{\"type\":\"text\",\"text\":\"Hello\"}}]}},\"session_id\":\"{{{{session_id}}}}\",\"parent_tool_use_id\":null}}\n{RESULT}"
    )
}

/// The shell that finds this `claude`'s transcript, in `$t`: the entry of
/// the directory it runs in, and the session it was started with.
const FIND_TRANSCRIPT: &str = "t=\"$HOME/.claude/projects/$(pwd -P | sed 's/[^A-Za-z0-9]/-/g')/$(sed -n 's/^--session-id=//p;s/^--resume=//p' \"$FAKE_CLAUDE_ARGS\").jsonl\"";

/// A turn that copies the transcript it finds when it starts to `seen`,
/// writes `files` into `scratch` and appends a line saying `marker` to the
/// transcript, as Claude Code would.
fn turn(scratch: &Path, files: &[(&str, &str)], marker: &str, seen: &Path) -> String {
    let mut steps = format!("{HANDSHAKE}<\n{INIT}");
    writeln!(
        steps,
        "run {FIND_TRANSCRIPT}; cat \"$t\" > '{}' 2>/dev/null; mkdir -p \"$(dirname \"$t\")\"; echo '{{\"turn\":\"{marker}\"}}' >> \"$t\"",
        seen.display()
    )
    .unwrap();
    for (name, text) in files {
        let path = scratch.join(name);
        writeln!(
            steps,
            "run mkdir -p '{}' && printf '%s' '{text}' > '{}'",
            path.parent().unwrap().display(),
            path.display()
        )
        .unwrap();
    }
    steps.push_str(RESULT);
    steps
}

/// Two daemons signed in to one Account on one server.
struct Pair {
    _server: Server,
    a: Harness,
    b: Harness,
    ac: Client,
    bc: Client,
}

impl Pair {
    async fn start() -> Self {
        let server = Server::start(open()).await;
        let (a, b) = (Harness::start(&quick()), Harness::start(&quick()));
        let (ac, bc) = (a.client().await, b.client().await);
        server.sign_in(&ac, ADA).await;
        server.sign_in(&bc, ADA).await;
        Self {
            _server: server,
            a,
            b,
            ac,
            bc,
        }
    }
}

/// Calls `check` until it answers, failing the test if it doesn't in time.
async fn until<T, F, Fut>(what: &str, mut check: F) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<T>>,
{
    timeout(PATIENCE, async {
        loop {
            if let Some(found) = check().await {
                return found;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// The text of the file at `path`, once it is there.
async fn file_with(what: &str, path: PathBuf, text: &str) {
    until(what, || async {
        (fs::read_to_string(&path).ok()? == text).then_some(())
    })
    .await;
}

/// Sends `text` in `task` and waits for the turn to end.
async fn say(client: &Client, task: TaskId, text: &str) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

/// The Claude Code session `harness`'s last `claude` ran.
fn session(harness: &Harness) -> String {
    harness
        .arguments()
        .iter()
        .find_map(|argument| {
            argument
                .strip_prefix("--session-id=")
                .or_else(|| argument.strip_prefix("--resume="))
                .map(str::to_owned)
        })
        .unwrap()
}

/// Where `harness`'s `claude` keeps the transcript of `session` for a Task
/// at Full access, which runs in the home directory.
fn transcript(harness: &Harness, session: &str) -> PathBuf {
    claude_projects_entry(&harness.home(), &harness.home()).join(format!("{session}.jsonl"))
}

/// The Memory folder of `project` on `harness`.
fn memory(harness: &Harness, project: ProjectId) -> PathBuf {
    harness.data().join("memory").join(project.to_string())
}

/// The Conflict copies `client`'s Project shows once it shows any.
async fn badge(machine: &str, client: &Client) -> Vec<PathBuf> {
    until(&format!("a conflict copy on {machine}"), || async {
        let conflicts = client.list_projects().await.ok()?[0].conflicts.clone();
        (!conflicts.is_empty()).then_some(conflicts)
    })
    .await
}

fn text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

/// Writes `text` to `path`, and makes it the file's modification time an
/// hour from now, so it is the newer of two edits whichever clock ran first.
fn written_later(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() + Duration::from_secs(3600))
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tasks_scratch_and_transcript_follow_it_to_the_machine_that_continues_it() {
    let pair = Pair::start().await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    let (a_seen, b_seen) = (pair.a.home().join("seen"), pair.b.home().join("seen"));
    pair.a.play(&turn(
        &pair.a.scratch(task),
        &[("report.md", "# Report"), ("out/data.csv", "1,2")],
        "a1",
        &a_seen,
    ));
    say(&pair.ac, task, "first, from A").await;

    // The Scratch comes down on B as soon as A's turn ends.
    file_with(
        "A's report on B",
        pair.b.scratch(task).join("report.md"),
        "# Report",
    )
    .await;
    file_with(
        "A's data on B",
        pair.b.scratch(task).join("out/data.csv"),
        "1,2",
    )
    .await;

    // B continues the Task: its `claude` finds A's transcript where it
    // looks, and what it makes goes back.
    pair.b.play(&turn(
        &pair.b.scratch(task),
        &[("b.txt", "from B")],
        "b1",
        &b_seen,
    ));
    say(&pair.bc, task, "second, from B").await;
    assert_eq!(text(&b_seen).as_deref(), Some("{\"turn\":\"a1\"}\n"));
    file_with(
        "B's file on A",
        pair.a.scratch(task).join("b.txt"),
        "from B",
    )
    .await;

    // A continues it again: before its turn starts, the transcript it finds
    // holds both turns.
    pair.a.play(&turn(
        &pair.a.scratch(task),
        &[("c.txt", "from A again")],
        "a2",
        &a_seen,
    ));
    say(&pair.ac, task, "third, from A").await;
    assert_eq!(
        text(&a_seen).as_deref(),
        Some("{\"turn\":\"a1\"}\n{\"turn\":\"b1\"}\n")
    );
    // The transcripts name their own Machine's directories.
    let session = session(&pair.a);
    assert_ne!(
        transcript(&pair.a, &session).parent(),
        transcript(&pair.b, &session).parent()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conflicting_edit_of_a_projects_instructions_leaves_a_conflict_copy_and_a_badge_on_both_machines()
 {
    let mut pair = Pair::start().await;
    let project = pair
        .ac
        .create_project("Taxes", Vec::new())
        .await
        .unwrap()
        .id;
    let (a_file, b_file) = (
        pair.a.project_directory(project).join("CLAUDE.md"),
        pair.b.project_directory(project).join("CLAUDE.md"),
    );
    let base = "Intro\n\nRule: be brief.\n\nEnd\n";
    fs::write(&a_file, base).unwrap();
    let a_memory = memory(&pair.a, project);
    fs::create_dir_all(&a_memory).unwrap();
    fs::write(a_memory.join("MEMORY.md"), "- [facts](facts.md)\n").unwrap();
    fs::write(a_memory.join("facts.md"), "Ada files in April.\n").unwrap();
    // A turn ends in the Project, which sends its files.
    let first = pair
        .ac
        .create_task_with(ApprovalMode::Auto, Some(project), Vec::new())
        .await
        .unwrap();
    say(&pair.ac, first.id, "hello").await;

    file_with("Instructions on B", b_file.clone(), base).await;
    file_with(
        "Memory on B",
        memory(&pair.b, project).join("facts.md"),
        "Ada files in April.\n",
    )
    .await;
    assert!(
        pair.bc.list_projects().await.unwrap()[0]
            .conflicts
            .is_empty(),
        "nothing conflicts yet"
    );

    // B is off while both edit the same line, B's edit the later.
    pair.b.stop().await;
    fs::write(&a_file, "Intro\n\nRule: be very brief.\n\nEnd\n").unwrap();
    let second = pair
        .ac
        .create_task_with(ApprovalMode::Auto, Some(project), Vec::new())
        .await
        .unwrap();
    say(&pair.ac, second.id, "hello again").await;
    // The log's version is as new as the clock reading of the event that sent
    // it, which A makes after its turn ends; B's file is made the later by
    // its modification time, whichever clock ran first.
    written_later(&b_file, "Intro\n\nRule: be thorough.\n\nEnd\n");
    pair.b.restart();
    pair.bc = pair.b.client().await;

    // B's edit is the newer, so it stays the Instructions, and A's is kept
    // beside it. The Project shows the badge, by absolute path.
    let copies = badge("B", &pair.bc).await;
    assert_eq!(copies.len(), 1);
    assert!(copies[0].is_absolute(), "{copies:?}");
    assert!(
        copies[0]
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("CLAUDE.conflict-"),
        "{copies:?}"
    );
    assert_eq!(
        text(&copies[0]).as_deref(),
        Some("Intro\n\nRule: be very brief.\n\nEnd\n")
    );
    assert_eq!(
        text(&b_file).as_deref(),
        Some("Intro\n\nRule: be thorough.\n\nEnd\n")
    );

    // Both reach A: the later version is its Instructions and it has the
    // copy and the badge too.
    file_with(
        "B's version on A",
        a_file.clone(),
        "Intro\n\nRule: be thorough.\n\nEnd\n",
    )
    .await;
    let on_a = badge("A", &pair.ac).await;
    assert!(
        on_a[0].starts_with(pair.a.project_directory(project)),
        "{on_a:?}"
    );
    assert_eq!(
        text(&on_a[0]).as_deref(),
        Some("Intro\n\nRule: be very brief.\n\nEnd\n")
    );

    // Deleting the copy on A clears the badge on both.
    fs::remove_file(&on_a[0]).unwrap();
    let third = pair
        .ac
        .create_task_with(ApprovalMode::Auto, Some(project), Vec::new())
        .await
        .unwrap();
    say(&pair.ac, third.id, "tidy").await;
    until("no badge on B", || async {
        pair.bc.list_projects().await.ok()?[0]
            .conflicts
            .is_empty()
            .then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_one_machine_attached_is_unmapped_on_the_other_until_it_maps_it() {
    let pair = Pair::start().await;
    let mut list = pair.bc.subscribe_task_list().await.unwrap();
    let taxes = pair.a.folder("Taxes");
    let task = pair
        .ac
        .create_task_with(ApprovalMode::Auto, None, vec![taxes.clone()])
        .await
        .unwrap();
    // The Task reaches the other Machine with its first message (ADR 0097).
    let mut watching = pair.ac.subscribe_task(task.id).await.unwrap();
    pair.ac
        .send_message(task.id, "the first message", Vec::new())
        .await
        .unwrap();
    updates_until(&mut watching, turn_finished).await;
    let listed = |client: &Client| {
        let client = client.clone();
        async move {
            client
                .list_tasks(false)
                .await
                .ok()?
                .into_iter()
                .find(|info| info.id == task.id)
        }
    };

    loop {
        let update = timeout(PATIENCE, list.next()).await.unwrap().unwrap();
        if let TaskListEvent::Changed(changed) = update
            && changed.id == task.id
        {
            assert_eq!(changed.places.len(), 1);
            assert_eq!(changed.places[0].folder, taxes);
            break;
        }
    }
    let on_b = until("the Task on B", || listed(&pair.bc)).await;
    assert_eq!(on_b.places.len(), 1);
    assert_eq!(on_b.places[0].folder, taxes);
    assert_eq!(on_b.places[0].here, None);
    assert!(on_b.places[0].attached_on.is_some());
    let on_a = listed(&pair.ac).await.unwrap();
    assert_eq!(on_a.places[0].here.as_deref(), Some(taxes.as_path()));
    assert_eq!(on_a.places[0].attached_on, None);

    // B maps it, and its clients hear the Task changed.
    let mine = pair.b.folder("My Taxes");
    let mut subscription = pair.bc.subscribe_task(task.id).await.unwrap();
    pair.bc
        .map_folder(
            FolderTarget::Task { id: task.id },
            taxes.clone(),
            Some(mine.clone()),
        )
        .await
        .unwrap();
    loop {
        let update = timeout(PATIENCE, subscription.next())
            .await
            .expect("the Task to change")
            .unwrap();
        if let TaskEvent::Update(Update::TaskChanged { task: changed }) = update
            && changed
                .places
                .first()
                .and_then(|place| place.here.as_deref())
                == Some(mine.as_path())
        {
            break;
        }
    }
    assert_eq!(
        listed(&pair.bc).await.unwrap().places[0].here.as_deref(),
        Some(mine.as_path())
    );
    // A path that isn't a directory is refused.
    assert!(
        pair.bc
            .map_folder(
                FolderTarget::Task { id: task.id },
                taxes,
                Some(PathBuf::from("/no/such/directory"))
            )
            .await
            .is_err()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn mapping_a_projects_folder_tells_every_client_of_the_projects() {
    let pair = Pair::start().await;
    let bank = pair.a.folder("Bank");
    let project = pair
        .ac
        .create_project("Bank", vec![bank.clone()])
        .await
        .unwrap();
    let on_b = until("the Project on B", || async {
        pair.bc
            .list_projects()
            .await
            .ok()?
            .into_iter()
            .find(|known| known.id == project.id)
    })
    .await;
    assert_eq!(on_b.places.len(), 1);
    assert_eq!(on_b.places[0].here, None);
    let mut list = pair.bc.subscribe_task_list().await.unwrap();

    let mine = pair.b.folder("My Bank");
    pair.bc
        .map_folder(
            FolderTarget::Project { id: project.id },
            bank,
            Some(mine.clone()),
        )
        .await
        .unwrap();

    loop {
        let update = timeout(PATIENCE, list.next())
            .await
            .expect("the Projects to change")
            .unwrap();
        if matches!(update, TaskListEvent::ProjectsChanged) {
            break;
        }
    }
    let projects = pair.bc.list_projects().await.unwrap();
    assert_eq!(projects[0].places[0].here.as_deref(), Some(mine.as_path()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_projects_outputs_from_another_machine_are_where_this_one_has_them_or_name_the_machine() {
    let pair = Pair::start().await;
    let project = pair.ac.create_project("Taxes", Vec::new()).await.unwrap();
    let task = pair
        .ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    let summary = pair.a.project_directory(project.id).join("notes.md");
    // The Scratch's files are Outputs by being there; one outside it, in the
    // Project's directory, is one only when Claude's Write tool names it.
    let scenario = turn(
        &pair.a.scratch(task),
        &[("report.md", "# Report")],
        "a1",
        &pair.a.home().join("seen"),
    );
    let written = format!(
        "> {{\"type\":\"assistant\",\"message\":{{\"id\":\"m-w\",\"content\":[{{\"type\":\"tool_use\",\"id\":\"w1\",\"name\":\"Write\",\"input\":{{\"file_path\":\"{path}\",\"content\":\"notes\"}}}}]}},\"session_id\":\"{{{{session_id}}}}\",\"parent_tool_use_id\":null}}\n\
         run mkdir -p '{dir}' && printf notes > '{path}'\n\
         > {{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":[{{\"type\":\"tool_result\",\"tool_use_id\":\"w1\",\"content\":\"done\",\"is_error\":false}}]}},\"session_id\":\"{{{{session_id}}}}\",\"parent_tool_use_id\":null}}\n",
        path = summary.display(),
        dir = summary.parent().unwrap().display()
    );
    let scenario = scenario.strip_suffix(RESULT).unwrap();
    pair.a.play(&format!("{scenario}{written}{RESULT}"));
    say(&pair.ac, task, "write").await;
    let report = pair.b.scratch(task).join("report.md");
    file_with("A's report on B", report.clone(), "# Report").await;

    // B lists the Scratch file at its own Scratch, with a date, and the one
    // in the Project's directory, which only A has, by the Machine it is on,
    // with none.
    let listed = until("A's Outputs on B", || async {
        let outputs = pair.bc.project_outputs(project.id).await.ok()?;
        outputs
            .iter()
            .any(|output| output.path == report)
            .then_some(outputs)
    })
    .await;
    let here = listed.iter().find(|output| output.path == report).unwrap();
    assert_eq!(here.elsewhere, None);
    assert!(here.modified.is_some(), "{here:?}");
    let there_path = pair.b.project_directory(project.id).join("notes.md");
    let there = listed
        .iter()
        .find(|output| output.path == there_path)
        .unwrap();
    assert!(there.elsewhere.is_some(), "{there:?}");
    assert_eq!(there.modified, None);

    // A has both, as it recorded them.
    let on_a = pair.ac.project_outputs(project.id).await.unwrap();
    assert_eq!(on_a.len(), 2);
    assert!(on_a.iter().all(|output| output.elsewhere.is_none()));
}
