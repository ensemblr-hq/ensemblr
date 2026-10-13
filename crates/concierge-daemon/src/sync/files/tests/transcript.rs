//! A Task's Claude Code transcript going up as parts and coming down into
//! the entry this Machine's `claude` looks in (ADR 0074).

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use concierge_core::Task;
use concierge_event::BlobHash;
use concierge_store::{Reader, SessionParts};

use super::support::{Machine, Server, chat, write};
use crate::sync::files::transcript::{prepare, transcript_path, upload};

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
    let before = laptop
        .shared
        .store
        .read(Reader::last_own_sequence)
        .await
        .unwrap();

    upload(&laptop.shared, &laptop.server, &task).await.unwrap();

    let after = laptop
        .shared
        .store
        .read(Reader::last_own_sequence)
        .await
        .unwrap();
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
    let server = Server::start_limited(Some(16)).await;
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
