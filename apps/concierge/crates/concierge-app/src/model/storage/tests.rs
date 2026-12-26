use std::path::PathBuf;

use concierge_client::{
    StorageItem, StorageItemKind, StorageReport, StorageTotals, TaskStorage, TrashOutcome,
};
use concierge_core::{OutputChange, ProjectId, TaskId};
use ensemblr_lang::Language;

use super::{
    Batch, IN_USE, Listing, OUTSIDE, ProjectFilter, Shown, Sort, TrashButton, fraction,
    hidden_line, item_facts, kind_label, listed, offers_removal, project_choices, project_label,
    remove_from_server_question, shares, task_facts, title, trash_button, trashed_message,
};

const HOUR: u64 = 60 * 60 * 1000;
const NOW: u64 = 1_000 * HOUR;

fn id(n: u8) -> TaskId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn project(n: u8) -> ProjectId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02}")
        .parse()
        .unwrap()
}

/// A report with no Tasks listed, `hidden` deleted ones left out.
fn report(hidden: u64) -> StorageReport {
    StorageReport {
        totals: StorageTotals::default(),
        tasks: Vec::new(),
        hidden_deleted_tasks: hidden,
        orphans: Vec::new(),
        speech_model: None,
        sync_server: None,
    }
}

/// A Task `n` of `size` bytes, last active `active` hours ago, deleted
/// `deleted` hours ago when given, in Project `in_project` when given.
fn task(
    n: u8,
    size: u64,
    active: u64,
    deleted: Option<u64>,
    in_project: Option<u8>,
) -> TaskStorage {
    TaskStorage {
        id: id(n),
        title: Some(format!("Task {n}")),
        project: in_project.map(project),
        project_name: in_project.map(|n| format!("Project {n}")),
        created: 0,
        last_activity: NOW - active * HOUR,
        deleted: deleted.map(|hours| NOW - hours * HOUR),
        size,
        items: Vec::new(),
        removable_from_server: false,
    }
}

fn tasks() -> Vec<TaskStorage> {
    vec![
        task(1, 300, 1, None, Some(2)),
        task(2, 9_000, 2, Some(30), None),
        task(3, 50, 40, Some(5), Some(1)),
        task(4, 1_200, 3, None, None),
    ]
}

fn ids(tasks: &[&TaskStorage]) -> Vec<TaskId> {
    tasks.iter().map(|task| task.id).collect()
}

fn item(kind: StorageItemKind, exists: bool, size: u64) -> StorageItem {
    StorageItem {
        path: PathBuf::from("/home/ada/notes.md"),
        kind,
        exists,
        directory: false,
        size,
        removable: true,
        cleanup: false,
    }
}

#[test]
fn the_list_starts_with_every_task_largest_first() {
    let tasks = tasks();

    assert_eq!(
        ids(&listed(&tasks, &Listing::default())),
        [id(2), id(4), id(1), id(3)]
    );
}

#[test]
fn by_date_a_deleted_task_counts_from_its_deletion() {
    let tasks = tasks();
    let listing = Listing {
        sort: Sort::Date,
        ..Listing::default()
    };

    // Task 3 was last active 40 h ago but deleted 5 h ago; Task 2 deleted
    // 30 h ago comes last.
    assert_eq!(ids(&listed(&tasks, &listing)), [id(1), id(4), id(3), id(2)]);
}

#[test]
fn the_filters_keep_deleted_or_live_tasks_and_one_project() {
    let tasks = tasks();
    let only = |shown, project| Listing {
        shown,
        project,
        sort: Sort::Size,
    };

    assert_eq!(
        ids(&listed(&tasks, &only(Shown::Deleted, ProjectFilter::Any))),
        [id(2), id(3)]
    );
    assert_eq!(
        ids(&listed(&tasks, &only(Shown::Live, ProjectFilter::Any))),
        [id(4), id(1)]
    );
    assert_eq!(
        ids(&listed(&tasks, &only(Shown::All, ProjectFilter::NoProject))),
        [id(2), id(4)]
    );
    assert_eq!(
        ids(&listed(
            &tasks,
            &only(Shown::Deleted, ProjectFilter::Project(project(1)))
        )),
        [id(3)]
    );
}

#[test]
fn the_project_filter_offers_the_reports_projects_by_name_then_no_project() {
    let mut tasks = tasks();
    tasks.push(task(5, 1, 1, None, Some(1)));
    let choices = project_choices(&tasks);

    let names: Vec<&str> = choices.iter().map(|choice| choice.name.as_str()).collect();
    assert_eq!(names, ["Project 1", "Project 2", "No Project"]);
    assert_eq!(project_label(ProjectFilter::Any, &choices), "All Projects");
    assert_eq!(
        project_label(ProjectFilter::Project(project(2)), &choices),
        "Project 2"
    );
}

#[test]
fn no_project_is_offered_only_when_a_task_has_none() {
    let tasks = vec![task(1, 1, 1, None, Some(1))];

    assert_eq!(project_choices(&tasks).len(), 1);
}

#[test]
fn a_task_says_its_project_and_when_it_was_deleted_or_active() {
    assert_eq!(
        task_facts(&task(3, 0, 40, Some(5), Some(1)), NOW),
        ["Project 1", "Deleted 5 h ago"]
    );
    assert_eq!(
        task_facts(&task(4, 0, 3, None, None), NOW),
        ["Active 3 h ago"]
    );
}

#[test]
fn a_task_without_a_title_is_untitled() {
    let mut untitled = task(1, 0, 0, None, None);
    untitled.title = None;
    assert_eq!(title(&untitled), "Untitled");
    untitled.title = Some("  ".to_owned());
    assert_eq!(title(&untitled), "Untitled");
}

#[test]
fn the_shares_follow_the_totals_and_add_up_to_their_sum() {
    let totals = StorageTotals {
        scratch: 1,
        attachments: 2,
        outputs_elsewhere: 4,
        claude_sessions: 8,
        codex_sessions: 64,
        pi_sessions: 128,
        speech_models: 16,
        database: 32,
    };
    let shares = shares(&totals);

    assert_eq!(
        shares.iter().map(|share| share.bytes).sum::<u64>(),
        totals.sum()
    );
    assert_eq!(shares[3].label, "Claude Code sessions");
    assert_eq!(shares[4].label, "Codex sessions");
    assert_eq!(shares[5].label, "Pi sessions");
    assert!((fraction(16, 64) - 0.25).abs() < f32::EPSILON);
    assert!(fraction(5, 0).abs() < f32::EPSILON);
}

#[test]
fn an_item_says_what_it_is_its_size_or_that_it_is_missing() {
    let created = StorageItemKind::Output {
        change: OutputChange::Created,
        in_scratch: false,
    };
    let changed_in_scratch = StorageItemKind::Output {
        change: OutputChange::Changed,
        in_scratch: true,
    };
    let scratch = StorageItemKind::Scratch { attachments: 1_500 };

    assert_eq!(kind_label(&item(created, true, 0)), "Created");
    assert_eq!(item_facts(&item(created, true, 2_100)), "2.1 KB");
    assert_eq!(item_facts(&item(created, false, 0)), "Missing");
    assert_eq!(kind_label(&item(changed_in_scratch, true, 0)), "Changed");
    assert_eq!(
        item_facts(&item(changed_in_scratch, true, 10)),
        "10 bytes · In its Scratch"
    );
    assert_eq!(
        item_facts(&item(scratch, true, 9_000)),
        "9.0 KB · 1.5 KB in attachments"
    );
    assert_eq!(
        kind_label(&item(StorageItemKind::ClaudeCode, true, 0)),
        "Claude Code"
    );
}

#[test]
fn a_work_folder_says_it_is_in_its_scratch_and_can_go_to_the_trash() {
    let work = item(StorageItemKind::WorkFolder, true, 4_200_000);

    assert_eq!(kind_label(&work), "Work folder");
    assert_eq!(item_facts(&work), "4.2 MB · In its Scratch");
    assert_eq!(trash_button(&work), Some(TrashButton::Offered));
    let kept = StorageItem {
        removable: false,
        ..work.clone()
    };
    assert_eq!(trash_button(&kept), Some(TrashButton::Unavailable(IN_USE)));
    let gone = item(StorageItemKind::WorkFolder, false, 0);
    assert_eq!(item_facts(&gone), "Missing");
    assert_eq!(trash_button(&gone), None);
}

#[test]
fn a_batch_lists_its_paths_and_adds_up_their_size() {
    let first = item(StorageItemKind::ClaudeCode, true, 1_000);
    let second = StorageItem {
        path: PathBuf::from("/scratch/a"),
        ..item(StorageItemKind::Scratch { attachments: 0 }, true, 1_100)
    };
    let batch = Batch::of(&[&first, &second]);

    assert_eq!(batch.paths.len(), 2);
    assert_eq!(batch.summary(), "2 items, 2.1 KB");
    assert!(Batch::of(&[]).is_empty());
}

#[test]
fn the_trash_says_how_much_it_took_or_nothing_when_nothing_went() {
    let report = report(0);
    let outcome = TrashOutcome {
        trashed: vec![PathBuf::from("/a")],
        freed: 78_000_000,
        refused: Vec::new(),
        report,
    };

    assert_eq!(
        trashed_message(&outcome).as_deref(),
        Some("Moved 1 item (78 MB) to the trash.")
    );
    let nothing = TrashOutcome {
        trashed: Vec::new(),
        ..outcome
    };
    assert_eq!(trashed_message(&nothing), None);
}

#[test]
fn a_kept_item_says_why_it_stays_and_a_missing_one_has_no_button() {
    let created = StorageItemKind::Output {
        change: OutputChange::Created,
        in_scratch: false,
    };
    let kept = |kind| StorageItem {
        removable: false,
        ..item(kind, true, 10)
    };

    assert_eq!(
        trash_button(&item(created, true, 10)),
        Some(TrashButton::Offered)
    );
    assert_eq!(
        trash_button(&kept(StorageItemKind::Scratch { attachments: 0 })),
        Some(TrashButton::Unavailable(IN_USE))
    );
    assert_eq!(
        trash_button(&kept(StorageItemKind::ClaudeCode)),
        Some(TrashButton::Unavailable(IN_USE))
    );
    assert_eq!(
        trash_button(&kept(created)),
        Some(TrashButton::Unavailable(OUTSIDE))
    );
    assert_eq!(trash_button(&item(created, false, 0)), None);
}

#[test]
fn the_hidden_line_shows_only_where_the_list_would_show_those_deleted_tasks() {
    let _serial = ensemblr_lang::serial();
    let every = Listing::default();
    let deleted = Listing {
        shown: Shown::Deleted,
        ..every
    };

    assert_eq!(
        hidden_line(&report(41), &every).as_deref(),
        Some("41 deleted Tasks with nothing left on disk are hidden.")
    );
    assert!(hidden_line(&report(1), &deleted).is_some());
    assert_eq!(hidden_line(&report(0), &every), None);
    let live = Listing {
        shown: Shown::Live,
        ..every
    };
    assert_eq!(hidden_line(&report(41), &live), None);
    let in_project = Listing {
        project: ProjectFilter::Project(project(1)),
        ..every
    };
    assert_eq!(hidden_line(&report(41), &in_project), None);
}

#[test]
fn the_hidden_line_is_worded_in_the_language_on_screen() {
    let _serial = ensemblr_lang::serial();
    ensemblr_lang::set(Language::German);
    let every = Listing::default();

    assert_eq!(
        hidden_line(&report(1), &every).as_deref(),
        Some("1 gelöschte Aufgabe ohne Dateien auf der Festplatte ist ausgeblendet.")
    );
    assert_eq!(
        hidden_line(&report(41), &every).as_deref(),
        Some("41 gelöschte Aufgaben ohne Dateien auf der Festplatte sind ausgeblendet.")
    );
}

#[test]
fn removing_from_the_server_asks_with_the_title_and_the_server() {
    let (title, text) =
        remove_from_server_question(&task(2, 0, 2, Some(30), None), "https://s.example");
    assert_eq!(title, "Remove \"Task 2\" from the server?");
    assert!(text.starts_with(
        "Its history, files and Published copies are deleted from https://s.example for good,"
    ));
    assert!(
        text.contains("every Machine that has it, yours and those of anyone it was shared with,")
    );
    assert!(text.ends_with("This can't be undone."));

    let mut untitled = task(2, 0, 2, Some(30), None);
    untitled.title = Some("  ".to_owned());
    assert_eq!(
        remove_from_server_question(&untitled, "x").0,
        "Remove \"Untitled Task\" from the server?"
    );
}

#[test]
fn only_a_task_the_daemon_marks_offers_removal() {
    let mut deleted = task(2, 0, 2, Some(30), None);
    assert!(!offers_removal(&deleted));
    deleted.removable_from_server = true;
    assert!(offers_removal(&deleted));
}
