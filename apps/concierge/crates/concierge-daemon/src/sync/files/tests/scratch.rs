//! A Task's Scratch going up and coming down (ADR 0074).

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

use concierge_core::Task;
use concierge_event::{Event, FileContent, FilesEvent, ScratchFile, TaskEvent};
use concierge_protocol::TaskStatus;
use concierge_store::TaskSummary;

use super::support::{Machine, Server, chat, sequence};
use crate::sync::files::{catch_up_scratch, ended, scratch};
use crate::task::record::task_info;

async fn manifest(machine: &Machine, task: concierge_core::TaskId) -> Vec<(PathBuf, FileContent)> {
    machine
        .shared
        .store
        .read(move |reader| reader.scratch_files(task))
        .await
        .unwrap()
        .into_iter()
        .map(|entry| (entry.path, entry.content))
        .collect()
}

fn paths(files: &[(PathBuf, FileContent)]) -> Vec<String> {
    files
        .iter()
        .map(|(path, _)| path.display().to_string())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scratch_goes_up_when_a_turn_ends_and_comes_down_on_the_other_machine() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(1);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "report.md", "# Report\n");
    laptop.write(task.id(), "data/rows.csv", "a,b\n1,2\n");
    laptop.write(task.id(), ".work/shot.png", "png");
    laptop.write(task.id(), "attachments/receipt.pdf", "pdf");
    laptop.write(task.id(), ".claude/settings.json", "{}");

    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();

    let held = manifest(&laptop, task.id()).await;
    assert_eq!(
        paths(&held),
        [
            ".work/shot.png",
            "attachments/receipt.pdf",
            "data/rows.csv",
            "report.md"
        ],
        "the work folder and the Attachments sync; Claude Code's own configuration doesn't"
    );
    assert!(
        held.iter()
            .all(|(_, content)| matches!(content, FileContent::Stored(_)))
    );

    studio.take_from(&laptop).await;
    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();

    assert_eq!(
        studio.read(task.id(), "report.md").as_deref(),
        Some("# Report\n")
    );
    assert_eq!(
        studio.read(task.id(), "data/rows.csv").as_deref(),
        Some("a,b\n1,2\n")
    );
    assert_eq!(
        studio.read(task.id(), ".work/shot.png").as_deref(),
        Some("png")
    );
    assert_eq!(
        studio.read(task.id(), "attachments/receipt.pdf").as_deref(),
        Some("pdf")
    );
    assert_eq!(studio.read(task.id(), ".claude/settings.json"), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_turn_end_sends_only_what_changed_and_what_was_removed() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(2);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "keep.md", "kept");
    laptop.write(task.id(), "edit.md", "before");
    laptop.write(task.id(), "gone.md", "bye");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    studio.take_from(&laptop).await;
    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();

    laptop.write(task.id(), "edit.md", "after, longer");
    fs::remove_file(laptop.scratch(task.id()).join("gone.md")).unwrap();
    laptop.write(task.id(), "new.md", "new");
    let before = sequence(&laptop).await;
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();

    let after = sequence(&laptop).await;
    assert_eq!(
        after - before,
        1,
        "one event lists every change of the turn"
    );
    studio.take_from(&laptop).await;
    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();
    assert_eq!(studio.read(task.id(), "keep.md").as_deref(), Some("kept"));
    assert_eq!(
        studio.read(task.id(), "edit.md").as_deref(),
        Some("after, longer")
    );
    assert_eq!(studio.read(task.id(), "new.md").as_deref(), Some("new"));
    assert_eq!(
        studio.read(task.id(), "gone.md"),
        None,
        "a removed file is removed"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scratch_that_didnt_change_sends_nothing() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(3);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "a.md", "a");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    let before = sequence(&laptop).await;

    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();

    let after = sequence(&laptop).await;
    assert_eq!(before, after);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_changed_here_is_recorded_before_another_machines_version_comes_down_and_wins() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(4);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "plan.md", "v1");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    studio.take_from(&laptop).await;
    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();
    assert_eq!(studio.read(task.id(), "plan.md").as_deref(), Some("v1"));

    // The Studio's user edits the file between turns; the Laptop's turn
    // changes it too and ends first.
    studio.write(task.id(), "plan.md", "studio edit");
    laptop.write(task.id(), "plan.md", "laptop turn");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    studio.take_from(&laptop).await;
    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();

    assert_eq!(
        studio.read(task.id(), "plan.md").as_deref(),
        Some("studio edit"),
        "the file changed here wasn't overwritten silently"
    );
    let held = manifest(&studio, task.id()).await;
    let FileContent::Stored(blob) = held[0].1 else {
        panic!("{held:?}");
    };
    assert_eq!(blob.hash, concierge_event::BlobHash::of(b"studio edit"));
    // The Laptop takes the later version in the log.
    laptop.take_from(&studio).await;
    scratch::sync(&laptop.shared, &laptop.server, task.id(), true)
        .await
        .unwrap();
    assert_eq!(
        laptop.read(task.id(), "plan.md").as_deref(),
        Some("studio edit")
    );
}

/// Says nothing for a user that nothing is closed to, as the file can still be
/// read.
#[tokio::test(flavor = "multi_thread")]
async fn a_changed_file_that_cant_be_read_isnt_overwritten_by_the_logs_version() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(14);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "plan.md", "v1");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    studio.take_from(&laptop).await;
    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();
    let edited = studio.write(task.id(), "plan.md", "studio edit");
    laptop.write(task.id(), "plan.md", "the laptop's next turn");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    studio.take_from(&laptop).await;
    fs::set_permissions(&edited, fs::Permissions::from_mode(0o000)).unwrap();
    let can_read = fs::read(&edited).is_ok();

    let left = scratch::sync_counting(
        &studio.shared,
        &studio.server,
        task.id(),
        true,
        &HashSet::new(),
    )
    .await;

    fs::set_permissions(&edited, fs::Permissions::from_mode(0o644)).unwrap();
    if can_read {
        return;
    }
    assert_eq!(
        studio.read(task.id(), "plan.md").as_deref(),
        Some("studio edit")
    );
    assert_eq!(left.unwrap(), 1, "the log's version is still to come");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removal_is_recorded_though_another_files_upload_fails() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(15);
    laptop.make(&task, None).await;
    let gone = laptop.write(task.id(), "gone.md", "bye");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    fs::remove_file(&gone).unwrap();
    laptop.write(task.id(), "new.md", "new");
    let failing = server
        .through_fault(&laptop.server, |line| line.starts_with("PUT "))
        .await;

    scratch::sync(&laptop.shared, &failing, task.id(), true)
        .await
        .unwrap();

    assert!(!gone.exists(), "the deleted file wasn't fetched back");
    let held = manifest(&laptop, task.id()).await;
    assert!(
        matches!(held.as_slice(), [(path, FileContent::Removed)] if path.ends_with("gone.md")),
        "{held:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removal_the_store_didnt_take_stops_the_pass_and_the_file_stays_gone() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(17);
    laptop.make(&task, None).await;
    let gone = laptop.write(task.id(), "gone.md", "bye");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    fs::remove_file(&gone).unwrap();
    rusqlite::Connection::open(laptop.shared.layout.data().join("concierge.db"))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER no_events BEFORE INSERT ON events BEGIN SELECT RAISE(ABORT, 'no'); END",
        )
        .unwrap();

    let synced = scratch::sync(&laptop.shared, &laptop.server, task.id(), true).await;

    assert!(synced.is_err(), "{synced:?}");
    assert!(!gone.exists(), "the deleted file wasn't fetched back");
}

/// The scan leaves `.claude` out, so both files are here without being listed.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_scan_didnt_list_is_never_overwritten_by_the_logs_version() {
    let server = Server::start().await;
    let studio = Machine::start(&server, "Studio").await;
    let task = chat(18);
    studio.make(&task, None).await;
    studio.write(task.id(), ".claude/edited.md", "edited here");
    studio.write(task.id(), ".claude/same.md", "same");
    let (logged, same) = (studio.blob("logged").await, studio.blob("same").await);
    studio
        .append(vec![stored(
            task.id(),
            vec![
                (".claude/edited.md", FileContent::Stored(logged)),
                (".claude/same.md", FileContent::Stored(same)),
            ],
        )])
        .await;

    let left = scratch::sync_counting(
        &studio.shared,
        &studio.server,
        task.id(),
        true,
        &HashSet::new(),
    )
    .await
    .unwrap();

    assert_eq!(
        studio.read(task.id(), ".claude/edited.md").as_deref(),
        Some("edited here")
    );
    assert_eq!(left, 1, "only the version that isn't here is still to come");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_another_machine_deleted_loses_its_picture_cache_here() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(16);
    laptop.make(&task, None).await;
    studio.take_from(&laptop).await;
    let cache = studio.shared.layout.media_cache(task.id());
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("cat.png"), "png").unwrap();
    laptop
        .append(vec![Event::Task(TaskEvent::Deleted { task: task.id() })])
        .await;
    let recorded = studio.take_from(&laptop).await;

    studio
        .registry
        .remote_events(task.id(), recorded, false)
        .await;

    assert!(!cache.exists());
}

/// The server keeps 16 bytes of a file in a blob and the 16 encryption adds. A
/// file over that isn't asked for again.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_over_the_servers_limit_stays_where_it_is_and_the_log_says_so() {
    let server = Server::start_limited(Some(32)).await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(5);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "small.md", "small");
    laptop.write(task.id(), "big.bin", &"x".repeat(64));

    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();

    let held = manifest(&laptop, task.id()).await;
    assert!(
        matches!(held[0].1, FileContent::TooLarge { size: 64 }),
        "{held:?}"
    );
    assert!(matches!(held[1].1, FileContent::Stored(_)), "{held:?}");
    studio.take_from(&laptop).await;
    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();
    assert_eq!(studio.read(task.id(), "small.md").as_deref(), Some("small"));
    assert_eq!(
        studio.read(task.id(), "big.bin"),
        None,
        "a file too large isn't fetched"
    );
    let held = sequence(&laptop).await;
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    assert_eq!(sequence(&laptop).await, held);
}

/// An event of `machine` that says `files` of `task`'s Scratch.
fn stored(task: concierge_core::TaskId, files: Vec<(&str, FileContent)>) -> Event {
    Event::Files(FilesEvent::ScratchStored {
        task,
        files: files
            .into_iter()
            .map(|(path, content)| ScratchFile {
                path: PathBuf::from(path),
                content,
            })
            .collect(),
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_that_climbs_out_of_the_scratch_is_never_written() {
    let server = Server::start().await;
    let studio = Machine::start(&server, "Studio").await;
    let task = chat(6);
    let blob = studio.blob("hostile").await;
    let escape = studio
        .shared
        .layout
        .data()
        .join("scratch")
        .join("escaped.md");

    // The codec refuses such a path when an event is read, so none reaches
    // the store from another Machine; the file layer refuses it as well.
    for path in ["../escaped.md", "/etc/escaped.md", "a/../../escaped.md"] {
        let refused = scratch::fetch_file(
            &studio.server,
            studio.shared.layout.data(),
            task.id(),
            &studio.scratch(task.id()),
            &PathBuf::from(path),
            &blob,
        )
        .await;

        let error = refused.unwrap_err();
        assert!(
            matches!(error, crate::sync::files::error::FilesError::Unsafe(_)),
            "{path}: {error:?}"
        );
        assert!(error.is_about_one_file(), "a pass goes on to the next file");
    }
    assert!(!escape.exists());
    assert!(!PathBuf::from("/etc/escaped.md").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_server_doesnt_hold_is_left_out_and_the_others_come_down() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(12);
    laptop.make(&task, None).await;
    let (fine, deep) = (laptop.blob("fine").await, laptop.blob("deep").await);
    let never_sent = concierge_event::BlobRef {
        hash: concierge_event::BlobHash::of(b"never sent"),
        size: 10,
        seal: Some(concierge_event::BlobSeal {
            name: concierge_event::BlobHash::of(b"never sent, sealed"),
            key: [1; 32],
        }),
    };
    laptop
        .append(vec![stored(
            task.id(),
            vec![
                ("a-missing.md", FileContent::Stored(never_sent)),
                ("deep/er/ok.md", FileContent::Stored(deep)),
                ("fine.md", FileContent::Stored(fine)),
            ],
        )])
        .await;
    studio.take_from(&laptop).await;

    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();

    assert_eq!(studio.read(task.id(), "a-missing.md"), None);
    assert_eq!(studio.read(task.id(), "fine.md").as_deref(), Some("fine"));
    assert_eq!(
        studio.read(task.id(), "deep/er/ok.md").as_deref(),
        Some("deep")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_in_the_scratch_is_never_sent_and_a_file_is_never_written_through_one() {
    let server = Server::start().await;
    let studio = Machine::start(&server, "Studio").await;
    let task = chat(7);
    studio.make(&task, None).await;
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), "secret").unwrap();
    let scratch_directory = studio.scratch(task.id());
    studio.write(task.id(), "real.md", "real");
    symlink(
        outside.path().join("secret.txt"),
        scratch_directory.join("link.md"),
    )
    .unwrap();
    symlink(outside.path(), scratch_directory.join("folder")).unwrap();

    scratch::sync(&studio.shared, &studio.server, task.id(), false)
        .await
        .unwrap();

    assert_eq!(paths(&manifest(&studio, task.id()).await), ["real.md"]);
    let (replacement, under) = (studio.blob("replacement").await, studio.blob("under").await);
    studio
        .append(vec![stored(
            task.id(),
            vec![
                ("link.md", FileContent::Stored(replacement)),
                ("folder/new.md", FileContent::Stored(under)),
                ("folder/secret.txt", FileContent::Stored(under)),
            ],
        )])
        .await;
    let left = scratch::sync_counting(
        &studio.shared,
        &studio.server,
        task.id(),
        true,
        &HashSet::new(),
    )
    .await
    .unwrap();
    assert_eq!(left, 0, "a path through a link holds no move up");
    assert_eq!(
        fs::read_to_string(outside.path().join("secret.txt")).unwrap(),
        "secret"
    );
    assert!(!outside.path().join("new.md").exists());
}

/// The directory is opened again before the temporary directory is removed.
/// Says nothing for a user that nothing is closed to.
#[tokio::test(flavor = "multi_thread")]
async fn files_under_a_directory_that_cant_be_listed_are_not_sent_as_removed() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(8);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "closed/a.md", "a");
    laptop.write(task.id(), "open.md", "o");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    let closed = laptop.scratch(task.id()).join("closed");
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    let can_list = fs::read_dir(&closed).is_ok();
    let before = sequence(&laptop).await;

    let sent = scratch::sync(&laptop.shared, &laptop.server, task.id(), false).await;

    fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    sent.unwrap();
    if can_list {
        return;
    }
    let after = sequence(&laptop).await;
    assert_eq!(before, after, "nothing was sent: not a removal");
    let held = manifest(&laptop, task.id()).await;
    assert!(
        held.iter()
            .any(|(path, content)| path.ends_with("closed/a.md")
                && matches!(content, FileContent::Stored(_))),
        "{held:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_temporary_files_a_pass_leaves_behind_are_never_sent() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(9);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "a.md", "a");
    laptop.write(task.id(), ".concierge-sync.0123456789abcdef.part", "half");
    laptop.write(task.id(), &format!(".{}.0123.part", "d".repeat(64)), "half");

    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();

    assert_eq!(paths(&manifest(&laptop, task.id()).await), ["a.md"]);
}

/// Neither is taken for removed by the next pass.
#[tokio::test(flavor = "multi_thread")]
async fn of_two_names_that_differ_only_by_case_the_first_in_the_log_lands_where_case_doesnt_matter()
{
    let server = Server::start().await;
    let studio = Machine::start(&server, "Studio").await;
    let task = chat(10);
    studio.make(&task, None).await;
    let (one, two) = (studio.blob("one").await, studio.blob("two").await);
    studio
        .append(vec![stored(
            task.id(),
            vec![("report.md", FileContent::Stored(one))],
        )])
        .await;
    studio
        .append(vec![stored(
            task.id(),
            vec![("Report.md", FileContent::Stored(two))],
        )])
        .await;

    scratch::sync(&studio.shared, &studio.server, task.id(), true)
        .await
        .unwrap();

    assert_eq!(studio.read(task.id(), "report.md").as_deref(), Some("one"));
    let ignores_case = studio.scratch(task.id()).join("REPORT.MD").exists();
    let other = studio.read(task.id(), "Report.md");
    if ignores_case {
        assert_eq!(other.as_deref(), Some("one"), "the second wasn't written");
    } else {
        assert_eq!(other.as_deref(), Some("two"));
    }
    let before = sequence(&studio).await;
    scratch::sync(&studio.shared, &studio.server, task.id(), false)
        .await
        .unwrap();
    let after = sequence(&studio).await;
    assert_eq!(before, after);
}

/// Task `n` as both a Laptop and a Studio have it, where the Studio works on
/// it when the Laptop's `late.md` arrives, so the file waits. Returns the
/// server, the two Machines, the Task and its summary on the Studio.
async fn a_file_waiting_for_the_turn(n: u128) -> (Server, Machine, Machine, Task, TaskSummary) {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(n);
    laptop.make(&task, None).await;
    studio.take_from(&laptop).await;
    laptop.write(task.id(), "late.md", "from the laptop");
    scratch::sync(&laptop.shared, &laptop.server, task.id(), false)
        .await
        .unwrap();
    studio.take_from(&laptop).await;
    let id = task.id();
    let summary = studio
        .shared
        .store
        .read(move |reader| reader.task(id))
        .await
        .unwrap()
        .unwrap();
    let guarded = studio.shared.files.task(id);
    studio.shared.publish(&task_info(
        &summary,
        TaskStatus::Working,
        false,
        concierge_core::AccountChoice::ThisMachineOnly,
    ));
    {
        let _held = guarded.lock.lock().await;
        catch_up_scratch(&studio.shared, &studio.server, &guarded, id).await;
    }
    (server, laptop, studio, task, summary)
}

/// The turn that ended is followed by one that runs: what the Studio made goes
/// up and what the Laptop sent stays where it is. The next turn ends with the
/// Task idle, and the others come down then.
#[tokio::test(flavor = "multi_thread")]
async fn a_turn_end_that_finds_the_next_turn_running_sends_files_up_and_keeps_the_others_waiting() {
    let (_server, laptop, studio, task, summary) = a_file_waiting_for_the_turn(12).await;
    let id = task.id();

    studio.write(id, "made.md", "from the studio");
    ended(&studio.shared, &studio.server, &task).await;
    assert_eq!(studio.read(id, "late.md"), None);
    laptop.take_from(&studio).await;
    scratch::sync(&laptop.shared, &laptop.server, id, true)
        .await
        .unwrap();
    assert_eq!(
        laptop.read(id, "made.md").as_deref(),
        Some("from the studio")
    );

    studio.shared.publish(&task_info(
        &summary,
        TaskStatus::Idle,
        false,
        concierge_core::AccountChoice::ThisMachineOnly,
    ));
    ended(&studio.shared, &studio.server, &task).await;
    assert_eq!(
        studio.read(id, "late.md").as_deref(),
        Some("from the laptop")
    );
}

/// When the turn ends, the Studio's files go up and the others come down.
#[tokio::test(flavor = "multi_thread")]
async fn while_a_turn_runs_here_the_others_files_wait_and_come_down_when_it_ends() {
    let (_server, _laptop, studio, task, summary) = a_file_waiting_for_the_turn(11).await;
    let id = task.id();
    assert_eq!(studio.read(id, "late.md"), None);

    studio.shared.publish(&task_info(
        &summary,
        TaskStatus::Idle,
        false,
        concierge_core::AccountChoice::ThisMachineOnly,
    ));
    ended(&studio.shared, &studio.server, &task).await;
    assert_eq!(
        studio.read(id, "late.md").as_deref(),
        Some("from the laptop")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn files_the_server_didnt_take_are_counted_so_a_move_waits_for_them() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(13);
    laptop.make(&task, None).await;
    laptop.write(task.id(), "report.md", "# Report\n");
    // Locked here, so the file can't go up, as when the Account is full.
    let shut = crate::sync::ServerSession {
        keys: None,
        ..laptop.server.clone()
    };

    let left = scratch::sync_counting(&laptop.shared, &shut, task.id(), false, &HashSet::new())
        .await
        .unwrap();
    assert_eq!(left, 1);
    assert_eq!(
        paths(&manifest(&laptop, task.id()).await),
        Vec::<String>::new()
    );
    let left = scratch::sync_counting(
        &laptop.shared,
        &laptop.server,
        task.id(),
        false,
        &HashSet::new(),
    )
    .await
    .unwrap();
    assert_eq!(left, 0, "unlocked, it goes up");
}
