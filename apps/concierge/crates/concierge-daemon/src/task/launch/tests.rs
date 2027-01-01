//! What a Task's `claude` starts with, from its Task, its Project and the
//! Folders this Machine has.
use std::path::{Path, PathBuf};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, Folder, FolderMode, Grant, Harness, MachineId, Name,
    Project, ProjectId, SessionId, Task, TaskId,
};
use ensemblr_harness::SpawnSettings;
use ensemblr_sandbox::Unavailable;
use uuid::Uuid;

use super::{
    AgentsLaunched, FolderMap, Places, Plan, Surroundings, check_folders, fitted, is_plain_chat,
    layered_settings, plain_chat_settings, private_directories, read_only_here, runs_sandboxed,
    settings, with_connectors,
};
use crate::sync::files::Placed;
use crate::task::sandbox::Sandboxing;

/// Returns a made-up Task's places: a home, a Scratch, Codex and Muse Code
/// state and the Skills folder, with no Project.
fn places() -> Places<'static> {
    Places {
        home: Path::new("/home/ada"),
        scratch: Path::new("/data/scratch/t"),
        project: None,
        codex_state: Some(Path::new("/data/codex/t")),
        muse_state: Some(Path::new("/data/muse/t")),
        skills: Some(Path::new("/data/skills")),
    }
}

fn task_at(level: AccessLevel) -> Task {
    Task::new(
        TaskId::from_uuid(Uuid::from_u128(1)),
        SessionId::from_uuid(Uuid::from_u128(2)),
        Access::new(level),
        ApprovalMode::Ask,
    )
}

fn project() -> Project {
    Project::new(
        ProjectId::from_uuid(Uuid::from_u128(3)),
        Name::new("Taxes").unwrap(),
    )
    .with_folder(Folder::new("/home/ada/Taxes").unwrap())
}

/// The Folders `task` reaches, each where it was attached: a Machine
/// that attached every one of them.
fn everywhere(task: &Task, project: Option<&Project>) -> FolderMap {
    FolderMap::all_here(
        MachineId::from_uuid(Uuid::from_u128(9)),
        task.folders(project).unwrap_or_default(),
    )
}

/// What a `claude` of `task` starts with, in no Project and with every
/// Folder where it was attached.
fn unprojected(task: &Task) -> SpawnSettings {
    settings(
        task,
        None,
        &places(),
        Surroundings::default(),
        &everywhere(task, None),
    )
    .unwrap()
}

fn paths(directories: &[&str]) -> Vec<PathBuf> {
    directories.iter().map(PathBuf::from).collect()
}

#[test]
fn a_chat_runs_where_its_level_says_and_gets_its_scratch_as_a_directory_elsewhere() {
    let cases = [
        (AccessLevel::Sandboxed, "/data/scratch/t", &[][..]),
        (AccessLevel::FolderAccess, "/data/scratch/t", &[]),
        (AccessLevel::HomeAccess, "/home/ada", &["/data/scratch/t"]),
        (AccessLevel::FullAccess, "/home/ada", &["/data/scratch/t"]),
    ];
    for (level, working_directory, additional) in cases {
        let built = unprojected(&task_at(level));

        assert_eq!(
            built.working_directory,
            Path::new(working_directory),
            "{level}"
        );
        assert_eq!(built.additional_directories, paths(additional), "{level}");
        let prompt = built.append_system_prompt.unwrap_or_default();
        assert!(prompt.contains("/data/scratch/t"), "{level}: {prompt}");
    }
}

#[test]
fn a_folder_comes_in_at_the_path_this_machine_has_it_and_an_unmapped_one_is_left_out() {
    let other = MachineId::from_uuid(Uuid::from_u128(8));
    let folder = |path: &str| Folder::new(path).unwrap();
    let task = task_at(AccessLevel::FolderAccess)
        .with_folder(folder("/Users/bob/Taxes"))
        .with_folder(folder("/Users/bob/Bank"));
    let mapped = FolderMap::from_placed(vec![
        Placed {
            attached: folder("/Users/bob/Taxes"),
            attached_on: other,
            here: Some(folder("/home/ada/Taxes")),
        },
        Placed {
            attached: folder("/Users/bob/Bank"),
            attached_on: other,
            here: None,
        },
    ]);

    let built = settings(&task, None, &places(), Surroundings::default(), &mapped).unwrap();

    assert_eq!(built.additional_directories, paths(&["/home/ada/Taxes"]));
}

#[test]
fn only_a_chat_at_full_access_without_grants_is_plain() {
    let plain = task_at(AccessLevel::FullAccess);
    let cowork = plain
        .clone()
        .with_folder(Folder::new("/home/ada/Bank").unwrap());
    let in_project = plain.clone().in_project(project().id());
    let browsing = plain.with_grant(Grant::BrowserControl).unwrap();

    assert!(is_plain_chat(&task_at(AccessLevel::FullAccess)));
    assert!(!is_plain_chat(&task_at(AccessLevel::HomeAccess)));
    assert!(!is_plain_chat(&cowork));
    assert!(!is_plain_chat(&in_project));
    assert!(!is_plain_chat(&browsing));
}

#[test]
fn a_plain_chats_settings_are_the_ones_its_launch_builds() {
    let task = task_at(AccessLevel::FullAccess);
    let client = Some(Path::new("concierge"));
    let surroundings = Surroundings {
        terminal_client: client,
        ..Surroundings::default()
    };

    let planned = plain_chat_settings(
        &task,
        Path::new("/home/ada"),
        places().scratch,
        client,
        places().skills,
        &Plan::default(),
        &AgentsLaunched::default(),
    );

    assert_eq!(
        planned,
        settings(
            &task,
            None,
            &places(),
            surroundings,
            &everywhere(&task, None)
        )
        .ok()
        .map(|settings| with_connectors(settings, &Plan::default(), None))
    );
    let prompt = planned.and_then(|planned| planned.append_system_prompt);
    assert!(
        prompt
            .as_deref()
            .is_some_and(|prompt| prompt.contains("`concierge automation create`")),
        "{prompt:?}"
    );
    assert_eq!(
        plain_chat_settings(
            &task_at(AccessLevel::Sandboxed),
            places().home,
            places().scratch,
            client,
            places().skills,
            &Plan::default(),
            &AgentsLaunched::default(),
        ),
        None
    );
}

#[test]
fn a_task_starts_on_its_model_and_thinking_level_and_stays_a_plain_chat() {
    let task = task_at(AccessLevel::FullAccess)
        .with_model(Some(concierge_core::Model::new("opus").unwrap()))
        .with_thinking_level(Some(concierge_core::ThinkingLevel::Max));
    let bare = task_at(AccessLevel::FullAccess);

    let built = unprojected(&task);
    let default = unprojected(&bare);

    assert_eq!(built.model.as_deref(), Some("opus"));
    assert_eq!(built.effort, Some(concierge_core::ThinkingLevel::Max));
    assert_eq!((default.model, default.effort), (None, None));
    assert!(is_plain_chat(&task));
}

#[test]
fn the_thinking_level_a_claude_gets_is_fitted_to_the_model_the_task_runs_on() {
    use concierge_core::{Model, ThinkingLevel};
    use concierge_protocol::ModelOption;

    let listed = |value: &str, levels: &[ThinkingLevel]| ModelOption {
        value: value.to_owned(),
        display_name: String::new(),
        description: String::new(),
        thinking_levels: Some(levels.to_vec()),
        is_default: false,
        default_level: None,
    };
    let shown = [
        listed("opus", &[ThinkingLevel::Low, ThinkingLevel::High]),
        listed("haiku", &[]),
    ];
    let at = |model: &str| {
        task_at(AccessLevel::FullAccess)
            .with_model(Some(Model::new(model).unwrap()))
            .with_thinking_level(Some(ThinkingLevel::Max))
    };
    let opus = at("opus");
    let haiku = at("haiku");
    let older = at("claude-opus-4-6");

    assert_eq!(
        fitted(unprojected(&opus), &opus, &shown).effort,
        Some(ThinkingLevel::High)
    );
    assert_eq!(fitted(unprojected(&haiku), &haiku, &shown).effort, None);
    assert_eq!(
        fitted(unprojected(&older), &older, &shown).effort,
        Some(ThinkingLevel::Max)
    );
    assert_eq!(
        fitted(unprojected(&opus), &opus, &[]).effort,
        Some(ThinkingLevel::Max)
    );
    assert_eq!(opus.thinking_level(), Some(ThinkingLevel::Max));
}

#[test]
fn at_full_access_what_connectors_leave_out_is_given_inline() {
    let task = task_at(AccessLevel::FullAccess);
    let plan = Plan {
        denied: vec![concierge_core::ConnectorName::new("linear").unwrap()],
        ..Plan::default()
    };
    let bare = unprojected(&task);

    let built = with_connectors(bare.clone(), &plan, None);

    assert_eq!(
        built.settings.as_deref(),
        Some(
            r#"{"deniedMcpServers":[{"serverName":"linear"}],"autoMemoryEnabled":false,"env":{"CLAUDE_CODE_DISABLE_AUTO_MEMORY":"1"}}"#
        )
    );
    let default = with_connectors(bare, &Plan::default(), None);
    let value: serde_json::Value =
        serde_json::from_str(default.settings.as_deref().unwrap()).unwrap();
    assert_eq!(value["autoMemoryEnabled"], false);
    assert_eq!(
        plain_chat_settings(
            &task,
            places().home,
            places().scratch,
            None,
            None,
            &plan,
            &AgentsLaunched::default(),
        )
        .and_then(|planned| planned.settings),
        built.settings
    );
}

#[test]
fn a_plain_chat_starts_with_its_approval_mode_in_its_prompt() {
    let asking = task_at(AccessLevel::FullAccess);
    let auto = asking.clone().with_approval_mode(ApprovalMode::Auto);

    // So a warm spare fits only Chats in the mode it was started for.
    let prompt = |task: &Task| {
        plain_chat_settings(
            task,
            places().home,
            places().scratch,
            None,
            places().skills,
            &Plan::default(),
            &AgentsLaunched::default(),
        )
        .and_then(|settings| settings.append_system_prompt)
        .unwrap_or_default()
    };
    assert!(prompt(&asking).contains("- Approval mode: Ask."));
    assert!(prompt(&auto).contains("- Approval mode: Auto."));
}

#[test]
fn two_plain_chats_differ_only_in_their_scratch() {
    let other = Places {
        scratch: Path::new("/data/scratch/u"),
        ..places()
    };
    let task = task_at(AccessLevel::FullAccess);

    let first = unprojected(&task);
    let second = settings(
        &task,
        None,
        &other,
        Surroundings::default(),
        &everywhere(&task, None),
    )
    .unwrap();

    assert_ne!(first, second);
    assert_eq!(
        first
            .append_system_prompt
            .map(|p| p.replace("/data/scratch/t", "/data/scratch/u")),
        second.append_system_prompt
    );
    assert_eq!(first.working_directory, second.working_directory);
}

#[test]
fn a_cowork_task_gets_its_folders_and_never_runs_in_one() {
    let task =
        task_at(AccessLevel::FolderAccess).with_folder(Folder::new("/home/ada/Bank").unwrap());

    let built = unprojected(&task);

    assert_eq!(built.working_directory, Path::new("/data/scratch/t"));
    assert_eq!(built.additional_directories, paths(&["/home/ada/Bank"]));
}

#[test]
fn a_sandboxed_task_keeps_its_folders_but_gets_no_directory_for_them() {
    let task = task_at(AccessLevel::Sandboxed).with_folder(Folder::new("/home/ada/Bank").unwrap());

    let built = unprojected(&task);

    assert_eq!(built.working_directory, Path::new("/data/scratch/t"));
    assert_eq!(built.additional_directories, Vec::<PathBuf>::new());
}

#[test]
fn a_task_in_a_project_runs_in_its_directory_with_every_folder_and_its_scratch() {
    let project = project();
    let task = task_at(AccessLevel::FullAccess)
        .in_project(project.id())
        .with_folder(Folder::new("/home/ada/Bank").unwrap());
    let places = Places {
        project: Some(Path::new("/data/projects/p")),
        ..places()
    };

    let built = settings(
        &task,
        Some(&project),
        &places,
        Surroundings::default(),
        &everywhere(&task, Some(&project)),
    )
    .unwrap();

    assert_eq!(built.working_directory, Path::new("/data/projects/p"));
    assert_eq!(
        built.additional_directories,
        paths(&["/home/ada/Taxes", "/home/ada/Bank", "/data/scratch/t"])
    );
}

#[test]
fn chrome_starts_with_the_task_only_while_it_holds_browser_control() {
    let plain = task_at(AccessLevel::FolderAccess);
    let granted = plain.with_grant(Grant::BrowserControl).unwrap();

    assert!(!unprojected(&plain).chrome);
    assert!(unprojected(&granted).chrome);
    let revoked = granted.without_grant(Grant::BrowserControl);
    assert!(!unprojected(&revoked).chrome);
}

#[test]
fn a_task_given_someone_elses_project_doesnt_start() {
    let task =
        task_at(AccessLevel::FullAccess).in_project(ProjectId::from_uuid(Uuid::from_u128(9)));
    let places = Places {
        project: Some(Path::new("/data/projects/p")),
        ..places()
    };

    assert!(
        settings(
            &task,
            Some(&project()),
            &places,
            Surroundings::default(),
            &everywhere(&task, Some(&project()))
        )
        .is_err()
    );
}

#[test]
fn a_codex_task_keeps_its_own_state_below_full_access_and_the_users_at_full_access() {
    let cases = [
        (AccessLevel::Sandboxed, Some("/data/codex/t")),
        (AccessLevel::FolderAccess, Some("/data/codex/t")),
        (AccessLevel::HomeAccess, Some("/data/codex/t")),
        (AccessLevel::FullAccess, None),
    ];
    for (level, expected) in cases {
        let codex = task_at(level).with_harness(Harness::Codex);
        let claude = task_at(level);

        let built = |task: &Task| unprojected(task).state_directory;

        assert_eq!(built(&codex), expected.map(PathBuf::from), "{level}");
        assert_eq!(built(&claude), None, "Claude Code at {level}");
    }
}

#[test]
fn a_task_in_a_project_points_claude_codes_auto_memory_at_the_projects_memory() {
    let plan = Plan::default();
    let off = layered_settings(&plan, None);
    assert_eq!(off["autoMemoryEnabled"], false);
    assert_eq!(off["env"]["CLAUDE_CODE_DISABLE_AUTO_MEMORY"], "1");

    let layered = layered_settings(&plan, Some(Path::new("/data/memory/p")));

    assert_eq!(layered["autoMemoryDirectory"], "/data/memory/p");
    let built = with_connectors(
        settings(
            &task_at(AccessLevel::FullAccess),
            None,
            &places(),
            Surroundings::default(),
            &FolderMap::default(),
        )
        .unwrap(),
        &plan,
        Some(Path::new("/data/memory/p")),
    );
    assert!(
        built
            .settings
            .as_deref()
            .is_some_and(|json| json.contains("\"autoMemoryDirectory\":\"/data/memory/p\"")),
        "{built:?}"
    );
}

/// Checks Concierge keeps its single plugin or no plugin until skills are written.
#[test]
fn every_task_gets_concierge_skills_once_they_are_written() {
    let task = task_at(AccessLevel::FolderAccess);
    let built = settings(
        &task,
        None,
        &places(),
        Surroundings::default(),
        &FolderMap::default(),
    )
    .unwrap();
    assert_eq!(built.skills, vec![Path::new("/data/skills").to_owned()]);

    let unwritten = Places {
        skills: None,
        ..places()
    };
    let built = settings(
        &task,
        None,
        &unwritten,
        Surroundings::default(),
        &FolderMap::default(),
    )
    .unwrap();
    assert_eq!(built.skills, Vec::<PathBuf>::new());
}

fn folder(path: &str) -> Folder {
    Folder::new(path).unwrap()
}

#[test]
fn a_read_only_folder_is_named_read_only_at_the_path_this_machine_has_it() {
    let other = MachineId::from_uuid(Uuid::from_u128(8));
    let task = task_at(AccessLevel::FolderAccess)
        .with_folder(folder("/Users/bob/Photos"))
        .with_folder(folder("/Users/bob/Bank"))
        .with_folder_mode(folder("/Users/bob/Photos"), FolderMode::ReadOnly);
    let mapped = FolderMap::from_placed(vec![
        Placed {
            attached: folder("/Users/bob/Photos"),
            attached_on: other,
            here: Some(folder("/home/ada/Photos")),
        },
        Placed {
            attached: folder("/Users/bob/Bank"),
            attached_on: other,
            here: Some(folder("/home/ada/Bank")),
        },
    ]);

    assert_eq!(
        read_only_here(&task, None, &mapped).unwrap(),
        paths(&["/home/ada/Photos"])
    );
    let built = settings(&task, None, &places(), Surroundings::default(), &mapped).unwrap();
    assert_eq!(
        built.additional_directories,
        paths(&["/home/ada/Photos", "/home/ada/Bank"])
    );
    let prompt = built.append_system_prompt.unwrap_or_default();
    assert!(
        prompt.contains("- Read-only Folders: \"/home/ada/Photos\"."),
        "{prompt}"
    );
}

#[test]
fn either_read_only_mark_applies_to_the_fallback_path() {
    let taxes = folder("/home/ada/Taxes");
    let project = project();
    let kept = project
        .clone()
        .with_folder_mode(taxes.clone(), FolderMode::ReadOnly);
    let plain = task_at(AccessLevel::FolderAccess)
        .in_project(project.id())
        .with_folder(taxes.clone());
    let marked = plain
        .clone()
        .with_folder_mode(taxes.clone(), FolderMode::ReadOnly);
    let place = |here: Option<&str>| concierge_store::FolderPlace {
        folder: taxes.clone(),
        attached_on: MachineId::from_uuid(Uuid::from_u128(8)),
        path: here.map(folder),
    };
    let mapped = FolderMap::merged(vec![place(None)], vec![place(Some("/home/bea/Taxes"))]);

    for (task, project) in [(&plain, &kept), (&marked, &project)] {
        assert_eq!(
            read_only_here(task, Some(project), &mapped).unwrap(),
            paths(&["/home/bea/Taxes"])
        );
    }
}

#[test]
fn a_task_can_make_a_project_folder_read_only_but_never_writable() {
    let taxes = folder("/home/ada/Taxes");
    let project = project();
    let marked = task_at(AccessLevel::FullAccess)
        .in_project(project.id())
        .with_folder_mode(taxes.clone(), FolderMode::ReadOnly);
    let kept = project
        .clone()
        .with_folder_mode(taxes.clone(), FolderMode::ReadOnly);
    let widening = task_at(AccessLevel::FullAccess)
        .in_project(kept.id())
        .with_folder_mode(taxes, FolderMode::ReadAndWrite);
    let plain = task_at(AccessLevel::FullAccess).in_project(project.id());

    let read_only = |task: &Task, project: &Project| {
        read_only_here(task, Some(project), &everywhere(task, Some(project))).unwrap()
    };

    assert_eq!(read_only(&marked, &project), paths(&["/home/ada/Taxes"]));
    assert_eq!(read_only(&widening, &kept), paths(&["/home/ada/Taxes"]));
    assert_eq!(read_only(&plain, &project), Vec::<PathBuf>::new());
}

#[test]
fn a_task_at_sandboxed_has_no_read_only_folder_since_it_reaches_none() {
    let task = task_at(AccessLevel::Sandboxed)
        .with_folder(folder("/home/ada/Photos"))
        .with_folder_mode(folder("/home/ada/Photos"), FolderMode::ReadOnly);

    assert_eq!(
        read_only_here(&task, None, &everywhere(&task, None)).unwrap(),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn full_access_runs_in_a_sandbox_only_with_a_read_only_folder() {
    let some = paths(&["/home/ada/Photos"]);

    assert_eq!(
        runs_sandboxed(AccessLevel::FullAccess, &[], None),
        Ok(false)
    );
    assert_eq!(
        runs_sandboxed(AccessLevel::FullAccess, &some, None),
        Ok(true)
    );
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        assert_eq!(runs_sandboxed(level, &[], None), Ok(true), "{level}");
        assert_eq!(runs_sandboxed(level, &some, None), Ok(true), "{level}");
    }
}

#[test]
fn full_access_with_a_read_only_folder_refuses_to_start_without_a_sandbox() {
    let unavailable = Unavailable {
        reason: "bwrap isn't installed".to_owned(),
        fix: "Install bubblewrap.".to_owned(),
    };

    let refused = runs_sandboxed(
        AccessLevel::FullAccess,
        &paths(&["/home/ada/Photos"]),
        Some(&unavailable),
    )
    .unwrap_err();

    assert!(
        refused.contains("read only at Full access needs the sandbox"),
        "{refused}"
    );
    assert!(
        refused.contains("bwrap isn't installed. Install bubblewrap."),
        "{refused}"
    );
    // Without one, Full access starts as it always has.
    assert_eq!(
        runs_sandboxed(AccessLevel::FullAccess, &[], Some(&unavailable)),
        Ok(false)
    );
}

#[test]
fn the_folder_of_the_sandbox_settings_is_private_when_it_lies_outside_dot_config() {
    let sandboxing = Sandboxing {
        sandbox: Err(Unavailable {
            reason: "none".to_owned(),
            fix: "none".to_owned(),
        }),
        settings: Some(PathBuf::from("/home/ada/.dotconfig/concierge/sandbox.json")),
        socket_directory: PathBuf::from("/run/concierge"),
    };

    let private = private_directories(Path::new("/data"), &sandboxing, None);

    assert!(private.contains(&PathBuf::from("/home/ada/.dotconfig/concierge")));
    assert!(private.contains(&PathBuf::from("/data")));
    assert!(private.contains(&PathBuf::from("/run/concierge")));
}

#[test]
fn a_plain_chat_with_a_mark_left_from_a_detached_folder_is_still_plain() {
    let photos = folder("/home/ada/Photos");
    let task = task_at(AccessLevel::FullAccess)
        .with_folder(photos.clone())
        .with_folder_mode(photos.clone(), FolderMode::ReadOnly)
        .without_folder(&photos);

    assert!(is_plain_chat(&task));
    assert_eq!(
        read_only_here(&task, None, &FolderMap::default()).unwrap(),
        Vec::<PathBuf>::new()
    );
}

#[tokio::test]
async fn a_scratch_behind_a_link_is_refused_as_concierges_own_folder_and_not_as_a_folder() {
    let directory = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(directory.path()).unwrap();
    let (moved, scratch) = (root.join("moved"), root.join("scratch"));
    std::fs::create_dir(&moved).unwrap();
    std::os::unix::fs::symlink(&moved, &scratch).unwrap();
    let attached = SpawnSettings {
        additional_directories: vec![scratch.clone()],
        ..SpawnSettings::new(root.clone())
    };

    let own = check_folders(&attached, AccessLevel::FolderAccess, &scratch)
        .await
        .unwrap_err();
    let folder = check_folders(&attached, AccessLevel::FolderAccess, &root)
        .await
        .unwrap_err();

    assert!(own.contains("Concierge's data folder"), "{own}");
    assert!(!own.contains("Detach"), "{own}");
    assert!(folder.starts_with("The Folder "), "{folder}");
}

#[test]
fn native_memory_is_only_enabled_for_claude_with_project_memory() {
    for level in [AccessLevel::Sandboxed, AccessLevel::FullAccess] {
        for harness in Harness::ALL {
            for directory in [None, Some(Path::new("/data/project"))] {
                let task = task_at(level).with_harness(harness);
                let places = Places {
                    project: directory,
                    ..places()
                };
                let built = settings(
                    &task,
                    None,
                    &places,
                    Surroundings::default(),
                    &FolderMap::default(),
                )
                .unwrap();
                assert_eq!(
                    built.native_memory,
                    harness == Harness::ClaudeCode && directory.is_some()
                );
            }
        }
    }
}

#[test]
fn a_muse_task_keeps_its_data_folder_at_every_access_level() {
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let task = task_at(level).with_harness(Harness::Muse);

        let built = settings(
            &task,
            None,
            &places(),
            Surroundings::default(),
            &FolderMap::default(),
        )
        .unwrap();

        assert_eq!(
            built.state_directory.as_deref(),
            Some(Path::new("/data/muse/t"))
        );
    }
}
