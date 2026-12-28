use std::path::{Path, PathBuf};

use concierge_client::{
    AutomationInfo, AutomationSpec, FolderPlace, ProjectInfo, ProjectOutput, TaskInfo, TaskStatus,
    TriggerSpec,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId, OutputChange, TaskId};

use super::*;
use crate::model::projects::tests::{project_id, task, titles};

const HOUR_MS: u64 = 3_600_000;

fn task_id(n: u8) -> TaskId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn archived(task: TaskInfo) -> TaskInfo {
    TaskInfo {
        archived: true,
        ..task
    }
}

fn working(task: TaskInfo) -> TaskInfo {
    TaskInfo {
        status: TaskStatus::Working,
        ..task
    }
}

fn list(tasks: Vec<TaskInfo>) -> TaskList {
    let mut list = TaskList::default();
    list.reset(tasks);
    list
}

fn automation(n: u8, project: Option<u8>) -> AutomationInfo {
    AutomationInfo {
        id: format!("0190f0e2-6c1e-7b1a-9f00-0000000002{n:02}")
            .parse::<AutomationId>()
            .unwrap(),
        slug: format!("automation-{n}"),
        spec: AutomationSpec {
            name: format!("Automation {n}"),
            prompt: "Sort the new receipts".to_owned(),
            project: project.map(project_id),
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::Schedule {
                cron: "0 9 * * *".to_owned(),
            },
            machines: None,
        },
        machine_names: Vec::new(),
        runs_here: true,
        enabled: true,
        armed: true,
        problem: None,
        next_run: None,
        last_run: None,
        webhook: None,
        account: concierge_core::AccountChoice::ThisMachineOnly,
    }
}

#[test]
fn the_tasks_tab_lists_the_projects_tasks_most_recently_active_first() {
    let tasks = list(vec![
        task(1, Some(1), 10),
        task(2, Some(1), 30),
        task(3, None, 40),
        task(4, Some(2), 50),
        archived(task(5, Some(1), 60)),
    ]);

    let shown = project_tasks(&tasks, project_id(1), false);
    assert_eq!(titles(&shown), ["Task 2", "Task 1"]);
    let with_archived = project_tasks(&tasks, project_id(1), true);
    assert_eq!(titles(&with_archived), ["Task 5", "Task 2", "Task 1"]);
    assert_eq!(archived_count(&tasks, project_id(1)), 1);
    assert_eq!(archived_count(&tasks, project_id(2)), 0);
}

#[test]
fn only_the_projects_own_automations_are_listed() {
    let mut automations = AutomationList::default();
    automations.reset(vec![
        automation(1, Some(1)),
        automation(2, None),
        automation(3, Some(2)),
        automation(4, Some(1)),
    ]);

    let names: Vec<&str> = project_automations(&automations, project_id(1))
        .iter()
        .map(|info| info.spec.name.as_str())
        .collect();
    assert_eq!(names, ["Automation 1", "Automation 4"]);
}

#[test]
fn the_summary_counts_in_words() {
    assert_eq!(summary(0, 1, 2), "No Folders, 1 Task, 2 Automations");
    assert_eq!(summary(3, 0, 1), "3 Folders, no Tasks, 1 Automation");
    assert_eq!(summary(0, 0, 0), "No Folders, no Tasks, no Automations");
}

#[test]
fn an_output_names_its_task_and_when_it_changed() {
    let tasks = list(vec![task(1, Some(1), 10)]);
    let now = 10 * HOUR_MS;
    let outputs = [
        ProjectOutput {
            task: task_id(1),
            path: "/home/ada/Taxes/summary.pdf".into(),
            change: OutputChange::Created,
            modified: Some(now - 2 * HOUR_MS),
            elsewhere: None,
        },
        ProjectOutput {
            task: task_id(9),
            path: "/home/ada/Taxes/old.csv".into(),
            change: OutputChange::Changed,
            modified: None,
            elsewhere: None,
        },
    ];

    let rows = output_rows(&outputs, &tasks, now);
    assert_eq!(rows[0].task, Some(task_id(1)));
    assert_eq!(rows[0].task_title, "Task 1");
    assert_eq!(rows[0].changed.as_deref(), Some("2 h ago"));
    // A Task deleted meanwhile has nothing to open.
    assert_eq!(rows[1].task, None);
    assert_eq!(rows[1].task_title, tasks::UNTITLED);
    assert_eq!(rows[1].changed, None);
}

#[test]
fn an_output_only_another_machine_has_names_that_machine() {
    let tasks = list(vec![task(1, Some(1), 10)]);
    let outputs = [ProjectOutput {
        task: task_id(1),
        path: "/Users/bob/Taxes/summary.pdf".into(),
        change: OutputChange::Created,
        modified: None,
        elsewhere: Some("Studio".to_owned()),
    }];

    let rows = output_rows(&outputs, &tasks, 10 * HOUR_MS);

    assert_eq!(rows[0].elsewhere.as_deref(), Some("Studio"));
    assert_eq!(rows[0].changed, None);
}

#[test]
fn memory_files_are_named_for_people() {
    assert_eq!(memory_name(Path::new("/m/MEMORY.md")), "Index");
    assert_eq!(
        memory_name(Path::new("/m/user_prefers-short_answers.md")),
        "User prefers short answers"
    );
    assert_eq!(memory_name(Path::new("/m/notes.txt")), "Notes.txt");
}

/// The Folder attached as `attached`, which this Machine has at `here`.
fn place(attached: &str, here: Option<&str>) -> FolderPlace {
    FolderPlace {
        folder: attached.into(),
        here: here.map(Into::into),
        attached_on: None,
    }
}

/// The Project `Taxes`, with no Folder left but those a test gives it.
fn taxes() -> ProjectInfo {
    crate::model::projects::tests::project(1, "Taxes")
}

#[test]
fn detaching_says_who_loses_the_folder_and_that_its_files_stay() {
    let folder = Path::new("/home/ada/Receipts");
    let idle = task(1, Some(1), 10);
    let busy = working(task(2, Some(1), 20));

    let none = detaching(&taxes(), folder, &[]);
    assert_eq!(none.title, "Detach “Receipts” from “Taxes”?");
    assert_eq!(
        none.description,
        "No Task in the Project has it yet, and new ones won't get it. Nothing is deleted: the \
         folder and its files stay where they are."
    );

    let two = detaching(&taxes(), folder, &[&idle, &busy]);
    assert_eq!(
        two.description,
        "The Project's 2 Tasks lose access to it. One of them is working now and stops at \
         once. Nothing is deleted: the folder and its files stay where they are."
    );

    let one = detaching(&taxes(), folder, &[&busy]);
    assert!(
        one.description
            .starts_with("The Project's Task loses access to it. It's working now"),
        "{}",
        one.description
    );
}

#[test]
fn detaching_counts_only_the_tasks_that_lose_the_folder() {
    let folder = Path::new("/home/ada/Receipts");
    let loses = working(task(1, Some(1), 10));
    let attached_it_too = TaskInfo {
        folders: vec![folder.to_path_buf()],
        ..working(task(2, Some(1), 20))
    };
    let sandboxed = TaskInfo {
        access: AccessLevel::Sandboxed,
        ..working(task(3, Some(1), 30))
    };

    let some = detaching(&taxes(), folder, &[&loses, &attached_it_too, &sandboxed]);
    assert_eq!(
        some.description,
        "One of the Project's Tasks loses access to it. It's working now and stops at once. \
         Nothing is deleted: the folder and its files stay where they are."
    );

    let nobody = detaching(&taxes(), folder, &[&attached_it_too, &sandboxed]);
    assert_eq!(
        nobody.description,
        "No Task in the Project loses access to it. Nothing is deleted: the folder and its \
         files stay where they are."
    );
}

#[test]
fn detaching_counts_a_task_that_keeps_the_folder_with_less() {
    let folder = Path::new("/home/ada/Receipts/2026");
    let read_only_above = TaskInfo {
        folders: vec![PathBuf::from("/home/ada/Receipts")],
        read_only: vec![PathBuf::from("/home/ada/Receipts")],
        ..task(1, Some(1), 10)
    };
    let writes_above = TaskInfo {
        folders: vec![PathBuf::from("/home/ada/Receipts")],
        ..task(2, Some(1), 20)
    };

    let words = detaching(&taxes(), folder, &[&read_only_above, &writes_above]);

    assert!(
        words
            .description
            .starts_with("One of the Project's Tasks loses access to it."),
        "{}",
        words.description
    );
}

/// What the question says about one Task that attached `kept` itself, when
/// its Project detaches `gone`. Each Folder is given as attached and as this
/// Machine has it.
fn question(gone: (&str, Option<&str>), kept: (&str, &str)) -> String {
    let project = ProjectInfo {
        folders: vec![gone.0.into()],
        places: vec![place(gone.0, gone.1)],
        ..taxes()
    };
    let holder = TaskInfo {
        folders: vec![kept.0.into()],
        places: vec![place(gone.0, gone.1), place(kept.0, Some(kept.1))],
        ..task(1, Some(1), 10)
    };
    detaching(&project, Path::new(gone.0), &[&holder]).description
}

#[test]
fn detaching_judges_the_folders_by_where_this_machine_has_them() {
    let loses = "The Project's Task loses access to it.";
    let nobody = "No Task in the Project loses access to it.";
    let nested_apart = question(
        ("/home/ada/Photos/Camera", Some("/media/camera")),
        ("/home/ada/Photos", "/srv/pictures"),
    );
    assert!(nested_apart.starts_with(loses), "{nested_apart}");

    let apart_nested = question(
        ("/home/ada/Camera", Some("/srv/pictures/camera")),
        ("/home/ada/Photos", "/srv/pictures"),
    );
    assert!(apart_nested.starts_with(nobody), "{apart_nested}");

    let not_here = question(
        ("/home/ada/Camera", None),
        ("/home/ada/Photos", "/srv/pictures"),
    );
    assert!(not_here.starts_with(nobody), "{not_here}");
}
