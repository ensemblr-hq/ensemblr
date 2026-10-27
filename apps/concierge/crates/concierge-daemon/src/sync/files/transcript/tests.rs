use std::fs;

use concierge_event::BlobHash;

use super::{
    Held, Inspected, ToFill, ToSend, inspect, pieces, what_to_fill, what_to_send, write_transcript,
};

fn hash(text: &str) -> String {
    BlobHash::of(text.as_bytes()).to_string()
}

fn held(parts: &[&str], text: &str) -> Held {
    Held {
        session: "s".to_owned(),
        bytes: text.len() as u64,
        hash: hash(text),
        parts: parts.iter().map(|part| hash(part)).collect(),
    }
}

fn inspected(text: &str, prefix_matches: bool) -> Inspected {
    Inspected {
        length: text.len() as u64,
        complete: text.rfind('\n').map_or(0, |at| at as u64 + 1),
        prefix_matches,
        whole: BlobHash::of(text.as_bytes()),
    }
}

fn parts(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| hash(part)).collect()
}

#[test]
fn a_transcript_that_grew_sends_only_what_was_appended_as_the_next_part() {
    let text = "one\ntwo\n";
    let now = "one\ntwo\nthree\n";

    assert_eq!(
        what_to_send(
            Some(&held(&["one\ntwo\n"], text)),
            "s",
            &parts(&["one\ntwo\n"]),
            &inspected(now, true)
        ),
        ToSend::Append {
            from: text.len() as u64,
            part: 1
        }
    );
}

#[test]
fn a_transcript_that_didnt_grow_sends_nothing() {
    let text = "one\n";

    assert_eq!(
        what_to_send(
            Some(&held(&["one\n"], text)),
            "s",
            &parts(&["one\n"]),
            &inspected(text, true)
        ),
        ToSend::Nothing
    );
}

#[test]
fn a_transcript_that_no_longer_starts_with_what_was_sent_goes_up_whole_as_part_0() {
    assert_eq!(
        what_to_send(
            Some(&held(&["one\n"], "one\n")),
            "s",
            &parts(&["one\n"]),
            &inspected("ONE\ntwo\n", false)
        ),
        ToSend::Whole
    );
}

#[test]
fn a_log_with_parts_this_machine_doesnt_know_gets_the_new_bytes_as_a_part_it_has_already() {
    // Another Machine sent part 1 while this Machine's turn ran. This
    // Machine's bytes go as part 1 too, which the log's first loses to,
    // rather than as part 0, which would erase the other turn.
    assert_eq!(
        what_to_send(
            Some(&held(&["one\n"], "one\n")),
            "s",
            &parts(&["one\n", "from another machine\n"]),
            &inspected("one\ntwo\n", true)
        ),
        ToSend::Append { from: 4, part: 1 }
    );
}

#[test]
fn a_log_that_doesnt_start_with_what_this_machine_sent_makes_the_whole_transcript_part_0() {
    assert_eq!(
        what_to_send(
            Some(&held(&["one\n"], "one\n")),
            "s",
            &parts(&["something else\n"]),
            &inspected("one\ntwo\n", true)
        ),
        ToSend::Whole
    );
}

#[test]
fn a_transcript_never_sent_goes_up_whole() {
    assert_eq!(
        what_to_send(None, "s", &[], &inspected("one\n", false)),
        ToSend::Whole
    );
}

#[test]
fn a_line_still_being_written_isnt_sent() {
    assert_eq!(
        what_to_send(None, "s", &[], &inspected("partial", false)),
        ToSend::Nothing
    );
}

#[test]
fn the_log_is_put_down_whole_when_this_machine_has_no_file_or_a_different_one() {
    let log = parts(&["a\n", "b\n"]);
    let known = held(&["a\n", "b\n"], "a\nb\n");

    assert_eq!(
        what_to_fill(None, "s", &log, true, true, 4),
        ToFill::Rewrite
    );
    assert_eq!(
        what_to_fill(Some(&known), "s", &log, false, false, 0),
        ToFill::Rewrite
    );
    assert_eq!(
        what_to_fill(Some(&known), "s", &log, true, false, 4),
        ToFill::Rewrite
    );
}

#[test]
fn a_file_that_holds_a_prefix_of_the_logs_parts_gets_the_rest_appended() {
    let known = held(&["a\n"], "a\n");

    assert_eq!(
        what_to_fill(
            Some(&known),
            "s",
            &parts(&["a\n", "b\n", "c\n"]),
            true,
            true,
            2
        ),
        ToFill::Append { from: 1 }
    );
}

#[test]
fn a_file_with_bytes_the_log_hasnt_gets_the_log_written_over_it() {
    let known = held(&["a\n"], "a\n");

    assert_eq!(
        what_to_fill(Some(&known), "s", &parts(&["a\n", "b\n"]), true, true, 9),
        ToFill::Rewrite
    );
}

#[test]
fn a_file_that_holds_what_the_log_has_is_left_alone() {
    let known = held(&["a\n", "b\n"], "a\nb\n");

    assert_eq!(
        what_to_fill(Some(&known), "s", &parts(&["a\n", "b\n"]), true, true, 4),
        ToFill::Nothing
    );
}

#[test]
fn a_part_of_this_machines_that_the_log_dropped_is_written_back_from_the_log() {
    // Two Machines each appended a part 1: the log kept the other's.
    let known = held(&["a\n", "mine\n"], "a\nmine\n");

    assert_eq!(
        what_to_fill(
            Some(&known),
            "s",
            &parts(&["a\n", "theirs\n"]),
            true,
            true,
            7
        ),
        ToFill::Rewrite
    );
}

#[test]
fn a_file_is_read_up_to_its_last_line_break_and_checked_against_what_was_sent() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("s.jsonl");
    fs::write(&path, "one\ntwo\nthr").unwrap();

    let read = inspect(&path, Some((4, &hash("one\n")))).unwrap().unwrap();

    assert_eq!((read.length, read.complete), (11, 8));
    assert!(read.prefix_matches);
    assert_eq!(read.whole, BlobHash::of(b"one\ntwo\n"));
    let other = inspect(&path, Some((4, &hash("ONE\n")))).unwrap().unwrap();
    assert!(!other.prefix_matches);
    assert!(
        inspect(&directory.path().join("missing"), None)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_transcript_is_appended_to_in_place_or_written_whole_through_a_rename() {
    let directory = tempfile::tempdir().unwrap();
    let entry = directory.path().join("entry");
    let path = entry.join("s.jsonl");
    let (first, second) = (directory.path().join("p1"), directory.path().join("p2"));
    fs::write(&first, "one\n").unwrap();
    fs::write(&second, "two\n").unwrap();

    let whole = write_transcript(
        &path,
        (&entry, &entry),
        &[first.clone(), second.clone()],
        false,
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
    assert_eq!(whole.bytes, 8);
    assert_eq!(whole.hash, BlobHash::of(b"one\ntwo\n"));

    fs::write(&first, "three\n").unwrap();
    let appended = write_transcript(&path, (&entry, &entry), &[first], true).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\nthree\n");
    assert_eq!(appended.hash, BlobHash::of(b"one\ntwo\nthree\n"));
    assert_eq!(
        fs::read_dir(&entry).unwrap().count(),
        1,
        "no temporary file is left in Claude Code's directory"
    );
}

#[test]
fn a_range_that_fits_is_one_piece_and_a_larger_one_is_cut_at_line_breaks() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("s.jsonl");
    // Five lines of eight bytes.
    fs::write(&path, "{\"a\":1}\n".repeat(5)).unwrap();

    assert_eq!(pieces(&path, 0, 40, None).unwrap(), Some(vec![(0, 40)]));
    assert_eq!(pieces(&path, 0, 40, Some(40)).unwrap(), Some(vec![(0, 40)]));
    assert_eq!(
        pieces(&path, 0, 40, Some(20)).unwrap(),
        Some(vec![(0, 16), (16, 32), (32, 40)])
    );
    assert_eq!(
        pieces(&path, 8, 40, Some(16)).unwrap(),
        Some(vec![(8, 24), (24, 40)]),
        "from where an earlier part ended"
    );
}

#[test]
fn a_line_longer_than_the_limit_has_no_piece_that_holds_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("s.jsonl");
    fs::write(&path, format!("short\n{}\nshort\n", "x".repeat(30))).unwrap();

    assert_eq!(pieces(&path, 0, 43, Some(16)).unwrap(), None);
}

#[test]
fn a_transcript_in_an_entry_that_is_a_link_isnt_written() {
    let directory = tempfile::tempdir().unwrap();
    let outside = directory.path().join("outside");
    fs::create_dir(&outside).unwrap();
    let entry = directory.path().join("entry");
    std::os::unix::fs::symlink(&outside, &entry).unwrap();
    let part = directory.path().join("part");
    fs::write(&part, "one\n").unwrap();

    let refused = write_transcript(&entry.join("s.jsonl"), (&entry, &entry), &[part], false);

    assert!(refused.is_err());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_transcript_that_is_a_link_isnt_appended_to_or_read() {
    let directory = tempfile::tempdir().unwrap();
    let entry = directory.path().join("entry");
    fs::create_dir(&entry).unwrap();
    let target = directory.path().join("target");
    fs::write(&target, "precious\n").unwrap();
    let path = entry.join("s.jsonl");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    let part = directory.path().join("part");
    fs::write(&part, "one\n").unwrap();

    let appended = write_transcript(&path, (&entry, &entry), &[part], true);

    assert!(appended.is_err());
    assert!(inspect(&path, None).is_err());
    assert_eq!(fs::read_to_string(&target).unwrap(), "precious\n");
}
