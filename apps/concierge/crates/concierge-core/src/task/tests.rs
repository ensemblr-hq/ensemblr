use uuid::Uuid;

use super::{AccessLevelChange, Task, TaskKind, WorkingDirectory, WrongProject};
use crate::Harness;
use crate::approval::ApprovalMode;
use crate::folder::{Folder, FolderMode};
use crate::name::Name;
use crate::project::Project;
use crate::{Access, AccessLevel, Grant};
use crate::{ProjectId, SessionId, TaskId};

const ALL_LEVELS: [AccessLevel; 4] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
    AccessLevel::FullAccess,
];

fn task_at(level: AccessLevel) -> Task {
    Task::new(
        TaskId::from_uuid(Uuid::from_u128(1)),
        SessionId::from_uuid(Uuid::from_u128(2)),
        Access::new(level),
        ApprovalMode::Ask,
    )
}

fn project(n: u128) -> Project {
    Project::new(
        ProjectId::from_uuid(Uuid::from_u128(n)),
        Name::new("Taxes").unwrap(),
    )
}

fn folder(path: &str) -> Folder {
    Folder::new(path).unwrap()
}

fn restart(change: AccessLevelChange) -> super::Restart {
    match change {
        AccessLevelChange::Restart(restart) => restart,
        AccessLevelChange::Unchanged => panic!("expected a restart"),
    }
}

#[test]
fn a_task_with_no_folder_is_a_chat() {
    assert_eq!(
        task_at(AccessLevel::Sandboxed).kind(None),
        Ok(TaskKind::Chat)
    );
}

#[test]
fn a_task_with_a_folder_is_a_cowork_task() {
    let task = task_at(AccessLevel::FolderAccess).with_folder(folder("/home/ada/Taxes"));

    assert_eq!(task.kind(None), Ok(TaskKind::Cowork));
}

#[test]
fn a_task_gets_the_folders_of_its_project_and_becomes_a_cowork_task() {
    let project = project(9).with_folder(folder("/home/ada/Taxes"));
    let task = task_at(AccessLevel::FolderAccess).in_project(project.id());

    assert_eq!(task.kind(Some(&project)), Ok(TaskKind::Cowork));
}

#[test]
fn a_task_in_a_project_without_folders_is_still_a_chat() {
    let project = project(9);
    let task = task_at(AccessLevel::FolderAccess).in_project(project.id());

    assert_eq!(task.kind(Some(&project)), Ok(TaskKind::Chat));
}

#[test]
fn a_task_that_moves_runs_in_its_new_place_and_keeps_its_own_folders() {
    let task = task_at(AccessLevel::FolderAccess)
        .with_folder(folder("/home/ada/Taxes"))
        .moved_to(Some(project(9).id()));

    assert_eq!(
        task.working_directory(),
        WorkingDirectory::Project(project(9).id())
    );
    assert_eq!(task.own_folders(), [folder("/home/ada/Taxes")]);

    let left = task.moved_to(None);
    assert_eq!(left.project(), None);
    assert_eq!(left.working_directory(), WorkingDirectory::Scratch);
}

#[test]
fn detaching_the_last_folder_turns_a_cowork_task_back_into_a_chat() {
    let task = task_at(AccessLevel::FolderAccess)
        .with_folder(folder("/home/ada/Taxes"))
        .without_folder(&folder("/home/ada/Taxes"));

    assert_eq!(task.kind(None), Ok(TaskKind::Chat));
}

#[test]
fn a_task_reaches_its_projects_folders_then_its_own_each_once() {
    let project = project(9)
        .with_folder(folder("/home/ada/Taxes"))
        .with_folder(folder("/home/ada/Receipts"));
    let task = task_at(AccessLevel::FolderAccess)
        .in_project(project.id())
        .with_folder(folder("/home/ada/Bank"))
        .with_folder(folder("/home/ada/Taxes"));

    let folders = task.folders(Some(&project)).unwrap();

    assert_eq!(
        folders,
        [
            &folder("/home/ada/Taxes"),
            &folder("/home/ada/Receipts"),
            &folder("/home/ada/Bank"),
        ]
    );
}

#[test]
fn asking_about_a_task_with_someone_elses_project_is_refused() {
    let task = task_at(AccessLevel::FolderAccess).in_project(project(9).id());

    assert_eq!(
        task.kind(Some(&project(8))),
        Err(WrongProject {
            task: task.id(),
            expected: Some(project(9).id()),
            given: Some(project(8).id()),
        })
    );
    assert!(task.kind(None).is_err());
    assert!(
        task_at(AccessLevel::Sandboxed)
            .kind(Some(&project(9)))
            .is_err()
    );
}

#[test]
fn a_chat_at_sandboxed_or_folder_access_runs_in_its_scratch() {
    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        assert_eq!(
            task_at(level).working_directory(),
            WorkingDirectory::Scratch
        );
    }
}

#[test]
fn a_chat_at_home_or_full_access_runs_in_the_home_directory() {
    for level in [AccessLevel::HomeAccess, AccessLevel::FullAccess] {
        assert_eq!(task_at(level).working_directory(), WorkingDirectory::Home);
    }
}

#[test]
fn a_task_in_a_project_runs_in_the_project_directory_at_every_level() {
    let project = project(9).id();
    for level in ALL_LEVELS {
        assert_eq!(
            task_at(level).in_project(project).working_directory(),
            WorkingDirectory::Project(project),
        );
    }
}

#[test]
fn attaching_a_folder_never_moves_a_task() {
    for level in ALL_LEVELS {
        let chat = task_at(level);
        let cowork = chat.clone().with_folder(folder("/home/ada/Taxes"));

        assert_eq!(
            cowork.working_directory(),
            chat.working_directory(),
            "{level}"
        );
    }
}

#[test]
fn a_task_can_make_a_project_folder_read_only_for_itself() {
    let project = project(9).with_folder(folder("/home/ada/Taxes"));
    let task = task_at(AccessLevel::FolderAccess)
        .in_project(project.id())
        .with_folder_mode(folder("/home/ada/Taxes"), FolderMode::ReadOnly);

    assert_eq!(
        task.folder_mode(&folder("/home/ada/Taxes"), Some(&project)),
        FolderMode::ReadOnly
    );
    assert_eq!(
        project.folder_mode(&folder("/home/ada/Taxes")),
        FolderMode::ReadAndWrite
    );
}

#[test]
fn a_task_cant_make_a_read_only_project_folder_writable() {
    let project = project(9)
        .with_folder(folder("/home/ada/Taxes"))
        .with_folder_mode(folder("/home/ada/Taxes"), FolderMode::ReadOnly);
    let task = task_at(AccessLevel::FolderAccess)
        .in_project(project.id())
        .with_folder_mode(folder("/home/ada/Taxes"), FolderMode::ReadAndWrite);

    assert_eq!(
        task.folder_mode(&folder("/home/ada/Taxes"), Some(&project)),
        FolderMode::ReadOnly
    );
}

#[test]
fn detaching_a_folder_keeps_the_tasks_mark_on_it() {
    let project = project(9).with_folder(folder("/home/ada/Taxes"));
    let task = task_at(AccessLevel::FolderAccess)
        .in_project(project.id())
        .with_folder(folder("/home/ada/Taxes"))
        .with_folder_mode(folder("/home/ada/Taxes"), FolderMode::ReadOnly)
        .without_folder(&folder("/home/ada/Taxes"));

    assert_eq!(
        task.folder_mode(&folder("/home/ada/Taxes"), Some(&project)),
        FolderMode::ReadOnly
    );
}

#[test]
fn detaching_a_folder_the_project_shares_leaves_it_in_reach() {
    let project = project(9).with_folder(folder("/home/ada/Taxes"));
    let task = task_at(AccessLevel::FolderAccess)
        .in_project(project.id())
        .with_folder(folder("/home/ada/Bank"))
        .without_folder(&folder("/home/ada/Taxes"));

    assert_eq!(
        task.folders(Some(&project)).unwrap(),
        [&folder("/home/ada/Taxes"), &folder("/home/ada/Bank")]
    );
}

#[test]
fn keeping_the_same_access_level_restarts_nothing() {
    let task = task_at(AccessLevel::FolderAccess);

    assert_eq!(
        task.change_access_level(AccessLevel::FolderAccess),
        AccessLevelChange::Unchanged
    );
}

#[test]
fn every_access_level_change_is_a_restart_that_resumes_the_same_session() {
    for from in ALL_LEVELS {
        for to in ALL_LEVELS.into_iter().filter(|to| *to != from) {
            let task = task_at(from);
            let restart = restart(task.change_access_level(to));

            assert_eq!(restart.resume(), task.session(), "{from} to {to}");
            assert_eq!(restart.task().access().level(), to);
            assert_eq!(restart.task().id(), task.id());
        }
    }
}

#[test]
fn lowering_the_access_level_reports_the_grants_it_switched_off() {
    let access = Access::new(AccessLevel::FullAccess)
        .with_grant(Grant::ComputerUse)
        .unwrap();
    let task = Task::new(
        TaskId::from_uuid(Uuid::from_u128(1)),
        SessionId::from_uuid(Uuid::from_u128(2)),
        access,
        ApprovalMode::Auto,
    );

    let restart = restart(task.change_access_level(AccessLevel::HomeAccess));

    assert!(restart.switched_off().contains(Grant::ComputerUse));
    assert!(restart.task().access().grants().is_empty());
}

#[test]
fn raising_a_chat_from_folder_to_home_access_moves_it_out_of_its_scratch() {
    let task = task_at(AccessLevel::FolderAccess);

    let restart = restart(task.change_access_level(AccessLevel::HomeAccess));

    assert_eq!(restart.moved_from(), Some(WorkingDirectory::Scratch));
    assert_eq!(restart.task().working_directory(), WorkingDirectory::Home);
}

#[test]
fn raising_a_task_in_a_project_keeps_its_working_directory() {
    let task = task_at(AccessLevel::FolderAccess).in_project(project(9).id());

    let restart = restart(task.change_access_level(AccessLevel::FullAccess));

    assert_eq!(restart.moved_from(), None);
}

#[test]
fn a_grant_switches_on_and_off_on_a_task_that_permits_it() {
    let task = task_at(AccessLevel::FolderAccess);

    let with = task.with_grant(Grant::BrowserControl).unwrap();
    assert!(with.access().grants().contains(Grant::BrowserControl));
    assert_eq!(with.id(), task.id());
    assert_eq!(with.access().level(), AccessLevel::FolderAccess);

    let without = with.without_grant(Grant::BrowserControl);
    assert!(without.access().grants().is_empty());
    assert!(
        task.access().grants().is_empty(),
        "the original is untouched"
    );
}

#[test]
fn a_grant_below_its_floor_is_refused_and_names_the_floor() {
    let task = task_at(AccessLevel::HomeAccess);

    let refused = task.with_grant(Grant::ComputerUse).unwrap_err();

    assert_eq!(refused.grant, Grant::ComputerUse);
    assert_eq!(refused.level, AccessLevel::HomeAccess);
    assert!(refused.to_string().contains("Full access"));
}

#[test]
fn the_approval_mode_changes_without_touching_the_access_level() {
    let task = task_at(AccessLevel::HomeAccess).with_approval_mode(ApprovalMode::Auto);

    assert_eq!(task.approval_mode(), ApprovalMode::Auto);
    assert_eq!(task.access().level(), AccessLevel::HomeAccess);
}

#[test]
fn a_new_task_runs_on_the_default_model_until_one_is_picked() {
    let task = task_at(AccessLevel::FolderAccess);
    let opus = crate::Model::new("opus").unwrap();

    let picked = task.clone().with_model(Some(opus.clone()));

    assert_eq!(task.model(), None);
    assert_eq!(picked.model(), Some(&opus));
    assert_eq!(picked.clone().with_model(None).model(), None);
    assert_eq!(picked.access(), task.access());
}

#[test]
fn a_new_task_thinks_at_claude_codes_default_until_it_has_a_level() {
    let task = task_at(AccessLevel::FullAccess);
    let thorough = task
        .clone()
        .with_thinking_level(Some(crate::ThinkingLevel::Max));

    assert_eq!(task.thinking_level(), None);
    assert_eq!(thorough.thinking_level(), Some(crate::ThinkingLevel::Max));
    assert_eq!(thorough.with_thinking_level(None).thinking_level(), None);
}

#[test]
fn a_collaborator_starts_sandboxed_in_ask_outside_every_project_with_the_same_session() {
    let full = Access::new(AccessLevel::FullAccess)
        .with_grant(Grant::ComputerUse)
        .unwrap();
    let task = Task::new(
        TaskId::from_uuid(Uuid::from_u128(1)),
        SessionId::from_uuid(Uuid::from_u128(2)),
        full,
        ApprovalMode::Auto,
    )
    .in_project(ProjectId::from_uuid(Uuid::from_u128(3)))
    .with_folder(Folder::new("/home/ada/notes").unwrap())
    .with_model(Some(crate::Model::new("opus").unwrap()))
    .with_thinking_level(Some(crate::ThinkingLevel::High))
    .with_harness(Harness::Codex);

    let theirs = task.for_collaborator();

    assert_eq!(theirs.id(), task.id());
    assert_eq!(theirs.session(), task.session());
    assert_eq!(theirs.harness(), Harness::Codex);
    assert_eq!(theirs.own_folders(), task.own_folders());
    assert_eq!(theirs.access(), Access::new(AccessLevel::Sandboxed));
    assert_eq!(theirs.approval_mode(), ApprovalMode::Ask);
    assert_eq!(theirs.project(), None);
    assert_eq!(theirs.model(), None);
    assert_eq!(theirs.thinking_level(), None);
}

#[test]
fn a_task_runs_on_claude_code_until_it_is_given_a_harness() {
    let task = task_at(AccessLevel::Sandboxed);
    let codex = task.clone().with_harness(Harness::Codex);

    assert_eq!(task.harness(), Harness::ClaudeCode);
    assert_eq!(codex.harness(), Harness::Codex);
    assert_eq!(codex.session(), task.session());
}

#[test]
fn a_codex_task_takes_the_thread_codex_started() {
    let task = task_at(AccessLevel::Sandboxed).with_harness(Harness::Codex);
    let thread = SessionId::from_uuid(Uuid::from_u128(77));

    let started = task.clone().with_session(thread);

    assert_eq!(started.session(), thread);
    assert_eq!(started.id(), task.id());
    assert_eq!(started.harness(), Harness::Codex);
}

mod ensemblr_projects {
    use super::{project, task_at};
    use crate::AccessLevel;
    use crate::ensemblr::EnsemblrProject;

    fn linked(id: &str, name: &str) -> EnsemblrProject {
        EnsemblrProject::new(id, name).unwrap()
    }

    #[test]
    fn a_task_reaches_its_projects_links_first_then_its_own_each_once() {
        let taxes =
            project(3).with_ensemblr_projects(vec![linked("web", "Website"), linked("api", "API")]);
        let task = task_at(AccessLevel::Sandboxed)
            .in_project(taxes.id())
            .with_ensemblr_projects(vec![linked("api", "API (old name)"), linked("app", "App")]);
        let ids: Vec<&str> = task
            .ensemblr_projects(Some(&taxes))
            .unwrap()
            .into_iter()
            .map(EnsemblrProject::id)
            .collect();
        assert_eq!(ids, ["web", "api", "app"]);
        assert_eq!(task.own_ensemblr_projects().len(), 2);
    }

    #[test]
    fn a_task_outside_every_project_reaches_only_its_own_links() {
        let task =
            task_at(AccessLevel::Sandboxed).with_ensemblr_projects(vec![linked("app", "App")]);
        assert_eq!(
            task.ensemblr_projects(None).unwrap(),
            [&linked("app", "App")]
        );
        assert!(task.ensemblr_projects(Some(&project(3))).is_err());
    }

    #[test]
    fn a_link_given_twice_is_kept_once_and_an_empty_list_clears_them() {
        let task = task_at(AccessLevel::Sandboxed)
            .with_ensemblr_projects(vec![linked("app", "App"), linked("app", "Other")]);
        assert_eq!(task.own_ensemblr_projects(), [linked("app", "App")]);
        assert_eq!(
            task.with_ensemblr_projects(Vec::new())
                .own_ensemblr_projects(),
            []
        );
    }

    #[test]
    fn a_collaborators_copy_has_no_links() {
        let task =
            task_at(AccessLevel::Sandboxed).with_ensemblr_projects(vec![linked("app", "App")]);
        assert_eq!(task.for_collaborator().own_ensemblr_projects(), []);
    }
}
