//! What a Published copy keeps of a Task's history (ADR 0095): the pure
//! part, from the history's entries to the copy's entries and the Scratch
//! files they name.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};

use concierge_core::OutputChange;
use concierge_protocol::{Author, Entry, EntryKind, failed_turn_message};
use ensemblr_sync::wire::{
    MAX_PUBLISHED_TEXT, PublishedEntry, PublishedEntryKind, PublishedFile, PublishedQuestion,
};

/// How many bytes the note that says a text was cut may take, which the cut
/// text leaves room for.
const CUT_NOTE_ROOM: usize = 64;

/// A copy's entries, before the files they name are read.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Draft {
    /// The entries, oldest first. An Output entry names its file by its
    /// place in [`Draft::wanted`].
    pub(super) entries: Vec<PublishedEntry>,
    /// The files to read from the Scratch, by their path in it with its
    /// parts joined by `/`, in the order the Task first touched them.
    pub(super) wanted: Vec<String>,
}

/// The copy's entries from `history`, oldest first, and the Scratch files
/// they name. Only an Output in `scratch` that isn't a Work file and that
/// no message attached counts; Settings changes, notices, permission
/// prompts and the rest stay out.
pub(super) fn draft(history: &[Entry], scratch: &Path) -> Draft {
    let attached: HashSet<&Path> = history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message { attachments, .. } => Some(attachments),
            _ => None,
        })
        .flatten()
        .map(std::path::PathBuf::as_path)
        .collect();
    // The calls that asked Questions: the Questions stand in for them.
    let asked: HashSet<&str> = history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Questions {
                call: Some(call), ..
            } => Some(call.as_str()),
            _ => None,
        })
        .collect();
    let mut created: HashMap<String, bool> = HashMap::new();
    for entry in history {
        if let Some((path, change)) = scratch_output(entry, scratch, &attached) {
            let was = created.entry(path).or_insert(false);
            *was |= change == OutputChange::Created;
        }
    }
    let mut wanted: Vec<String> = Vec::new();
    let mut entries = Vec::new();
    for entry in history {
        let stood_in_for = matches!(
            &entry.kind,
            EntryKind::ToolCall { call, .. } | EntryKind::ToolResult { call, .. }
                if asked.contains(call.as_str())
        );
        if stood_in_for {
            continue;
        }
        let kind = if let Some((path, _)) = scratch_output(entry, scratch, &attached) {
            if wanted.contains(&path) {
                continue;
            }
            let file = u32::try_from(wanted.len()).unwrap_or(u32::MAX);
            let created = created.get(&path).copied().unwrap_or(false);
            wanted.push(path);
            PublishedEntryKind::Output { file, created }
        } else if let Some(kind) = kept(&entry.kind).filter(|_| !is_repeat(entries.last(), entry)) {
            kind
        } else {
            continue;
        };
        entries.push(PublishedEntry {
            at: entry.at,
            subagent: entry.subagent.clone(),
            kind,
        });
    }
    Draft { entries, wanted }
}

/// The entries and files of `draft` once `found` says which of its wanted
/// files were read: `found[i]` is the file `draft.wanted[i]`, or `None` when
/// it was gone, or a link, or no file. A file that isn't there takes its
/// Output entry with it, and the others are numbered again.
pub(super) fn finish(
    draft: Draft,
    found: Vec<Option<PublishedFile>>,
) -> (Vec<PublishedEntry>, Vec<PublishedFile>) {
    let mut files = Vec::new();
    let mut places: Vec<Option<u32>> = Vec::with_capacity(found.len());
    for file in found {
        places.push(file.map(|file| {
            files.push(file);
            u32::try_from(files.len() - 1).unwrap_or(u32::MAX)
        }));
    }
    let entries = draft
        .entries
        .into_iter()
        .filter_map(|mut entry| {
            if let PublishedEntryKind::Output { file, .. } = &mut entry.kind {
                let place = places
                    .get(usize::try_from(*file).ok()?)
                    .copied()
                    .flatten()?;
                *file = place;
            }
            Some(entry)
        })
        .collect();
    (entries, files)
}

/// `entry`'s file in the Scratch, by its path in it, and how the Task
/// changed it, when it is an Output a copy shows.
fn scratch_output(
    entry: &Entry,
    scratch: &Path,
    attached: &HashSet<&Path>,
) -> Option<(String, OutputChange)> {
    let EntryKind::Output {
        path,
        change,
        work_file,
    } = &entry.kind
    else {
        return None;
    };
    if *work_file || attached.contains(path.as_path()) {
        return None;
    }
    let below = path.strip_prefix(scratch).ok()?;
    let mut parts = Vec::new();
    for component in below.components() {
        let Component::Normal(part) = component else {
            return None;
        };
        parts.push(part.to_str()?);
    }
    (!parts.is_empty()).then(|| (parts.join("/"), *change))
}

/// What a copy keeps of `kind`, or `None` for what stays out. Of the notices it
/// keeps the ones that say why a turn failed, in the place of the answer that
/// never came.
fn kept(kind: &EntryKind) -> Option<PublishedEntryKind> {
    Some(match kind {
        EntryKind::Message {
            author: Author::User,
            sender,
            text,
            ..
        } => PublishedEntryKind::UserMessage {
            text: cut(text),
            sender: sender.clone(),
        },
        EntryKind::Message {
            author: Author::Claude,
            text,
            ..
        }
        | EntryKind::Notice {
            text,
            cause: Some(_),
            ..
        } => PublishedEntryKind::ClaudeMessage { text: cut(text) },
        EntryKind::ToolCall { call, tool, input } => PublishedEntryKind::ToolCall {
            call: call.clone(),
            tool: tool.clone(),
            input: cut(input),
        },
        EntryKind::ToolResult {
            call,
            output,
            failed,
            refused,
            ..
        } => PublishedEntryKind::ToolResult {
            call: call.clone(),
            output: cut(output),
            failed: *failed,
            refused: *refused,
        },
        EntryKind::Questions {
            questions,
            declined,
            ..
        } => PublishedEntryKind::Questions {
            questions: questions
                .iter()
                .map(|asked| PublishedQuestion {
                    header: cut(&asked.header),
                    question: cut(&asked.question),
                    answer: asked.answer.as_deref().map(cut),
                    notes: asked.notes.as_deref().map(cut),
                })
                .collect(),
            declined: *declined,
        },
        EntryKind::CommandOutput { command, text } => PublishedEntryKind::CommandOutput {
            command: command.clone(),
            text: cut(text),
        },
        _ => return None,
    })
}

/// Whether `entry` is a failed turn's notice that says just what `last`, Claude's
/// message right before it, does: an older Concierge kept both.
fn is_repeat(last: Option<&PublishedEntry>, entry: &Entry) -> bool {
    let EntryKind::Notice {
        text: notice,
        cause: Some(_),
        ..
    } = &entry.kind
    else {
        return false;
    };
    matches!(
        last,
        Some(PublishedEntry {
            kind: PublishedEntryKind::ClaudeMessage { text },
            subagent: None,
            ..
        }) if failed_turn_message(notice).map(str::trim) == Some(text.trim())
    )
}

/// `text`, or the start of it with a line that says how much was cut when
/// it is longer than a copy keeps. The cut falls on a character boundary,
/// and the whole stays within [`MAX_PUBLISHED_TEXT`].
fn cut(text: &str) -> String {
    if text.len() <= MAX_PUBLISHED_TEXT {
        return text.to_owned();
    }
    let kept = text
        .get(..text.floor_char_boundary(MAX_PUBLISHED_TEXT - CUT_NOTE_ROOM))
        .unwrap_or_default();
    format!("{kept}\n\n[{} bytes cut]", text.len() - kept.len())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_core::{FailureCause, MachineId, OutputChange, TurnFailure};
    use concierge_protocol::{AnsweredQuestion, Author, Entry, EntryCause, EntryId, EntryKind};
    use ensemblr_sync::wire::{MAX_PUBLISHED_TEXT, PublishedEntryKind, PublishedFile};
    use uuid::Uuid;

    use super::{Draft, draft, finish};

    const SCRATCH: &str = "/data/scratch/task";

    fn entry(at: u64, kind: EntryKind) -> Entry {
        Entry {
            id: EntryId {
                machine: MachineId::from_uuid(Uuid::from_u128(1)),
                sequence: at,
            },
            at,
            kind,
            subagent: None,
        }
    }

    fn message(at: u64, author: Author, text: &str) -> Entry {
        entry(
            at,
            EntryKind::Message {
                author,
                sender: None,
                text: text.to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
            },
        )
    }

    fn output(at: u64, path: &str, change: OutputChange, work_file: bool) -> Entry {
        entry(
            at,
            EntryKind::Output {
                path: PathBuf::from(path),
                change,
                work_file,
            },
        )
    }

    fn kinds(draft: &Draft) -> Vec<&PublishedEntryKind> {
        draft.entries.iter().map(|entry| &entry.kind).collect()
    }

    /// A missing sign-in the Harness said `text` of, on this Machine.
    fn signed_out(text: &str) -> EntryCause {
        EntryCause {
            cause: FailureCause::said(TurnFailure::NotSignedIn, text),
            here: true,
        }
    }

    #[test]
    fn a_failed_turn_and_a_failed_agent_keep_what_they_said() {
        let history = [
            message(1, Author::User, "hello"),
            entry(
                2,
                EntryKind::ToolResult {
                    call: "c1".to_owned(),
                    output: "token expired".to_owned(),
                    failed: true,
                    refused: false,
                    cause: Some(signed_out("token expired")),
                },
            ),
            entry(
                3,
                EntryKind::Notice {
                    text: "The turn failed: Login expired".to_owned(),
                    remedy: None,
                    cause: Some(signed_out("Login expired")),
                },
            ),
        ];

        let copy = draft(&history, Path::new(SCRATCH));

        assert_eq!(
            kinds(&copy)[1..],
            [
                &PublishedEntryKind::ToolResult {
                    call: "c1".to_owned(),
                    output: "token expired".to_owned(),
                    failed: true,
                    refused: false,
                },
                &PublishedEntryKind::ClaudeMessage {
                    text: "The turn failed: Login expired".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn a_failure_an_older_concierge_kept_twice_is_said_once() {
        let history = [
            message(1, Author::User, "hello"),
            message(2, Author::Claude, "Login expired"),
            entry(
                3,
                EntryKind::Notice {
                    text: "The turn failed: Login expired".to_owned(),
                    remedy: None,
                    cause: Some(signed_out("Login expired")),
                },
            ),
        ];

        let copy = draft(&history, Path::new(SCRATCH));

        assert_eq!(
            kinds(&copy)[1..],
            [&PublishedEntryKind::ClaudeMessage {
                text: "Login expired".to_owned(),
            }]
        );
    }

    #[test]
    fn a_failure_whose_last_word_was_the_answer_is_still_said() {
        let history = [
            message(1, Author::Claude, "expired"),
            entry(
                2,
                EntryKind::Notice {
                    text: "The turn failed: Login expired".to_owned(),
                    remedy: None,
                    cause: Some(signed_out("Login expired")),
                },
            ),
        ];

        assert_eq!(kinds(&draft(&history, Path::new(SCRATCH))).len(), 2);
    }

    #[test]
    fn messages_and_tools_keep_their_order_and_their_subagent() {
        let mut call = entry(
            2,
            EntryKind::ToolCall {
                call: "c1".to_owned(),
                tool: "Task".to_owned(),
                input: "{}".to_owned(),
            },
        );
        call.subagent = None;
        let mut inside = message(3, Author::Claude, "looking");
        inside.subagent = Some("c1".to_owned());
        let history = [
            message(1, Author::User, "hello"),
            call,
            inside,
            entry(
                4,
                EntryKind::ToolResult {
                    call: "c1".to_owned(),
                    output: "done".to_owned(),
                    failed: false,
                    refused: false,
                    cause: None,
                },
            ),
        ];

        let drafted = draft(&history, Path::new(SCRATCH));

        assert_eq!(drafted.entries.len(), 4);
        assert_eq!(
            drafted
                .entries
                .iter()
                .map(|entry| entry.at)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
        assert_eq!(drafted.entries[2].subagent.as_deref(), Some("c1"));
        assert_eq!(drafted.entries[0].subagent, None);
        assert!(matches!(
            drafted.entries[1].kind,
            PublishedEntryKind::ToolCall { .. }
        ));
    }

    #[test]
    fn what_a_reader_has_no_use_for_stays_out() {
        let history = [
            entry(1, EntryKind::Created),
            entry(
                2,
                EntryKind::Renamed {
                    title: "Trip".to_owned(),
                },
            ),
            entry(
                3,
                EntryKind::Notice {
                    text: "careful".to_owned(),
                    remedy: None,
                    cause: None,
                },
            ),
            entry(4, EntryKind::Archived),
            message(5, Author::Claude, "hi"),
        ];

        let drafted = draft(&history, Path::new(SCRATCH));

        assert_eq!(
            kinds(&drafted),
            [&PublishedEntryKind::ClaudeMessage {
                text: "hi".to_owned()
            }]
        );
    }

    #[test]
    fn only_outputs_in_the_scratch_that_are_not_work_files_or_attachments_count() {
        let mut sent = message(1, Author::User, "here");
        if let EntryKind::Message { attachments, .. } = &mut sent.kind {
            attachments.push(PathBuf::from(format!("{SCRATCH}/attached.pdf")));
        }
        let history = [
            sent,
            output(
                2,
                &format!("{SCRATCH}/plan.md"),
                OutputChange::Created,
                false,
            ),
            output(3, "/home/me/elsewhere.md", OutputChange::Created, false),
            output(
                4,
                &format!("{SCRATCH}/attached.pdf"),
                OutputChange::Changed,
                false,
            ),
            output(
                5,
                &format!("{SCRATCH}/.git/config"),
                OutputChange::Created,
                true,
            ),
            output(
                6,
                &format!("{SCRATCH}/notes/b.txt"),
                OutputChange::Changed,
                false,
            ),
        ];

        let drafted = draft(&history, Path::new(SCRATCH));

        assert_eq!(drafted.wanted, ["plan.md", "notes/b.txt"]);
        assert_eq!(
            kinds(&drafted)[1..],
            [
                &PublishedEntryKind::Output {
                    file: 0,
                    created: true
                },
                &PublishedEntryKind::Output {
                    file: 1,
                    created: false
                },
            ]
        );
    }

    #[test]
    fn a_file_touched_twice_is_one_entry_and_created_if_any_touch_created_it() {
        let history = [
            output(1, &format!("{SCRATCH}/a.md"), OutputChange::Changed, false),
            output(2, &format!("{SCRATCH}/b.md"), OutputChange::Created, false),
            output(3, &format!("{SCRATCH}/a.md"), OutputChange::Created, false),
        ];

        let drafted = draft(&history, Path::new(SCRATCH));

        assert_eq!(drafted.wanted, ["a.md", "b.md"]);
        assert_eq!(
            kinds(&drafted),
            [
                &PublishedEntryKind::Output {
                    file: 0,
                    created: true
                },
                &PublishedEntryKind::Output {
                    file: 1,
                    created: true
                },
            ]
        );
    }

    #[test]
    fn a_path_that_climbs_out_of_the_scratch_is_no_output_of_it() {
        let history = [output(
            1,
            &format!("{SCRATCH}/../other/secret.txt"),
            OutputChange::Created,
            false,
        )];

        assert_eq!(draft(&history, Path::new(SCRATCH)).entries, []);
    }

    #[test]
    fn a_text_over_the_limit_is_cut_on_a_character_boundary_and_says_so() {
        let long = "é".repeat(MAX_PUBLISHED_TEXT);
        let history = [message(1, Author::Claude, &long)];

        let drafted = draft(&history, Path::new(SCRATCH));

        let PublishedEntryKind::ClaudeMessage { text } = &drafted.entries[0].kind else {
            panic!("a message stays a message");
        };
        assert!(text.len() <= MAX_PUBLISHED_TEXT, "{}", text.len());
        assert!(
            text.ends_with(" bytes cut]"),
            "{}",
            &text[text.len() - 20..]
        );
        assert!(text.starts_with("éé"));
    }

    #[test]
    fn a_text_at_the_limit_is_kept_whole() {
        let exact = "x".repeat(MAX_PUBLISHED_TEXT);
        let history = [message(1, Author::User, &exact)];

        let drafted = draft(&history, Path::new(SCRATCH));

        assert_eq!(
            drafted.entries[0].kind,
            PublishedEntryKind::UserMessage {
                text: exact,
                sender: None
            }
        );
    }

    #[test]
    fn answered_questions_keep_their_answers() {
        let history = [entry(
            1,
            EntryKind::Questions {
                call: None,
                questions: vec![AnsweredQuestion {
                    header: "Format".to_owned(),
                    question: "Which format?".to_owned(),
                    answer: Some("PDF".to_owned()),
                    notes: None,
                }],
                declined: false,
            },
        )];

        let drafted = draft(&history, Path::new(SCRATCH));

        let PublishedEntryKind::Questions {
            questions,
            declined,
        } = &drafted.entries[0].kind
        else {
            panic!("questions stay questions");
        };
        assert!(!declined);
        assert_eq!(questions[0].answer.as_deref(), Some("PDF"));
    }

    #[test]
    fn the_call_that_asked_questions_and_its_result_stand_in_the_questions() {
        let history = [
            entry(
                1,
                EntryKind::ToolCall {
                    call: "q1".to_owned(),
                    tool: "AskUserQuestion".to_owned(),
                    input: "{}".to_owned(),
                },
            ),
            entry(
                2,
                EntryKind::ToolCall {
                    call: "other".to_owned(),
                    tool: "Bash".to_owned(),
                    input: "{}".to_owned(),
                },
            ),
            entry(
                3,
                EntryKind::Questions {
                    call: Some("q1".to_owned()),
                    questions: Vec::new(),
                    declined: false,
                },
            ),
            entry(
                4,
                EntryKind::ToolResult {
                    call: "q1".to_owned(),
                    output: "answered".to_owned(),
                    failed: false,
                    refused: false,
                    cause: None,
                },
            ),
        ];

        let drafted = draft(&history, Path::new(SCRATCH));

        let calls: Vec<&str> = drafted
            .entries
            .iter()
            .map(|entry| match &entry.kind {
                PublishedEntryKind::ToolCall { call, .. } => call.as_str(),
                PublishedEntryKind::Questions { .. } => "questions",
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(calls, ["other", "questions"]);
    }

    #[test]
    fn a_file_that_is_gone_takes_its_output_entry_and_the_others_are_numbered_again() {
        let history = [
            output(
                1,
                &format!("{SCRATCH}/gone.md"),
                OutputChange::Created,
                false,
            ),
            output(
                2,
                &format!("{SCRATCH}/kept.md"),
                OutputChange::Created,
                false,
            ),
            message(3, Author::Claude, "done"),
        ];
        let drafted = draft(&history, Path::new(SCRATCH));
        let kept = PublishedFile {
            path: "kept.md".to_owned(),
            size: 4,
            blob: None,
        };

        let (entries, files) = finish(drafted, vec![None, Some(kept.clone())]);

        assert_eq!(files, [kept]);
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0].kind,
            PublishedEntryKind::Output {
                file: 0,
                created: true
            }
        );
    }
}
