//! Parsing `concierge project` and `concierge folder`, and the tables and
//! lists they print.

use std::path::{Path, PathBuf};

use concierge_client::{FolderPlace, FolderTarget, OutputInfo, ProjectInfo};
use concierge_core::{FolderMode, OutputChange};

use super::{
    FolderCommand, ProjectCommand, ProjectRef, check_among, output_list, pick_target, project_table,
};
use crate::CliError;

fn project(id: &str, name: &str) -> ProjectInfo {
    ProjectInfo {
        id: id.parse().unwrap(),
        name: name.to_owned(),
        folders: Vec::new(),
        read_only: Vec::new(),
        places: Vec::new(),
        conflicts: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        ensemblr_projects: Vec::new(),
    }
}

#[test]
fn a_whole_project_id_wins_over_another_projects_name() {
    let id = "0190f0e2-6c1e-7b1a-9f00-000000000001";
    let projects = [
        project(id, "Taxes"),
        project("0290f0e2-6c1e-7b1a-9f00-000000000002", id),
    ];
    assert_eq!(
        id.parse::<ProjectRef>().unwrap().pick(&projects).unwrap(),
        projects[0].id
    );
    assert!(matches!(
        pick_target(id, &projects, &[]),
        Ok(FolderTarget::Project { id: found }) if found == projects[0].id
    ));
}

#[test]
fn a_project_is_named_by_its_name_before_the_start_of_an_id() {
    let projects = [
        project("0190f0e2-6c1e-7b1a-9f00-000000000001", "Taxes"),
        project("0290f0e2-6c1e-7b1a-9f00-000000000002", "0190"),
    ];
    let pick = |typed: &str| typed.parse::<ProjectRef>().unwrap().pick(&projects);

    assert_eq!(pick("taxes").unwrap(), projects[0].id);
    assert_eq!(pick("0190").unwrap(), projects[1].id);
    assert_eq!(pick("0290f0").unwrap(), projects[1].id);
    assert!(pick("Garden").is_err());
    assert!(pick("").is_err());
}

#[test]
fn two_projects_with_one_name_need_the_id() {
    let projects = [
        project("0190f0e2-6c1e-7b1a-9f00-000000000001", "Taxes"),
        project("0290f0e2-6c1e-7b1a-9f00-000000000002", "taxes"),
    ];

    assert!(
        "Taxes"
            .parse::<ProjectRef>()
            .unwrap()
            .pick(&projects)
            .is_err()
    );
}

fn task(id: &str) -> concierge_client::TaskInfo {
    concierge_client::TaskInfo {
        id: id.parse().unwrap(),
        title: None,
        archived: false,
        pinned: None,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        places: Vec::new(),
        access: concierge_core::AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: concierge_core::ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: concierge_client::TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place: 0,
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

#[test]
fn a_folders_owner_is_a_project_by_name_or_a_task_or_project_by_the_start_of_its_id() {
    let projects = [project("0290f0e2-6c1e-7b1a-9f00-000000000002", "Taxes")];
    let tasks = [task("0190f0e2-6c1e-7b1a-9f00-000000000001")];
    let pick = |target: &str| pick_target(target, &projects, &tasks);

    assert_eq!(
        pick("taxes").unwrap(),
        FolderTarget::Project { id: projects[0].id }
    );
    assert_eq!(
        pick("0190f0").unwrap(),
        FolderTarget::Task { id: tasks[0].id }
    );
    assert_eq!(
        pick("0290f0").unwrap(),
        FolderTarget::Project { id: projects[0].id }
    );
    assert!(pick("Garden").is_err());
    assert!(pick("").is_err());
}

#[test]
fn a_folders_owner_that_matches_twice_is_refused() {
    let tasks = [
        task("0190f0e2-6c1e-7b1a-9f00-000000000001"),
        task("0190f0e2-6c1e-7b1a-9f00-000000000002"),
    ];

    assert!(pick_target("0190", &[], &tasks).is_err());
    assert!(pick_target("0190f0e2-6c1e-7b1a-9f00-000000000002", &[], &tasks).is_ok());
}

#[test]
fn an_id_prefix_that_starts_a_task_and_a_project_is_refused_naming_both() {
    let projects = [project("0190f0e2-6c1e-7b1a-9f00-000000000002", "Taxes")];
    let tasks = [task("0190f0e2-6c1e-7b1a-9f00-000000000001")];

    let Err(CliError::Usage(said)) = pick_target("0190", &projects, &tasks) else {
        panic!("a prefix of a Task's and a Project's id must be refused");
    };

    assert!(
        said.contains("Task 0190f0e2-6c1e-7b1a-9f00-000000000001"),
        "{said}"
    );
    assert!(
        said.contains("Project 0190f0e2-6c1e-7b1a-9f00-000000000002 (Taxes)"),
        "{said}"
    );
    // More of the id says which one.
    assert_eq!(
        pick_target("0190f0e2-6c1e-7b1a-9f00-000000000001", &projects, &tasks).unwrap(),
        FolderTarget::Task { id: tasks[0].id }
    );
    // A Project's name still wins over any id prefix.
    assert_eq!(
        pick_target("taxes", &projects, &tasks).unwrap(),
        FolderTarget::Project { id: projects[0].id }
    );
}

#[test]
fn the_project_table_says_where_folders_are_here_and_lists_conflict_copies() {
    let mut taxes = project("0190f0e2-6c1e-7b1a-9f00-000000000001", "Taxes");
    taxes.folders = vec![
        "/home/ada/Taxes".into(),
        "/home/ada/Receipts".into(),
        "/home/ada/Inbox".into(),
    ];
    taxes.places = vec![
        FolderPlace {
            folder: "/home/ada/Taxes".into(),
            here: Some("/Users/ada/Taxes".into()),
            attached_on: Some("desktop".to_owned()),
        },
        FolderPlace {
            folder: "/home/ada/Receipts".into(),
            here: None,
            attached_on: Some("desktop".to_owned()),
        },
        FolderPlace {
            folder: "/home/ada/Inbox".into(),
            here: Some("/home/ada/Inbox".into()),
            attached_on: None,
        },
    ];
    taxes.conflicts = vec!["/home/ada/Taxes/CLAUDE.conflict-laptop.md".into()];

    assert_eq!(
        project_table(&[taxes]),
        "0190f0e2-6c1e-7b1a-9f00-000000000001  Taxes\n    /home/ada/Taxes  -> /Users/ada/Taxes\n    /home/ada/Receipts  (not on this Machine; attached on desktop)\n    /home/ada/Inbox\n    Conflict copy: CLAUDE.conflict-laptop.md\n"
    );
}

#[test]
fn the_project_table_lists_each_folder_under_its_project() {
    let mut taxes = project("0190f0e2-6c1e-7b1a-9f00-000000000001", "Taxes");
    taxes.folders = vec!["/home/ada/Taxes".into(), "/home/ada/Receipts".into()];

    assert_eq!(
        project_table(&[taxes]),
        "0190f0e2-6c1e-7b1a-9f00-000000000001  Taxes\n    /home/ada/Taxes\n    /home/ada/Receipts\n"
    );
    assert!(project_table(&[]).starts_with("No Projects yet."));
}

#[test]
fn outputs_say_whether_the_task_made_or_changed_each_file() {
    let outputs = [
        OutputInfo {
            path: Path::new("/home/ada/notes.md").to_owned(),
            change: OutputChange::Changed,
            work_file: false,
            elsewhere: None,
        },
        OutputInfo {
            path: Path::new("/scratch/report.md").to_owned(),
            change: OutputChange::Created,
            work_file: false,
            elsewhere: None,
        },
    ];

    assert_eq!(
        output_list(&outputs, false),
        "changed  /home/ada/notes.md\ncreated  /scratch/report.md\n"
    );
    assert_eq!(output_list(&[], false), "No Outputs yet.\n");
}

#[test]
fn work_files_are_counted_under_the_outputs_and_listed_on_request() {
    let outputs = [
        OutputInfo {
            path: Path::new("/scratch/report.md").to_owned(),
            change: OutputChange::Created,
            work_file: false,
            elsewhere: None,
        },
        OutputInfo {
            path: Path::new("/scratch/.work/page-1.yml").to_owned(),
            change: OutputChange::Created,
            work_file: true,
            elsewhere: None,
        },
        OutputInfo {
            path: Path::new("/scratch/.work/page-2.yml").to_owned(),
            change: OutputChange::Changed,
            work_file: true,
            elsewhere: None,
        },
    ];

    assert_eq!(
        output_list(&outputs, false),
        "created  /scratch/report.md\n\
         2 Work files besides: --work-files lists them.\n"
    );
    assert_eq!(
        output_list(&outputs, true),
        "created  /scratch/.work/page-1.yml\nchanged  /scratch/.work/page-2.yml\n"
    );
    assert_eq!(output_list(&outputs[..1], true), "No Work files.\n");
}

#[test]
fn the_project_table_marks_read_only_folders() {
    let mut taxes = project("0190f0e2-6c1e-7b1a-9f00-000000000001", "Taxes");
    taxes.folders = vec!["/home/ada/Taxes".into(), "/home/ada/Receipts".into()];
    taxes.read_only = vec!["/home/ada/Receipts".into()];

    assert_eq!(
        project_table(&[taxes]),
        "0190f0e2-6c1e-7b1a-9f00-000000000001  Taxes\n    /home/ada/Taxes\n    /home/ada/Receipts  (Read only)\n"
    );
}

#[test]
fn a_read_only_folder_must_also_be_a_folder() {
    let folders = [PathBuf::from("/a"), PathBuf::from("/b")];

    assert!(check_among(&[PathBuf::from("/b")], &folders).is_ok());
    assert!(check_among(&[], &folders).is_ok());
    let Err(CliError::Usage(said)) = check_among(&[PathBuf::from("/c")], &folders) else {
        panic!("a read-only Folder that isn't attached must be refused");
    };
    assert!(said.contains("/c"), "{said}");
}

#[derive(Debug, clap::Parser)]
struct Wrapper {
    #[command(subcommand)]
    command: ProjectCommand,
}

#[derive(Debug, clap::Parser)]
struct FolderWrapper {
    #[command(subcommand)]
    command: FolderCommand,
}

#[test]
fn project_commands_take_read_only_and_a_mode() {
    use clap::Parser as _;
    let parse = |arguments: &[&str]| {
        Wrapper::try_parse_from(std::iter::once("project").chain(arguments.iter().copied()))
    };

    let Ok(Wrapper {
        command: ProjectCommand::Create { read_only, .. },
    }) = parse(&["create", "Taxes", "--folder", "/a", "--read-only", "/a"])
    else {
        panic!("create --read-only must parse");
    };
    let Ok(Wrapper {
        command: ProjectCommand::Attach {
            read_only: attached,
            ..
        },
    }) = parse(&["attach", "Taxes", "/a", "--read-only"])
    else {
        panic!("attach --read-only must parse");
    };
    let Ok(Wrapper {
        command: ProjectCommand::Mode { mode, .. },
    }) = parse(&["mode", "Taxes", "/a", "read-only"])
    else {
        panic!("mode must parse");
    };

    assert_eq!(read_only, [PathBuf::from("/a")]);
    assert!(attached);
    assert_eq!(FolderMode::from(mode), FolderMode::ReadOnly);
    assert!(parse(&["mode", "Taxes", "/a", "sideways"]).is_err());
}

#[test]
fn folder_commands_take_read_only_and_a_mode() {
    use clap::Parser as _;
    let parse = |arguments: &[&str]| {
        FolderWrapper::try_parse_from(std::iter::once("folder").chain(arguments.iter().copied()))
    };

    let Ok(FolderWrapper {
        command: FolderCommand::Attach { read_only, .. },
    }) = parse(&["attach", "0190", "/a", "--read-only"])
    else {
        panic!("attach --read-only must parse");
    };
    let Ok(FolderWrapper {
        command: FolderCommand::Mode { mode, .. },
    }) = parse(&["mode", "0190", "/a", "read-and-write"])
    else {
        panic!("mode must parse");
    };
    let Ok(FolderWrapper {
        command: FolderCommand::Mode { mode: alias, .. },
    }) = parse(&["mode", "0190", "/a", "read-write"])
    else {
        panic!("read-write must parse as read-and-write");
    };
    let Ok(FolderWrapper {
        command: FolderCommand::Attach {
            read_only: plain, ..
        },
    }) = parse(&["attach", "0190", "/a"])
    else {
        panic!("attach must parse");
    };

    assert!(read_only);
    assert!(!plain);
    assert_eq!(FolderMode::from(mode), FolderMode::ReadAndWrite);
    assert_eq!(alias, mode);
}

#[test]
fn a_project_name_cant_repaint_the_terminal() {
    let table = project_table(&[project(
        "0190f0e2-6c1e-7b1a-9f00-000000000001",
        "Taxes\u{1b}[2J",
    )]);

    assert!(!table.contains('\u{1b}'), "{table:?}");
}

#[test]
fn a_projects_name_matches_in_any_case_outside_ascii() {
    let projects = [project("0190f0e2-6c1e-7b1a-9f00-000000000001", "Ärger")];

    let by_ref = "ärger".parse::<ProjectRef>().unwrap().pick(&projects);
    let by_target = pick_target("ärger", &projects, &[]);

    assert_eq!(by_ref.unwrap(), projects[0].id);
    assert_eq!(
        by_target.unwrap(),
        FolderTarget::Project { id: projects[0].id }
    );
}
