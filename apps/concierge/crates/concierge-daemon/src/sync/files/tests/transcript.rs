//! A Task's Claude Code transcript going up as parts and coming down into
//! the entry this Machine's `claude` looks in (ADR 0074).

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use concierge_core::{Harness, SessionId, Task};
use concierge_event::BlobHash;
use concierge_store::SessionParts;

use uuid::{NoContext, Timestamp, Uuid};

use super::support::{Machine, Server, chat, sequence, write};
use crate::sync::files::transcript::{prepare, transcript_path, upload, upload_resending};

fn path(machine: &Machine, task: &Task) -> PathBuf {
    transcript_path(&machine.shared, task)
}

fn append(path: &PathBuf, text: &str) {
    let mut file = OpenOptions::new().append(true).open(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

async fn parts(machine: &Machine, task: &Task) -> Option<SessionParts> {
    let id = task.id();
    machine
        .shared
        .store
        .read(move |reader| reader.session_parts(id))
        .await
        .unwrap()
}

fn sizes(held: &SessionParts) -> Vec<u64> {
    held.parts.iter().map(|part| part.size).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_appended_goes_up_as_the_next_part_and_the_first_upload_is_part_0() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(1);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "{\"a\":1}\n{\"b\":2}\n");

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&path(&laptop, &task), "{\"c\":3}\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();

    let held = parts(&laptop, &task).await.unwrap();
    assert_eq!(sizes(&held), [16, 8]);
    assert_eq!(held.parts[0].hash, BlobHash::of(b"{\"a\":1}\n{\"b\":2}\n"));
    assert_eq!(held.parts[1].hash, BlobHash::of(b"{\"c\":3}\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_still_being_written_waits_for_the_next_turn() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(2);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "one\ntwo\npart");

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();

    assert_eq!(sizes(&parts(&laptop, &task).await.unwrap()), [8]);
    append(&path(&laptop, &task), "ial\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    assert_eq!(sizes(&parts(&laptop, &task).await.unwrap()), [8, 8]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transcript_that_didnt_grow_sends_nothing() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(3);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "one\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    let before = sequence(&laptop).await;

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();

    let after = sequence(&laptop).await;
    assert_eq!(before, after);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transcript_that_no_longer_starts_with_what_was_sent_goes_up_whole_as_part_0() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(4);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "one\ntwo\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&path(&laptop, &task), "three\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();

    // Claude Code compacted the session and rewrote the file.
    write(&path(&laptop, &task), "summary\nthree\nfour\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();

    let held = parts(&laptop, &task).await.unwrap();
    assert_eq!(sizes(&held), [19], "part 0 starts the transcript over");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_parts_come_down_into_this_machines_own_entry_and_later_parts_are_appended_in_place() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(5);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "one\ntwo\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&path(&laptop, &task), "three\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;
    assert!(!path(&studio, &task).exists());

    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();

    assert_ne!(
        path(&laptop, &task),
        path(&studio, &task),
        "each Machine's entry is named for its own directory"
    );
    assert_eq!(
        fs::read_to_string(path(&studio, &task)).unwrap(),
        "one\ntwo\nthree\n"
    );
    let inode = fs::metadata(path(&studio, &task)).unwrap().ino();

    // The Studio runs a turn and sends it; the Laptop catches up by
    // appending, not by writing the file again.
    append(&path(&studio, &task), "four\n");
    upload(&studio.shared, &studio.server, &task).await.unwrap();
    laptop.take_from(&studio).await;
    let laptop_inode = fs::metadata(path(&laptop, &task)).unwrap().ino();
    prepare(&laptop.shared, &laptop.server, &task)
        .await
        .unwrap();

    assert_eq!(
        fs::read_to_string(path(&laptop, &task)).unwrap(),
        "one\ntwo\nthree\nfour\n"
    );
    assert_eq!(
        fs::metadata(path(&laptop, &task)).unwrap().ino(),
        laptop_inode
    );
    // Nothing new: the Studio's file is left alone.
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();
    assert_eq!(fs::metadata(path(&studio, &task)).unwrap().ino(), inode);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_never_had_a_part_gets_no_file() {
    let server = Server::start().await;
    let studio = Machine::start(&server, "Studio").await;
    let task = chat(6);

    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();

    assert!(!path(&studio, &task).exists());
    assert!(!path(&studio, &task).parent().unwrap().exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_part_a_machine_appended_while_another_did_the_same_is_dropped_and_the_logs_is_written_back()
 {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(7);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "one\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();

    // Both run a turn while the other is offline.
    append(&path(&laptop, &task), "from the laptop\n");
    append(&path(&studio, &task), "from the studio\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    upload(&studio.shared, &studio.server, &task).await.unwrap();
    laptop.exchange(&studio).await;

    let kept = parts(&laptop, &task).await.unwrap();
    assert_eq!(
        kept,
        parts(&studio, &task).await.unwrap(),
        "both hold one log"
    );
    assert_eq!(
        kept.parts.len(),
        2,
        "a part counts only when it is the next one missing"
    );
    let winner = if kept.parts[1].hash == BlobHash::of(b"from the laptop\n") {
        "from the laptop\n"
    } else {
        "from the studio\n"
    };
    for machine in [&laptop, &studio] {
        prepare(&machine.shared, &machine.server, &task)
            .await
            .unwrap();
        assert_eq!(
            fs::read_to_string(path(machine, &task)).unwrap(),
            format!("one\n{winner}"),
            "what `claude` remembers holds only the turn that was kept"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transcript_larger_than_the_servers_limit_goes_up_in_parts_cut_at_line_breaks() {
    // The server keeps no file larger than 16 bytes: two lines of eight.
    // 16 bytes of transcript in a blob, and the 16 encryption adds.
    let server = Server::start_limited(Some(32)).await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(8);
    laptop.make(&task, None).await;
    let first = "{\"a\":1}\n".repeat(5);
    write(&path(&laptop, &task), &first);

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();

    assert_eq!(sizes(&parts(&laptop, &task).await.unwrap()), [16, 16, 8]);
    // What is appended next is the next part, and the Studio puts them all
    // together.
    append(&path(&laptop, &task), "{\"b\":2}\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    assert_eq!(sizes(&parts(&laptop, &task).await.unwrap()), [16, 16, 8, 8]);
    studio.take_from(&laptop).await;
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(path(&studio, &task)).unwrap(),
        format!("{first}{{\"b\":2}}\n")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_longer_than_the_servers_limit_stays_here() {
    let server = Server::start_limited(Some(16)).await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(9);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), &format!("{}\n", "x".repeat(40)));

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();

    assert!(parts(&laptop, &task).await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn bytes_appended_while_the_log_gained_a_part_dont_start_the_transcript_over() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(10);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "one\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();
    // The Laptop's turn ends, and its part reaches the Studio while the
    // Studio's own turn, which started before, has appended to its file.
    append(&path(&laptop, &task), "from the laptop\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;
    append(&path(&studio, &task), "from the studio\n");

    upload(&studio.shared, &studio.server, &task).await.unwrap();

    let kept = parts(&studio, &task).await.unwrap();
    assert_eq!(kept.parts.len(), 2, "not a part 0 that starts it over");
    assert_eq!(kept.parts[0].hash, BlobHash::of(b"one\n"));
    assert_eq!(kept.parts[1].hash, BlobHash::of(b"from the laptop\n"));
    // The next turn here writes the log's transcript back.
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(path(&studio, &task)).unwrap(),
        "one\nfrom the laptop\n"
    );
}

/// 2023-11-14T22:13:20Z, when the thread below was made.
const THREAD_MADE: u64 = 1_700_000_000;

/// A Codex Task whose thread id is a new `UUIDv7` made at [`THREAD_MADE`].
fn codex(n: u128) -> Task {
    let thread = Uuid::new_v7(Timestamp::from_unix(NoContext, THREAD_MADE, 0));
    chat(n)
        .with_harness(Harness::Codex)
        .with_session(SessionId::from_uuid(thread))
}

fn sessions(machine: &Machine) -> PathBuf {
    machine.shared.layout.home().join(".codex").join("sessions")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_rollout_goes_up_where_codex_put_it_and_comes_down_into_a_fresh_codex_home() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = codex(20);
    let thread = task.session().to_string();
    laptop.make(&task, None).await;
    // Codex files it by the local date it was made on, which isn't the UTC
    // date the thread's id gives.
    let made = sessions(&laptop)
        .join("2023/11/15")
        .join(format!("rollout-2023-11-15T00-13-20-{thread}.jsonl"));
    write(&made, "{\"a\":1}\n{\"b\":2}\n");
    assert_eq!(path(&laptop, &task), made);

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&made, "{\"c\":3}\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;
    assert!(!sessions(&studio).exists());
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();

    let held = parts(&studio, &task).await.unwrap();
    assert_eq!(sizes(&held), [16, 8]);
    let restored = path(&studio, &task);
    assert_eq!(
        restored,
        sessions(&studio)
            .join("2023/11/14")
            .join(format!("rollout-2023-11-14T22-13-20-{thread}.jsonl"))
    );
    assert_eq!(
        fs::read_to_string(&restored).unwrap(),
        "{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n"
    );
    // Once it is there, that is the rollout: the Studio's turn appends to it.
    append(&restored, "{\"d\":4}\n");
    upload(&studio.shared, &studio.server, &task).await.unwrap();
    assert_eq!(sizes(&parts(&studio, &task).await.unwrap()), [16, 8, 8]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_thread_without_a_time_in_its_id_is_restored_under_a_fixed_date() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(21).with_harness(Harness::Codex);
    let thread = task.session().to_string();
    laptop.make(&task, None).await;
    write(
        &sessions(&laptop).join(format!(
            "2026/01/02/rollout-2026-01-02T03-04-05-{thread}.jsonl"
        )),
        "one\n",
    );
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;

    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();

    assert_eq!(
        path(&studio, &task),
        sessions(&studio)
            .join("1970/01/01")
            .join(format!("rollout-1970-01-01T00-00-00-{thread}.jsonl"))
    );
    assert_eq!(fs::read_to_string(path(&studio, &task)).unwrap(), "one\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_with_no_rollout_yet_sends_nothing_and_writes_nothing() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    // Before `session_started`, the Task's session is an id the daemon made.
    let task = chat(22).with_harness(Harness::Codex);
    laptop.make(&task, None).await;
    // Another thread's rollout is not this Task's.
    write(
        &sessions(&laptop).join(format!(
            "2026/01/02/rollout-2026-01-02T03-04-05-{}.jsonl",
            Uuid::from_u128(99)
        )),
        "someone else's\n",
    );

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    prepare(&laptop.shared, &laptop.server, &task)
        .await
        .unwrap();

    assert!(parts(&laptop, &task).await.is_none());
    assert!(!path(&laptop, &task).exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_code_tasks_transcript_is_still_in_its_entry_whatever_codex_has() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(23);
    let entry = laptop
        .shared
        .layout
        .claude_entry(&laptop.shared.layout.working_directory(&task));

    assert_eq!(
        path(&laptop, &task),
        entry.join(format!("{}.jsonl", task.session()))
    );
    write(
        &sessions(&laptop).join(format!("2026/01/02/rollout-x-{}.jsonl", task.session())),
        "not a transcript\n",
    );
    assert_eq!(
        path(&laptop, &task),
        entry.join(format!("{}.jsonl", task.session()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_in_the_way_to_a_codex_rollout_is_refused() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = codex(24);
    let thread = task.session().to_string();
    laptop.make(&task, None).await;
    write(
        &sessions(&laptop).join(format!(
            "2023/11/14/rollout-2023-11-14T22-13-20-{thread}.jsonl"
        )),
        "one\n",
    );
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;

    // The Studio's `sessions/2023` points out of Codex's home.
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(sessions(&studio)).unwrap();
    std::os::unix::fs::symlink(outside.path(), sessions(&studio).join("2023")).unwrap();
    assert!(
        prepare(&studio.shared, &studio.server, &task)
            .await
            .is_err()
    );
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);

    // A rollout that is itself a link isn't read, so nothing goes up.
    let target = outside.path().join("target");
    fs::write(&target, "precious\n").unwrap();
    let other = codex(25);
    let link = sessions(&laptop).join(format!(
        "2023/11/14/rollout-2023-11-14T22-13-20-{}.jsonl",
        other.session()
    ));
    std::os::unix::fs::symlink(&target, &link).unwrap();
    laptop.make(&other, None).await;
    assert!(
        upload(&laptop.shared, &laptop.server, &other)
            .await
            .is_err()
    );
    assert!(parts(&laptop, &other).await.is_none());
    assert_eq!(fs::read_to_string(&target).unwrap(), "precious\n");
}

/// The directory Pi keeps `task`'s session in on `machine` (ADR 0089).
fn pi_directory(machine: &Machine, task: &Task) -> PathBuf {
    ensemblr_pi::session_directory(
        &machine.shared.layout.home().join(".pi/agent"),
        task.session(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_session_goes_up_and_comes_down_into_its_own_directory_under_the_name_it_was_made_with()
 {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(26).with_harness(Harness::Pi);
    let session = task.session();
    laptop.make(&task, None).await;
    let header = format!(
        "{{\"type\":\"session\",\"version\":3,\"id\":\"{session}\",\"timestamp\":\"2026-08-04T07:53:33.205Z\"}}\n"
    );
    let made =
        pi_directory(&laptop, &task).join(format!("2026-08-04T07-53-33-205Z_{session}.jsonl"));
    write(&made, &header);
    assert_eq!(path(&laptop, &task), made);

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&made, "{\"b\":2}\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();

    let restored =
        pi_directory(&studio, &task).join(format!("2026-08-04T07-53-33-205Z_{session}.jsonl"));
    assert_eq!(path(&studio, &task), restored);
    assert_eq!(
        fs::read_to_string(&restored).unwrap(),
        format!("{header}{{\"b\":2}}\n")
    );
    // Once it is there, that is the file: the Studio's turn appends to it.
    append(&restored, "{\"c\":3}\n");
    upload(&studio.shared, &studio.server, &task).await.unwrap();
    assert_eq!(parts(&studio, &task).await.unwrap().parts.len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_session_whose_header_has_no_usable_time_comes_down_under_the_epoch() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(27).with_harness(Harness::Pi);
    let session = task.session();
    laptop.make(&task, None).await;
    write(
        &pi_directory(&laptop, &task).join(format!("2026-01-02T03-04-05-000Z_{session}.jsonl")),
        "{\"type\":\"session\",\"timestamp\":\"../../escape\"}\n",
    );
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;

    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();

    assert_eq!(
        path(&studio, &task),
        pi_directory(&studio, &task).join(format!("1970-01-01T00-00-00-000Z_{session}.jsonl"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_session_and_its_subagents_go_to_the_other_machine_and_back() {
    let server = Server::start_limited(Some(1600)).await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let task = chat(40).with_harness(Harness::Muse);
    laptop.make(&task, None).await;
    let child = "0197b6a0-0000-7000-8000-000000000001";
    let logs = |machine: &Machine| {
        let folder = machine
            .shared
            .layout
            .muse_state(task.id())
            .join("muse/sessions/2026/12/31")
            .join(task.session().to_string());
        (
            folder.join("session.jsonl"),
            folder.join("subagent").join(child).join("session.jsonl"),
        )
    };
    let (session, subagent) = logs(&laptop);
    let main = "{\"a\":1}\n".repeat(400);
    let child_log = "{\"child\":1}\n".repeat(400);
    write(&session, &main);
    write(&subagent, &child_log);

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&session, "{\"a\":2}\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&subagent, "{\"child\":2}\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();

    let (restored, restored_child) = logs(&studio);
    assert_eq!(
        fs::read_to_string(&restored).unwrap(),
        format!("{main}{{\"a\":2}}\n")
    );
    assert_eq!(
        fs::read_to_string(&restored_child).unwrap(),
        format!("{child_log}{{\"child\":2}}\n")
    );
    append(&restored_child, "{\"child\":3}\n");
    upload(&studio.shared, &studio.server, &task).await.unwrap();
    laptop.take_from(&studio).await;
    prepare(&laptop.shared, &laptop.server, &task)
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(&subagent).unwrap(),
        format!("{child_log}{{\"child\":2}}\n{{\"child\":3}}\n")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn muse_resets_empty_files_and_later_appends_without_duplicate_parts() {
    let server = Server::start_limited(Some(1600)).await;
    let laptop = Machine::start(&server, "Laptop").await;
    let studio = Machine::start(&server, "Studio").await;
    let task = chat(41).with_harness(Harness::Muse);
    laptop.make(&task, None).await;
    let folder = |machine: &Machine| {
        machine
            .shared
            .layout
            .muse_state(task.id())
            .join("muse/sessions/2026/12/31")
            .join(task.session().to_string())
    };
    let child = "subagent/0197b6a0-0000-7000-8000-000000000001/session.jsonl";
    let source = folder(&laptop).join("session.jsonl");
    write(&source, "");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    assert!(parts(&laptop, &task).await.is_none());
    write(&source, "partial");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    assert!(parts(&laptop, &task).await.is_none());
    let long = "{\"a\":1}\n".repeat(400);
    write(&source, &long);
    write(&folder(&laptop).join(child), &long);
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&source, "main\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&folder(&laptop).join(child), "child\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    studio.take_from(&laptop).await;
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(folder(&studio).join("session.jsonl")).unwrap(),
        format!("{long}main\n")
    );
    assert_eq!(
        fs::read_to_string(folder(&studio).join(child)).unwrap(),
        format!("{long}child\n")
    );
    for (writer, reader, content) in [
        (&studio, &laptop, "short\n"),
        (&laptop, &studio, ""),
        (&studio, &laptop, "later\n"),
    ] {
        for name in ["session.jsonl", child] {
            write(&folder(writer).join(name), content);
        }
        upload(&writer.shared, &writer.server, &task).await.unwrap();
        reader.take_from(writer).await;
        prepare(&reader.shared, &reader.server, &task)
            .await
            .unwrap();
        let inodes = ["session.jsonl", child]
            .map(|name| fs::metadata(folder(reader).join(name)).unwrap().ino());
        let before = sequence(reader).await;
        prepare(&reader.shared, &reader.server, &task)
            .await
            .unwrap();
        upload(&reader.shared, &reader.server, &task).await.unwrap();
        assert_eq!(sequence(reader).await, before);
        assert_eq!(
            inodes,
            ["session.jsonl", child]
                .map(|name| fs::metadata(folder(reader).join(name)).unwrap().ino())
        );
        prepare(&writer.shared, &writer.server, &task)
            .await
            .unwrap();
        for machine in [writer, reader] {
            for name in ["session.jsonl", child] {
                assert_eq!(
                    fs::read_to_string(folder(machine).join(name)).unwrap(),
                    content
                );
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn muse_oversized_child_does_not_discard_main_or_valid_siblings() {
    let server = Server::start_limited(Some(1600)).await;
    let laptop = Machine::start(&server, "Laptop").await;
    let studio = Machine::start(&server, "Studio").await;
    let task = chat(42).with_harness(Harness::Muse);
    laptop.make(&task, None).await;
    let folder = |machine: &Machine| {
        machine
            .shared
            .layout
            .muse_state(task.id())
            .join("muse/sessions/2026/12/31")
            .join(task.session().to_string())
    };
    let bad = "subagent/0197b6a0-0000-7000-8000-000000000001/session.jsonl";
    let good = "subagent/0197b6a0-0000-7000-8000-000000000002/session.jsonl";
    write(&folder(&laptop).join("session.jsonl"), "main\n");
    write(
        &folder(&laptop).join(bad),
        &format!("{}\n", "x".repeat(4000)),
    );
    write(&folder(&laptop).join(good), "child\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    assert_eq!(parts(&laptop, &task).await.unwrap().parts.len(), 2);
    let before = sequence(&laptop).await;
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    assert_eq!(sequence(&laptop).await, before);
    studio.take_from(&laptop).await;
    prepare(&studio.shared, &studio.server, &task)
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(folder(&studio).join("session.jsonl")).unwrap(),
        "main\n"
    );
    assert_eq!(
        fs::read_to_string(folder(&studio).join(good)).unwrap(),
        "child\n"
    );
    assert!(!folder(&studio).join(bad).exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_the_server_didnt_take_is_reported_so_a_move_waits_for_it() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(30);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "{\"a\":1}\n");
    // Locked here, so the part can't go up, as when the Account is full.
    let shut = crate::sync::ServerSession {
        keys: None,
        ..laptop.server.clone()
    };

    assert!(!upload(&laptop.shared, &shut, &task).await.unwrap());
    assert!(parts(&laptop, &task).await.is_none());
    assert!(upload(&laptop.shared, &laptop.server, &task).await.unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transcript_whose_part_the_server_lacks_goes_up_whole_again() {
    let server = Server::start().await;
    let laptop = Machine::start(&server, "Laptop").await;
    let task = chat(31);
    laptop.make(&task, None).await;
    write(&path(&laptop, &task), "one\ntwo\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    append(&path(&laptop, &task), "three\n");
    upload(&laptop.shared, &laptop.server, &task).await.unwrap();
    let first = parts(&laptop, &task).await.unwrap().parts[0]
        .seal
        .unwrap()
        .name;

    let unchanged = HashSet::from([BlobHash::of(b"another blob")]);
    assert!(
        upload_resending(&laptop.shared, &laptop.server, &task, &unchanged)
            .await
            .unwrap()
    );
    assert_eq!(sizes(&parts(&laptop, &task).await.unwrap()), [8, 6]);

    let stale = HashSet::from([first]);
    assert!(
        upload_resending(&laptop.shared, &laptop.server, &task, &stale)
            .await
            .unwrap()
    );
    assert_eq!(
        sizes(&parts(&laptop, &task).await.unwrap()),
        [14],
        "part 0 holds the whole transcript"
    );
}
