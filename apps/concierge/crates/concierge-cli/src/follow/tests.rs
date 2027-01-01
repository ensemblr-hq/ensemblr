//! What `follow` prints for a Task's history and its status.

use std::collections::VecDeque;

use concierge_client::{
    Answer, AnswerId, Author, Entry, EntryId, EntryKind, HeldMessage, PermissionPrompt, TaskStatus,
};
use concierge_core::{AccessLevel, AskReason, Grant, Harness, MachineId};

use super::{
    Streamed, drop_typed, elsewhere_notes, entries_after, folder_line, next_line, queue,
    setting_line,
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
    let mut streamed = printed(1, "Hello, ");
    let answers = [became(1, &[])];

    streamed.resume(&answers);
    assert_eq!(
        streamed.catch_up(Some("Hello, world"), &answers),
        (true, "world")
    );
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
    assert_eq!(streamed.catch_up(None, &[]), (false, ""));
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
                } => Some(streamed.finish_entry(entry.id, text).map(str::to_owned)),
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
    assert_eq!(
        partial.catch_up(Some("Yes, and"), &[became(2, &[])]),
        (false, "Yes, and")
    );
    assert_eq!(partial.finish("Yes, and more"), Some(" more"));
}

/// The machine whose entries the replays below read.
fn machine() -> MachineId {
    "00000000-0000-0000-0000-000000000001".parse().unwrap()
}

/// The id of the answer numbered `number`. Returns it.
fn answer_id(number: u8) -> AnswerId {
    format!("00000000-0000-0000-0000-{number:012}")
        .parse()
        .unwrap()
}

/// The answer numbered `number` as the daemon remembers it, which became the
/// entries of [`machine`] numbered `entries`. Returns it.
fn became(number: u8, entries: &[u64]) -> Answer {
    let entry = |sequence: &u64| EntryId {
        machine: machine(),
        sequence: *sequence,
    };
    Answer {
        id: answer_id(number),
        entries: entries.iter().map(entry).collect(),
    }
}

/// What is on screen once `text` of the answer numbered `number` streamed.
/// Returns it.
fn printed(number: u8, text: &str) -> Streamed {
    let mut streamed = Streamed::default();
    streamed.begin(answer_id(number));
    streamed.push(text);
    streamed
}

#[test]
fn a_prompt_sent_while_an_answer_is_written_repeats_none_of_it() {
    let follow_up = prompt(machine(), 1, "And then?");

    let mut partial = printed(1, "Hel");
    let writing = [became(1, &[])];
    partial.resume(&writing);
    assert_eq!(replayed(&mut partial, std::slice::from_ref(&follow_up)), []);
    assert_eq!(partial.catch_up(Some("Hello"), &writing), (true, "lo"));
    assert_eq!(partial.finish("Hello."), Some("."));

    let mut finished = printed(1, "Hel");
    finished.resume(&[became(1, &[2]), became(2, &[3])]);
    let history = [
        follow_up,
        answer(machine(), 2, "Hello"),
        answer(machine(), 3, "Hello"),
    ];
    assert_eq!(
        replayed(&mut finished, &history),
        [Some("lo".to_owned()), None]
    );
}

#[test]
fn a_prompt_sent_while_an_answer_of_two_blocks_is_written_repeats_none_of_it() {
    let mut streamed = printed(1, "Hello\n  wo");
    streamed.resume(&[became(1, &[2, 3])]);
    let history = [
        prompt(machine(), 1, "And then?"),
        answer(machine(), 2, "Hello"),
        answer(machine(), 3, "  world"),
    ];

    assert_eq!(
        replayed(&mut streamed, &history),
        [Some(String::new()), Some("rld".to_owned())]
    );
}

#[test]
fn an_answer_like_the_one_known_to_be_interrupted_is_printed_whole() {
    let next = prompt(machine(), 1, "And now?");

    let mut finished = printed(1, "Yes");
    finished.resume(&[became(1, &[]), became(2, &[2])]);
    let history = [next, answer(machine(), 2, "Yes")];
    assert_eq!(replayed(&mut finished, &history), [None]);

    let mut partial = printed(1, "Yes");
    let answers = [became(1, &[]), became(2, &[])];
    partial.resume(&answers);
    assert_eq!(
        partial.catch_up(Some("Yes, and"), &answers),
        (false, "Yes, and")
    );
    assert_eq!(partial.finish("Yes, and more"), Some(" more"));
}

#[test]
fn another_answer_starting_forgets_the_one_cut_off_before_it() {
    let mut streamed = printed(1, "Yes");
    streamed.begin(answer_id(2));
    streamed.push("Ye");

    assert_eq!(streamed.finish("Yes"), Some("s"));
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
    let mut streamed = printed(1, "Hello\n");
    assert_eq!(streamed.finish("Hello"), Some(""));
    streamed.begin(answer_id(2));
    streamed.push("  Nex");
    let answers = [became(1, &[1]), became(2, &[])];

    streamed.resume(&answers);
    assert_eq!(
        streamed.catch_up(Some("  Next one"), &answers),
        (true, "t one")
    );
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

#[test]
fn a_permission_request_sent_again_takes_the_place_of_the_one_that_waits() {
    let asked = |request: &str, offered: Option<&str>| PermissionPrompt {
        request: request.to_owned(),
        tool: "Bash".to_owned(),
        display_name: None,
        description: None,
        input: String::new(),
        reason: None,
        blocked_path: None,
        why: AskReason::PermanentDelete,
        trigger: None,
        allow_for_task: offered.map(str::to_owned),
        agent: None,
    };
    let mut waiting = VecDeque::from([asked("r1", Some("rm")), asked("r2", None)]);
    let mut asking = None;

    assert!(!queue(&mut waiting, &mut asking, asked("r1", None)));
    assert!(queue(&mut waiting, &mut asking, asked("r3", None)));

    assert_eq!(
        waiting,
        [asked("r1", None), asked("r2", None), asked("r3", None)]
    );
}

#[test]
fn the_question_on_screen_is_asked_again_only_when_its_choices_change() {
    let asked = |request: &str, offered: Option<&str>, why: AskReason| PermissionPrompt {
        request: request.to_owned(),
        tool: "Bash".to_owned(),
        display_name: None,
        description: None,
        input: String::new(),
        reason: None,
        blocked_path: None,
        why,
        trigger: None,
        allow_for_task: offered.map(str::to_owned),
        agent: None,
    };
    let delete = AskReason::PermanentDelete;
    let first = asked("r1", Some("rm"), delete);
    let mut waiting = VecDeque::from([first, asked("r2", None, delete)]);
    let mut asking = Some("r1".to_owned());

    let same = asked("r1", Some("rm"), AskReason::ApprovalMode);
    queue(&mut waiting, &mut asking, same);
    queue(&mut waiting, &mut asking, asked("r2", Some("rm"), delete));
    assert_eq!(asking.as_deref(), Some("r1"));

    queue(&mut waiting, &mut asking, asked("r1", None, delete));
    assert_eq!(asking, None);
}
