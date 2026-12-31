//! The `claude` settings a Task starts with, and the Folders it reaches
//! and only reads, once its places are known (ADR 0093).

use std::path::{Path, PathBuf};

use concierge_core::{
    AccessLevel, Folder, FolderMode, Grant, Harness, Project, Task, WorkingDirectory,
};
use ensemblr_harness::{PermissionMode, SpawnSettings};

use crate::sync::files::FolderMap;
use crate::task::prompt::{self, Surroundings};

/// The directories a Task's working directory can be, and the Skills it
/// reads beside them.
#[derive(Debug, Clone, Copy)]
pub(super) struct Places<'a> {
    pub(super) home: &'a Path,
    pub(super) scratch: &'a Path,
    /// The Project's directory, for a Task in a Project.
    pub(super) project: Option<&'a Path>,
    /// Where a Codex Task keeps its databases and logs below Full access.
    pub(super) codex_state: Option<&'a Path>,
    /// Where a Muse Code Task keeps its data, session included.
    pub(super) muse_state: Option<&'a Path>,
    /// Concierge Skills, once the daemon has written them (ADR 0090).
    pub(super) skills: Option<&'a Path>,
}

/// What `task`'s `claude` starts with, once its places are known.
///
/// - It runs where [`Task::working_directory`] says.
/// - Every Folder it reaches, its Project's and its own, comes in with
///   `--add-dir` at the path this Machine has it (`mapped`; ADR 0076), and
///   so does its Scratch when it runs somewhere else. A Folder this Machine
///   hasn't mapped is left out. The prompt names those it only reads
///   (ADR 0093).
/// - An appended system prompt says it runs in Concierge, what the Task is
///   and may do, and names the Scratch, so the files Claude makes land
///   where the daemon looks for Outputs. `surroundings` adds the terminal
///   client and the Run.
/// - The daemon decides approval requests, so Claude asks wherever the user's rules
///   leave a decision open, regardless of their default mode.
/// - Claude Code and Codex also ask through their `PreToolUse` hook before a
///   call, so what the user's own rules allow is decided by the Task too. A
///   Codex whose hook can't run doesn't start, as Codex would run the call
///   (ADR 0299).
/// - A Codex Task below Full access keeps its databases and logs in a
///   directory of its own, since its sandbox doesn't show those in Codex's
///   home; at Full access it uses the user's (ADR 0087).
/// - A Muse Code Task keeps its data folder, session included, apart at every
///   level, since its level can change and the session has to stay.
pub(super) fn settings(
    task: &Task,
    project: Option<&Project>,
    places: &Places<'_>,
    surroundings: Surroundings<'_>,
    mapped: &FolderMap,
) -> Result<SpawnSettings, String> {
    let working_directory = working_directory(task, places)?;
    let mut additional_directories: Vec<PathBuf> = reached(task, project, mapped)?
        .into_iter()
        .map(|(_, here)| here.to_owned())
        .collect();
    if working_directory != places.scratch {
        additional_directories.push(places.scratch.to_owned());
    }
    let read_only = read_only_here(task, project, mapped)?;
    let surroundings = Surroundings {
        read_only: &read_only,
        ..surroundings
    };
    Ok(SpawnSettings {
        additional_directories,
        append_system_prompt: Some(prompt::system_prompt(
            task,
            project,
            places.scratch,
            surroundings,
        )),
        native_memory: task.harness() == Harness::ClaudeCode && places.project.is_some(),
        permission_mode: Some(PermissionMode::Default),
        gate_tool_calls: matches!(task.harness(), Harness::ClaudeCode | Harness::Codex),
        gate_fails_closed: task.harness() == Harness::Codex,
        chrome: task
            .access()
            .working_on(task.harness())
            .grants()
            .contains(Grant::BrowserControl),
        model: task.model().map(ToString::to_string),
        effort: task.thinking_level(),
        state_directory: match task.harness() {
            Harness::Codex => places
                .codex_state
                .filter(|_| task.access().level() != AccessLevel::FullAccess),
            Harness::Muse => places.muse_state,
            Harness::ClaudeCode | Harness::Pi => None,
        }
        .map(Path::to_owned),
        skills: places.skills.map(Path::to_owned).into_iter().collect(),
        ..SpawnSettings::new(working_directory)
    })
}

/// Where `task` runs, of `places`: [`Task::working_directory`]. The error
/// is a message for the user.
pub(super) fn working_directory<'a>(task: &Task, places: &Places<'a>) -> Result<&'a Path, String> {
    match task.working_directory() {
        WorkingDirectory::Home => Ok(places.home),
        WorkingDirectory::Scratch => Ok(places.scratch),
        WorkingDirectory::Project(_) => places
            .project
            .ok_or_else(|| "The Task's Project has no directory.".to_owned()),
    }
}

/// The Folders `task`, in `project` if it is in one, reaches, each with
/// the path this Machine has it at. A Task at Sandboxed keeps its Folders
/// but reaches none, and one this Machine hasn't mapped is left out. The
/// error is a message for the user.
pub(super) fn reached<'a>(
    task: &'a Task,
    project: Option<&'a Project>,
    mapped: &'a FolderMap,
) -> Result<Vec<(&'a Folder, &'a Path)>, String> {
    let folders = task.folders(project).map_err(|error| error.to_string())?;
    if !task.access().level().reaches_folders() {
        return Ok(Vec::new());
    }
    Ok(folders
        .into_iter()
        .filter_map(|folder| mapped.here(folder).map(|here| (folder, here)))
        .collect())
}

/// A Folder a Harness is started with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Given {
    /// The Folder as it was attached.
    pub(crate) folder: Folder,
    /// Where this Machine has it.
    pub(crate) here: PathBuf,
    /// Whether the Harness may write to it.
    pub(crate) mode: FolderMode,
}

/// The Folders a Harness starting for `task`, in `project` if it is in one,
/// is given: those [`reached`] with this Machine's `mapped`, each with the
/// Task's mode for it. The error is a message for the user.
pub(super) fn given(
    task: &Task,
    project: Option<&Project>,
    mapped: &FolderMap,
) -> Result<Vec<Given>, String> {
    Ok(reached(task, project, mapped)?
        .into_iter()
        .map(|(folder, here)| Given {
            folder: folder.clone(),
            here: here.to_owned(),
            mode: task.folder_mode(folder, project),
        })
        .collect())
}

/// Where this Machine has the Folders `task` reaches but only reads: those
/// its Project or the Task itself keeps read only, the stricter winning
/// (ADR 0093). The error is a message for the user.
pub(super) fn read_only_here(
    task: &Task,
    project: Option<&Project>,
    mapped: &FolderMap,
) -> Result<Vec<PathBuf>, String> {
    Ok(reached(task, project, mapped)?
        .into_iter()
        .filter(|(folder, _)| task.folder_mode(folder, project).is_read_only())
        .map(|(_, here)| here.to_owned())
        .collect())
}
