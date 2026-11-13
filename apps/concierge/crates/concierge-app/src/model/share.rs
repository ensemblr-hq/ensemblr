//! The Share picker's rules, as plain data (ADR 0039): which rows it lists
//! for what the user typed, which Project a new Task goes in, and what the
//! preview at its top says about the Share.

use concierge_client::TaskInfo;
use concierge_core::{MAX_SHARED_FILES, MAX_SHARED_TEXT, ProjectId, Share, TaskId};

use crate::model::projects::ProjectList;
use crate::model::tasks::{TaskList, title};

/// The most Tasks the picker lists. Typing finds older ones.
pub(crate) const MAX_TASK_ROWS: usize = 50;

/// How many lines of shared text the preview shows.
pub(crate) const PREVIEW_LINES: usize = 3;

/// How many characters of shared text the preview shows.
const PREVIEW_CHARACTERS: usize = 280;

/// One row the user can pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickerRow {
    /// Start a Task, in the Project the picker has chosen or in none.
    NewTask,
    /// Put the Share in this Task.
    Task(TaskId),
}

/// The rows for `query`. With nothing typed, "New Task" comes first and the
/// most recently active Tasks follow it. Typing keeps the Tasks whose Title
/// or Project holds every word typed, those whose Title starts with it
/// first, and moves "New Task" after them, so Enter takes the best match.
pub(crate) fn rows(tasks: &TaskList, projects: &ProjectList, query: &str) -> Vec<PickerRow> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return std::iter::once(PickerRow::NewTask)
            .chain(
                tasks
                    .unarchived()
                    .take(MAX_TASK_ROWS)
                    .map(|task| PickerRow::Task(task.id)),
            )
            .collect();
    }
    let mut matching: Vec<(bool, TaskId)> = tasks
        .unarchived()
        .filter_map(|task| {
            let title = title(task).to_lowercase();
            let project = project_name(task, projects)
                .unwrap_or_default()
                .to_lowercase();
            let holds_all = words
                .iter()
                .all(|word| title.contains(word.as_str()) || project.contains(word.as_str()));
            holds_all.then(|| {
                let first = words
                    .first()
                    .is_some_and(|word| title.starts_with(word.as_str()));
                (!first, task.id)
            })
        })
        .collect();
    // Stable, so each group keeps the activity order.
    matching.sort_by_key(|(later, _)| *later);
    matching
        .into_iter()
        .take(MAX_TASK_ROWS)
        .map(|(_, id)| PickerRow::Task(id))
        .chain(std::iter::once(PickerRow::NewTask))
        .collect()
}

/// The name of `task`'s Project, when it has one the list knows.
pub(crate) fn project_name<'a>(task: &TaskInfo, projects: &'a ProjectList) -> Option<&'a str> {
    task.project
        .and_then(|id| projects.get(id))
        .map(|project| project.name.as_str())
}

/// The Project a new Task goes in after moving `step` places from
/// `current` through no Project and then each Project in the sidebar's
/// order, wrapping around. A Project the list no longer knows counts as
/// none.
pub(crate) fn project_after(
    projects: &ProjectList,
    current: Option<ProjectId>,
    step: isize,
) -> Option<ProjectId> {
    let choices: Vec<Option<ProjectId>> = std::iter::once(None)
        .chain(projects.iter().map(|project| Some(project.id)))
        .collect();
    let at = choices
        .iter()
        .position(|choice| *choice == current)
        .unwrap_or(0);
    let count = isize::try_from(choices.len()).unwrap_or(1);
    let at = isize::try_from(at).unwrap_or(0);
    let next = usize::try_from((at + step).rem_euclid(count)).unwrap_or(0);
    choices.get(next).copied().flatten()
}

/// What the preview's first line says the Share holds: "2 files and a
/// link", "Text", "A link and text".
pub(crate) fn headline(share: &Share) -> String {
    let mut parts = Vec::new();
    match share.files().len() {
        0 => {}
        1 => parts.push("a file".to_owned()),
        count => parts.push(format!("{count} files")),
    }
    match share.links().len() {
        0 => {}
        1 => parts.push("a link".to_owned()),
        count => parts.push(format!("{count} links")),
    }
    if !share.text().is_empty() {
        parts.push("text".to_owned());
    }
    let joined = match parts.as_slice() {
        [] => "Nothing".to_owned(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    capitalized(&joined)
}

/// What the preview says was left out, if anything.
pub(crate) fn left_out_note(share: &Share) -> Option<String> {
    let left_out = share.left_out();
    let mut notes = Vec::new();
    match left_out.files {
        0 => {}
        1 => notes.push(format!(
            "1 file was left out: a message takes {MAX_SHARED_FILES} files on this machine at most."
        )),
        count => notes.push(format!(
            "{count} files were left out: a message takes {MAX_SHARED_FILES} files on this machine \
             at most."
        )),
    }
    match left_out.links {
        0 => {}
        1 => notes.push("1 link was left out.".to_owned()),
        count => notes.push(format!("{count} links were left out.")),
    }
    if left_out.text_cut {
        notes.push(format!(
            "The text was cut to its first {} KB.",
            MAX_SHARED_TEXT / 1000
        ));
    }
    (!notes.is_empty()).then(|| notes.join(" "))
}

/// The start of `text` for the preview: its first [`PREVIEW_LINES`] lines,
/// no more than [`PREVIEW_CHARACTERS`] of it, with "…" where it goes on.
pub(crate) fn excerpt(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut shown = lines
        .iter()
        .take(PREVIEW_LINES)
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    let mut cut = lines.len() > PREVIEW_LINES;
    if let Some((end, _)) = shown.char_indices().nth(PREVIEW_CHARACTERS) {
        shown.truncate(end);
        cut = true;
    }
    if cut {
        format!("{}…", shown.trim_end())
    } else {
        shown
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use concierge_client::{ProjectInfo, TaskInfo, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, ProjectId, Share, TaskId};

    use super::{PickerRow, excerpt, headline, left_out_note, project_after, rows};
    use crate::model::projects::ProjectList;
    use crate::model::tasks::TaskList;

    fn id(n: u8) -> TaskId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
            .parse()
            .unwrap()
    }

    fn project_id(n: u8) -> ProjectId {
        format!("0190f0e2-6c1e-7b1a-9f00-1000000000{n:02}")
            .parse()
            .unwrap()
    }

    fn task(n: u8, title: &str, project: Option<u8>, last_activity: u64) -> TaskInfo {
        TaskInfo {
            id: id(n),
            title: Some(title.to_owned()),
            archived: false,
            pinned: None,
            project: project.map(project_id),
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            harness: concierge_core::Harness::ClaudeCode,
            harness_missing: false,
            can_change_harness: false,
            status: TaskStatus::Idle,
            created: 0,
            last_activity,
            place: 0,
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        }
    }

    fn projects() -> ProjectList {
        let mut list = ProjectList::default();
        list.reset(vec![
            ProjectInfo {
                id: project_id(1),
                name: "Taxes".to_owned(),
                folders: Vec::new(),
                read_only: Vec::new(),
                conflicts: Vec::new(),
                places: Vec::new(),
                account: concierge_core::AccountChoice::ThisMachineOnly,
                ensemblr_projects: Vec::new(),
            },
            ProjectInfo {
                id: project_id(2),
                name: "Garden".to_owned(),
                folders: Vec::new(),
                read_only: Vec::new(),
                conflicts: Vec::new(),
                places: Vec::new(),
                account: concierge_core::AccountChoice::ThisMachineOnly,
                ensemblr_projects: Vec::new(),
            },
        ]);
        list
    }

    fn tasks() -> TaskList {
        let mut list = TaskList::default();
        list.reset(vec![
            task(1, "Receipts for 2025", Some(1), 30),
            task(2, "Plan the beds", Some(2), 20),
            task(3, "My receipts scanner", None, 10),
            TaskInfo {
                archived: true,
                ..task(4, "Old receipts", None, 40)
            },
        ]);
        list
    }

    #[test]
    fn with_nothing_typed_new_task_comes_first_then_the_recent_tasks() {
        assert_eq!(
            rows(&tasks(), &projects(), "  "),
            [
                PickerRow::NewTask,
                PickerRow::Task(id(1)),
                PickerRow::Task(id(2)),
                PickerRow::Task(id(3)),
            ]
        );
    }

    #[test]
    fn typing_keeps_matching_tasks_first_and_new_task_last() {
        assert_eq!(
            rows(&tasks(), &projects(), "receipts"),
            [
                PickerRow::Task(id(1)),
                PickerRow::Task(id(3)),
                PickerRow::NewTask
            ]
        );
        // A Title that starts with what was typed comes first.
        assert_eq!(
            rows(&tasks(), &projects(), "my"),
            [PickerRow::Task(id(3)), PickerRow::NewTask]
        );
    }

    #[test]
    fn every_word_must_match_the_title_or_the_project() {
        assert_eq!(
            rows(&tasks(), &projects(), "TAXES 2025"),
            [PickerRow::Task(id(1)), PickerRow::NewTask]
        );
        assert_eq!(
            rows(&tasks(), &projects(), "garden receipts"),
            [PickerRow::NewTask]
        );
    }

    #[test]
    fn the_project_choice_cycles_through_none_and_each_project() {
        let projects = projects();

        assert_eq!(project_after(&projects, None, 1), Some(project_id(1)));
        assert_eq!(
            project_after(&projects, Some(project_id(1)), 1),
            Some(project_id(2))
        );
        assert_eq!(project_after(&projects, Some(project_id(2)), 1), None);
        assert_eq!(project_after(&projects, None, -1), Some(project_id(2)));
        assert_eq!(
            project_after(&projects, Some(project_id(9)), 1),
            Some(project_id(1))
        );
        assert_eq!(project_after(&ProjectList::default(), None, 1), None);
    }

    #[test]
    fn the_headline_says_what_the_share_holds() {
        assert_eq!(headline(&Share::new()), "Nothing");
        assert_eq!(headline(&Share::new().with_text("x")), "Text");
        assert_eq!(headline(&Share::new().with_file("/a")), "A file");
        assert_eq!(
            headline(
                &Share::new()
                    .with_file("/a")
                    .with_file("/b")
                    .with_link("https://x.example")
                    .with_text("x")
            ),
            "2 files, a link and text"
        );
    }

    #[test]
    fn the_preview_says_what_was_left_out() {
        let share = Share::new().with_file("relative").with_link("not a link");

        assert_eq!(left_out_note(&Share::new().with_text("x")), None);
        assert_eq!(
            left_out_note(&share).as_deref(),
            Some(
                "1 file was left out: a message takes 20 files on this machine at most. 1 link was \
                 left out."
            )
        );
    }

    #[test]
    fn the_excerpt_shows_the_first_lines_and_marks_the_rest() {
        assert_eq!(excerpt("one\ntwo"), "one\ntwo");
        assert_eq!(excerpt("1\n2\n3\n4"), "1\n2\n3…");
        let long = "é".repeat(400);
        let shown = excerpt(&long);
        assert_eq!(shown.chars().count(), 281);
        assert!(shown.ends_with('…'));
    }
}
