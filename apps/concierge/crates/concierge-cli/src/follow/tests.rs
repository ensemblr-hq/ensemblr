//! What `follow` prints for a Task's history and its status.

use concierge_client::{Author, Entry, EntryId, EntryKind, HeldMessage, TaskStatus};
use concierge_core::{AccessLevel, Grant, Harness, MachineId};

use super::{
    Streamed, drop_typed, elsewhere_notes, entries_after, folder_line, next_line, setting_line,
};

/// An answer of Claude's saying `text`, the entry numbered `sequence` of
/// `machine`. Returns the entry.
fn answer(machine: MachineId, sequence: u64, text: &str) -> Entry {
    Entry {
        id: EntryId { machine, sequence },
        at: 0,
        kind: EntryKind::Message {
            author: Author::Claude,
            text: text.to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        },
        subagent: None,
    }
}

fn held(text: &str, files: &[&str]) -> HeldMessage {
    HeldMessage {
        text: text.to_owned(),
        attachments: files.iter().map(Into::into).collect(),
    }
}

#[test]
fn a_task_at_work_elsewhere_says_whose_turn_it_is_and_what_waits_for_it() {
    let status = TaskStatus::Elsewhere {
        machine: "desktop".to_owned(),
        by: None,
    };

    assert_eq!(
        elsewhere_notes(
            &status,
            &[
                held("Next", &[]),
                held("More\nlines", &["/scratch/a.pdf"]),
                held("", &["/scratch/a.pdf", "/scratch/b.pdf"]),
            ]
        ),
        [
            "(at work on desktop)",
            "(waits for desktop to finish: Next)",
            "(waits for desktop to finish: More [1 file])",
            "(waits for desktop to finish:  [2 files])",
        ]
    );
}

#[test]
fn a_collaborators_turn_says_whose_it_is() {
    let status = TaskStatus::Elsewhere {
        machine: "Bo's laptop".to_owned(),
        by: Some("bo@example.com".to_owned()),
    };

    assert_eq!(
        elsewhere_notes(&status, &[]),
        ["(working on bo@example.com's message on Bo's laptop)"]
    );
}

#[test]
fn a_grant_switched_on_says_so_and_a_new_level_names_the_level() {
    let switched = EntryKind::GrantsChanged {
        switched_on: vec![Grant::ComputerUse],
        switched_off: Vec::new(),
    };
    let level = EntryKind::AccessChanged {
        access: AccessLevel::FullAccess,
        grants: vec![Grant::ComputerUse],
    };

    assert_eq!(
        setting_line(&switched, Harness::ClaudeCode).as_deref(),
        Some("Computer use is now on")
    );
    assert_eq!(
        setting_line(&level, Harness::ClaudeCode).as_deref(),
        Some("Access level is now Full access, holding Computer use")
    );
    assert_eq!(
        setting_line(&EntryKind::Archived, Harness::ClaudeCode),
        None
    );
}

#[test]
fn a_task_at_work_here_or_idle_has_nothing_to_say_about_another_machine() {
    let none = Vec::<String>::new();
    assert_eq!(
        elsewhere_notes(&TaskStatus::Working, &[held("Next", &[])]),
        none
    );
    assert_eq!(elsewhere_notes(&TaskStatus::Idle, &[]), none);
}

#[test]
fn a_folders_history_rows_read_as_what_happened_to_it() {
    let path = std::path::PathBuf::from("/home/ada/Photos");
    let lines = [
        EntryKind::FolderAttached {
            path: path.clone(),
            read_only: false,
        },
        EntryKind::FolderAttached {
            path: path.clone(),
            read_only: true,
        },
        EntryKind::FolderModeChanged {
            path: path.clone(),
            read_only: true,
        },
        EntryKind::FolderModeChanged {
            path: path.clone(),
            read_only: false,
        },
        EntryKind::FolderDetached { path },
    ]
    .map(|kind| folder_line(&kind));

    assert_eq!(
        lines,
        [
            "(attached /home/ada/Photos)",
            "(attached /home/ada/Photos, read only)",
            "(made /home/ada/Photos read only)",
            "(made /home/ada/Photos read and write)",
            "(detached /home/ada/Photos)",
        ]
        .map(|line| Some(line.to_owned()))
    );
    assert_eq!(folder_line(&EntryKind::Archived), None);
}

#[test]
fn a_models_default_is_the_default_of_the_harness_that_runs_the_task() {
    let model = EntryKind::ModelChanged { model: None };
    let level = EntryKind::ThinkingLevelChanged { level: None };

    assert_eq!(
        setting_line(&model, Harness::Codex).as_deref(),
        Some("Model is now Codex's default")
    );
    assert_eq!(
        setting_line(&level, Harness::Pi).as_deref(),
        Some("Thinking level is now Pi's default")
    );
    assert_eq!(
        setting_line(&model, Harness::ClaudeCode).as_deref(),
        Some("Model is now Claude Code's default")
    );
}

#[tokio::test]
async fn a_line_typed_before_a_prompt_is_dropped_and_the_next_one_answers_it() {
    let (sender, typed) = tokio::sync::mpsc::unbounded_channel();
    let mut terminal = Some(typed);
    sender.send(Ok(Some("y".to_owned()))).unwrap();

    drop_typed(terminal.as_mut().unwrap());
    sender.send(Ok(Some("n".to_owned()))).unwrap();

    assert_eq!(
        next_line(&mut terminal).await.unwrap().as_deref(),
        Some("n")
    );
    drop(sender);
    assert_eq!(next_line(&mut terminal).await.unwrap(), None);
}

#[test]
fn a_snapshot_after_falling_behind_prints_only_what_is_new() {
    let mut streamed = Streamed::default();
    streamed.push("Hello, ");

    assert_eq!(streamed.catch_up(Some("Hello, world")), "world");
    assert_eq!(streamed.finish("Hello, world."), Some("."));
    assert_eq!(streamed.finish("Next"), None);
}

#[test]
fn a_message_with_two_entries_prints_neither_twice() {
    let mut streamed = Streamed::default();
    streamed.push("Hello, wo");

    assert_eq!(streamed.finish("Hello, "), Some(""));
    assert_eq!(streamed.finish("world"), Some("rld"));
}

#[test]
fn an_answer_after_a_missed_cancellation_is_printed_whole() {
    let mut streamed = Streamed::default();
    streamed.push("Interrupted ha");
    assert_eq!(streamed.finish("Another answer"), None);

    streamed.push("Interrupted ha");
    assert_eq!(streamed.catch_up(None), "");
    assert_eq!(streamed.finish("Int"), None);
}

/// A prompt of the user's saying `text`, the entry numbered `sequence` of
/// `machine`. Returns the entry.
fn prompt(machine: MachineId, sequence: u64, text: &str) -> Entry {
    let mut entry = answer(machine, sequence, text);
    if let EntryKind::Message { author, .. } = &mut entry.kind {
        *author = Author::User;
    }
    entry
}

/// Replays `history` on what `streamed` has on screen. Returns what each of
/// Claude's answers in it still prints, `None` for one printed whole.
fn replayed(streamed: &mut Streamed, history: &[Entry]) -> Vec<Option<String>> {
    history
        .iter()
        .filter_map(|entry| {
            streamed.replay(entry);
            match &entry.kind {
                EntryKind::Message {
                    author: Author::Claude,
                    text,
                    ..
                } => Some(streamed.finish(text).map(str::to_owned)),
                _ => None,
            }
        })
        .collect()
}

#[test]
fn an_answer_like_the_interrupted_one_before_it_is_printed_whole() {
    let machine: MachineId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
    let next = prompt(machine, 1, "And now?");

    let mut finished = Streamed::default();
    finished.push("Yes");
    let history = [next.clone(), answer(machine, 2, "Yes")];
    assert_eq!(replayed(&mut finished, &history), [None]);

    let mut partial = Streamed::default();
    partial.push("Yes");
    assert_eq!(replayed(&mut partial, &[next]), []);
    assert_eq!(partial.catch_up(Some("Yes, and")), "Yes, and");
    assert_eq!(partial.finish("Yes, and more"), Some(" more"));
}

#[test]
fn a_replayed_prompt_leaves_the_answer_finished_before_it_printed_once() {
    let machine: MachineId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
    let mut streamed = Streamed::default();
    streamed.push("Hel");
    let history = [
        answer(machine, 1, "Hello"),
        prompt(machine, 2, "Again"),
        answer(machine, 3, "Hello"),
    ];

    assert_eq!(
        replayed(&mut streamed, &history),
        [Some("lo".to_owned()), None]
    );
}

#[test]
fn a_replay_after_a_reconnect_leaves_out_the_answers_from_before() {
    let machine: MachineId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
    let history = [answer(machine, 1, "Old"), answer(machine, 2, "Hello")];
    let mut streamed = Streamed::default();
    streamed.push("Hel");

    let replayed = entries_after(&history, Some(history[0].id));

    assert_eq!(replayed, &history[1..]);
    assert_eq!(streamed.finish("Hello"), Some("lo"));
    assert_eq!(entries_after(&history, None), history);
}

#[test]
fn a_blank_block_between_two_entries_prints_neither_twice() {
    let mut streamed = Streamed::default();
    streamed.push("Hello\nworld");

    assert_eq!(streamed.finish("Hello"), Some(""));
    assert_eq!(streamed.finish("world"), Some(""));
    assert_eq!(streamed.finish("Next"), None);
}

#[test]
fn an_indented_block_after_a_blank_one_is_not_printed_twice() {
    let mut whole = Streamed::default();
    whole.push("Hello\n  world");
    assert_eq!(whole.finish("Hello"), Some(""));
    assert_eq!(whole.finish("  world"), Some(""));

    for blank in ["\n", "  ", " \n\t"] {
        for (printed, rest) in [("  ", "world"), ("  wo", "rld")] {
            let mut partial = Streamed::default();
            partial.push(&format!("Hello{blank}{printed}"));
            assert_eq!(partial.finish("Hello"), Some(""));
            let left = partial.finish("  world");
            assert_eq!(left, Some(rest), "{blank:?} {printed:?}");
        }
    }
}

#[test]
fn a_snapshot_after_a_trailing_blank_block_prints_only_what_is_new() {
    let mut streamed = Streamed::default();
    streamed.push("Hello\n");
    assert_eq!(streamed.finish("Hello"), Some(""));
    streamed.push("  Nex");

    assert_eq!(streamed.catch_up(Some("  Next one")), "t one");
    assert_eq!(streamed.finish("  Next one."), Some("."));
}

#[test]
fn an_answer_cut_at_the_field_limit_is_not_printed_again() {
    let limit = 1024 * 1024;
    let written = "a".repeat(limit + 1);
    let kept = &written[..limit];
    let entry = format!("{kept}\n[… 1 more bytes]");
    let mut streamed = Streamed::default();

    streamed.push(&written);
    streamed.push("after");
    assert_eq!(streamed.finish(&entry), Some(""));
    assert_eq!(streamed.finish("after"), Some(""));

    streamed.push(kept);
    assert_eq!(streamed.finish(&entry), Some("\n[… 1 more bytes]"));
}
