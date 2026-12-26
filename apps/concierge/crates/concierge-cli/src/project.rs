//! Projects, Folders and Outputs on the command line.

use std::convert::Infallible;
use std::env;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::str::FromStr;

use clap::Subcommand;
use concierge_client::{Client, FolderPlace, FolderTarget, OutputInfo, ProjectInfo, TaskInfo};
use concierge_core::{AccountChoice, FolderMode, OutputChange, ProjectId};
use ensemblr_base::same_name;

use crate::task_ref::TaskRef;
use crate::{CliError, out, render};

/// What to do with a Project.
#[derive(Debug, Subcommand)]
pub(crate) enum ProjectCommand {
    /// Make a Project.
    Create {
        /// Its name.
        name: String,
        /// A Folder every Task in it gets. Repeat it for more.
        #[arg(long = "folder", value_name = "DIR", value_parser = absolute)]
        folders: Vec<PathBuf>,
        /// Keep one of those Folders Read only for every Task in it. Repeat
        /// it for more. Without it, a Folder is Read and write.
        #[arg(long = "read-only", value_name = "DIR", value_parser = absolute)]
        read_only: Vec<PathBuf>,
    },
    /// Rename a Project. Its Instructions and Memory stay with it.
    Rename {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// Its new name.
        name: String,
    },
    /// Delete a Project. Its Tasks leave it and stay; its Instructions go.
    Delete {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
    },
    /// Attach a Folder to a Project, for every Task in it.
    Attach {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// The Folder.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
        /// Attach it Read only. Without it, it is Read and write.
        #[arg(long)]
        read_only: bool,
    },
    /// Detach a Folder from a Project.
    Detach {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// The Folder.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
    },
    /// Switch one of a Project's Folders to Read only or Read and write, for
    /// every Task in it. A Task can still make it Read only for itself.
    Mode {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// The Folder, as it was attached.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
        /// Which.
        #[arg(value_enum)]
        mode: ModeName,
    },
    /// Open a Project's Instructions in `$VISUAL` or `$EDITOR`.
    Instructions {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// Print where the file is instead of opening it.
        #[arg(long)]
        print: bool,
    },
}

/// A Folder's mode as typed on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum ModeName {
    /// Claude can read the Folder and never change it.
    #[value(name = "read-only")]
    ReadOnly,
    /// Claude can read and change the Folder.
    #[value(name = "read-and-write", alias = "read-write")]
    ReadAndWrite,
}

impl From<ModeName> for FolderMode {
    fn from(name: ModeName) -> Self {
        match name {
            ModeName::ReadOnly => Self::ReadOnly,
            ModeName::ReadAndWrite => Self::ReadAndWrite,
        }
    }
}

/// What to do with a Task's own Folders.
#[derive(Debug, Subcommand)]
pub(crate) enum FolderCommand {
    /// Attach a Folder to a Task. Claude gets it from the next message on.
    Attach {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// The Folder.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
        /// Attach it Read only. Without it, it is Read and write.
        #[arg(long)]
        read_only: bool,
    },
    /// Detach a Folder from a Task.
    Detach {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// The Folder.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
    },
    /// Switch a Folder to Read only or Read and write for one Task: one of
    /// its own, or one of its Project's. A Task can't make a Folder its
    /// Project keeps Read only writable.
    Mode {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// The Folder, as it was attached.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
        /// Which.
        #[arg(value_enum)]
        mode: ModeName,
    },
    /// Say where a Folder is on this Machine, for a Folder that was attached
    /// on another Machine.
    Map {
        /// A Project, by its name, or a Project's or a Task's id or the
        /// start of it, whose Folder it is.
        target: String,
        /// The Folder as it was attached, on the Machine that attached it.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
        /// The directory it is in on this Machine.
        #[arg(value_parser = absolute)]
        path: PathBuf,
    },
    /// Forget where a Folder is on this Machine.
    Forget {
        /// A Project, by its name, or a Project's or a Task's id or the
        /// start of it, whose Folder it is.
        target: String,
        /// The Folder as it was attached.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
    },
}

/// Carries out a Project command.
pub(crate) async fn project(
    client: &Client,
    command: ProjectCommand,
    account: Option<AccountChoice>,
) -> Result<(), CliError> {
    let changed = match command {
        ProjectCommand::Create {
            name,
            folders,
            read_only,
        } => {
            check_among(&read_only, &folders)?;
            client
                .create_project_in(name, folders, read_only, account)
                .await?
        }
        ProjectCommand::Rename { project, name } => {
            let project = project.resolve(client).await?;
            client.rename_project(project, name).await?
        }
        ProjectCommand::Attach {
            project,
            folder,
            read_only,
        } => {
            let project = project.resolve(client).await?;
            client
                .attach_project_folder_as(project, folder, FolderMode::read_only_if(read_only))
                .await?
        }
        ProjectCommand::Mode {
            project,
            folder,
            mode,
        } => set_mode(client, &project, folder, mode).await?,
        ProjectCommand::Detach { project, folder } => {
            let project = project.resolve(client).await?;
            client.detach_project_folder(project, folder).await?
        }
        ProjectCommand::Instructions { project, print } => {
            return instructions(client, &project, print).await;
        }
        ProjectCommand::Delete { project } => {
            let project = project.resolve(client).await?;
            client.delete_project(project).await?;
            return Ok(());
        }
    };
    out(&project_table(&[changed]));
    Ok(())
}

/// Sets `project`'s `folder` to `mode` for all its Tasks, and answers with
/// the Project as it is now: the daemon's answer carries no Project.
async fn set_mode(
    client: &Client,
    project: &ProjectRef,
    folder: PathBuf,
    mode: ModeName,
) -> Result<ProjectInfo, CliError> {
    let project = project.resolve(client).await?;
    client
        .set_folder_mode(FolderTarget::Project { id: project }, folder, mode.into())
        .await?;
    let projects = client.list_projects().await?;
    projects
        .into_iter()
        .find(|listed| listed.id == project)
        .ok_or_else(|| CliError::Usage(format!("there's no Project {project}")))
}

/// Opens `project`'s Instructions in the user's editor, or prints where
/// they are.
async fn instructions(client: &Client, project: &ProjectRef, print: bool) -> Result<(), CliError> {
    let path = client
        .open_instructions(project.resolve(client).await?)
        .await?;
    if print {
        out(&format!("{}\n", path.display()));
        Ok(())
    } else {
        open_in_editor(&path)
    }
}

/// Carries out a Folder command.
pub(crate) async fn folder(client: &Client, command: FolderCommand) -> Result<(), CliError> {
    match command {
        FolderCommand::Attach {
            task,
            folder,
            read_only,
        } => {
            client
                .attach_folder_as(
                    task.resolve(client).await?,
                    folder,
                    FolderMode::read_only_if(read_only),
                )
                .await?;
        }
        FolderCommand::Mode { task, folder, mode } => {
            let id = task.resolve(client).await?;
            client
                .set_folder_mode(FolderTarget::Task { id }, folder, mode.into())
                .await?;
        }
        FolderCommand::Detach { task, folder } => {
            client
                .detach_folder(task.resolve(client).await?, folder)
                .await?;
        }
        FolderCommand::Map {
            target,
            folder,
            path,
        } => {
            let target = folder_target(client, &target).await?;
            client.map_folder(target, folder, Some(path)).await?;
        }
        FolderCommand::Forget { target, folder } => {
            let target = folder_target(client, &target).await?;
            client.map_folder(target, folder, None).await?;
        }
    }
    Ok(())
}

/// Refuses a `--read-only` Folder that isn't one of `folders`: it would
/// say nothing about a Folder the new Project or Task doesn't have.
pub(crate) fn check_among(read_only: &[PathBuf], folders: &[PathBuf]) -> Result<(), CliError> {
    match read_only.iter().find(|path| !folders.contains(path)) {
        Some(path) => Err(CliError::Usage(format!(
            "--read-only {} must also be given as a --folder",
            path.display()
        ))),
        None => Ok(()),
    }
}

/// The Project or Task `target` names, asking the daemon for both.
async fn folder_target(client: &Client, target: &str) -> Result<FolderTarget, CliError> {
    let projects = client.list_projects().await?;
    let tasks = client.list_tasks(true).await?;
    pick_target(target, &projects, &tasks)
}

/// What `target` names: a Project called that, ignoring case, else the one
/// Task whose id starts with it, else the one Project whose id does. An id
/// prefix that starts both a Task's and a Project's id names neither.
///
/// `target` is what was typed, `projects` and `tasks` those to pick from.
/// Returns whose folders are meant.
///
/// # Errors
///
/// None or several match.
fn pick_target(
    target: &str,
    projects: &[ProjectInfo],
    tasks: &[TaskInfo],
) -> Result<FolderTarget, CliError> {
    let target = target.trim();
    let prefix = target.to_ascii_lowercase();
    if let Some(project) = projects.iter().find(|p| p.id.to_string() == prefix) {
        return Ok(FolderTarget::Project { id: project.id });
    }
    let named: Vec<&ProjectInfo> = projects
        .iter()
        .filter(|project| same_name(&project.name, target))
        .collect();
    let by_task: Vec<&TaskInfo> = tasks
        .iter()
        .filter(|task| task.id.to_string().starts_with(&prefix))
        .collect();
    let by_project: Vec<&ProjectInfo> = projects
        .iter()
        .filter(|project| project.id.to_string().starts_with(&prefix))
        .collect();
    let none = || {
        CliError::Usage(format!(
            "no Project is called {target}, and no Task's or Project's id starts with it; \
             `concierge projects` and `concierge tasks` list them"
        ))
    };
    if target.is_empty() {
        return Err(none());
    }
    match (named.as_slice(), by_task.as_slice(), by_project.as_slice()) {
        ([project], _, _) | ([], [], [project]) => Ok(FolderTarget::Project { id: project.id }),
        ([_, ..], _, _) => Err(CliError::Usage(format!(
            "{} Projects are called {target}; use an id",
            named.len()
        ))),
        ([], [_, ..], [_, ..]) => Err(CliError::Usage(format!(
            "{target} starts the id of both {} and {}; type more of it",
            listed(by_task.iter().map(|task| format!("Task {}", task.id))),
            listed(by_project.iter().map(|project| format!(
                "Project {} ({})",
                project.id,
                render::visible(&project.name)
            ))),
        ))),
        ([], [task], _) => Ok(FolderTarget::Task { id: task.id }),
        ([], [_, _, ..], _) => Err(CliError::Usage(format!(
            "{} Tasks' ids start with {target}; type more of it",
            by_task.len()
        ))),
        ([], [], [_, _, ..]) => Err(CliError::Usage(format!(
            "{} Projects' ids start with {target}; type more of it",
            by_project.len()
        ))),
        ([], [], []) => Err(none()),
    }
}

/// `names` joined for a sentence, the first few of them.
fn listed(names: impl Iterator<Item = String>) -> String {
    const SHOWN: usize = 3;
    let all: Vec<String> = names.collect();
    let mut shown = all
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if all.len() > SHOWN {
        let _infallible = write!(shown, " and {} more", all.len() - SHOWN);
    }
    shown
}

/// `path` made absolute from the current directory, which the daemon
/// doesn't share. Clap parses every Folder argument with it.
pub(crate) fn absolute(path: &str) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|error| format!("couldn't make {path} absolute: {error}"))
}

/// Opens `path` in `$VISUAL`, then `$EDITOR`, and waits for the editor to
/// close. With neither set, the desktop's default application opens it,
/// and the command returns as soon as that has started.
fn open_in_editor(path: &Path) -> Result<(), CliError> {
    let editor = ["VISUAL", "EDITOR"]
        .into_iter()
        .filter_map(env::var_os)
        .find(|editor| !editor.is_empty());
    let status = match editor {
        // The editor may carry arguments, such as `code --wait`, so the
        // shell reads it; the path goes in as an argument of its own.
        Some(editor) => {
            let mut script = editor;
            script.push(" \"$1\"");
            Command::new("sh")
                .arg("-c")
                .arg(script)
                .arg("sh")
                .arg(path)
                .status()
        }
        None => Command::new(desktop_opener()).arg(path).status(),
    };
    editor_finished(status, path)
}

const fn desktop_opener() -> &'static str {
    if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    }
}

fn editor_finished(status: io::Result<ExitStatus>, path: &Path) -> Result<(), CliError> {
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(CliError::Usage(format!(
            "the editor exited with {status}; the Instructions are at {}",
            path.display()
        ))),
        Err(error) => Err(CliError::Usage(format!(
            "couldn't start an editor ({error}); set $EDITOR, or open {} yourself",
            path.display()
        ))),
    }
}

/// A Project as the user typed it: its name, its id, or the start of its
/// id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectRef(String);

impl FromStr for ProjectRef {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(text.trim().to_owned()))
    }
}

impl ProjectRef {
    /// The Project this names, among the ones the daemon knows. A whole
    /// id is the start of itself.
    pub(crate) async fn resolve(&self, client: &Client) -> Result<ProjectId, CliError> {
        self.pick(&client.list_projects().await?)
    }

    /// A Project whose name matches, ignoring case, wins over one whose id
    /// starts with what was typed.
    ///
    /// `projects` are those to pick from. Returns the one picked's id.
    ///
    /// # Errors
    ///
    /// Nothing was typed, or none or several match.
    fn pick(&self, projects: &[ProjectInfo]) -> Result<ProjectId, CliError> {
        if self.0.is_empty() {
            return Err(CliError::Usage(
                "name a Project by its name or id".to_owned(),
            ));
        }
        let typed = self.0.to_ascii_lowercase();
        if let Some(project) = projects.iter().find(|p| p.id.to_string() == typed) {
            return Ok(project.id);
        }
        let named: Vec<ProjectId> = projects
            .iter()
            .filter(|project| same_name(&project.name, &self.0))
            .map(|project| project.id)
            .collect();
        let prefix = self.0.to_ascii_lowercase();
        let matching = if named.is_empty() {
            projects
                .iter()
                .map(|project| project.id)
                .filter(|id| id.to_string().starts_with(&prefix))
                .collect()
        } else {
            named
        };
        match matching.as_slice() {
            [id] => Ok(*id),
            [] => Err(CliError::Usage(format!(
                "no Project is called {} or has an id that starts with it; `concierge projects` \
                 lists them",
                self.0
            ))),
            several => Err(CliError::Usage(format!(
                "{} Projects match {}; use the id",
                several.len(),
                self.0
            ))),
        }
    }
}

/// Projects as a table: id and name, then each Folder on a line of its
/// own, saying where it is on this Machine when that isn't where it was
/// attached, and a line for each Conflict copy.
pub(crate) fn project_table(projects: &[ProjectInfo]) -> String {
    if projects.is_empty() {
        return "No Projects yet. Make one with `concierge project create \"…\"`.\n".to_owned();
    }
    let mut table = String::new();
    for project in projects {
        // Writing to a String can't fail.
        let _infallible = writeln!(table, "{}  {}", project.id, render::visible(&project.name));
        for folder in &project.folders {
            let place = project.places.iter().find(|place| place.folder == *folder);
            let mode = if project.read_only.contains(folder) {
                "  (Read only)"
            } else {
                ""
            };
            let _infallible = writeln!(
                table,
                "    {}{mode}{}",
                render::visible(&folder.display().to_string()),
                folder_note(place)
            );
        }
        for copy in &project.conflicts {
            let name = copy.file_name().unwrap_or(copy.as_os_str());
            let _infallible = writeln!(
                table,
                "    Conflict copy: {}",
                render::visible(&name.to_string_lossy())
            );
        }
    }
    table
}

/// What a Folder's line adds: where it is on this Machine when that
/// differs, or that it isn't here (ADR 0076).
fn folder_note(place: Option<&FolderPlace>) -> String {
    match place {
        Some(FolderPlace {
            here: Some(here),
            folder,
            ..
        }) if here != folder => format!("  -> {}", render::visible(&here.display().to_string())),
        Some(FolderPlace {
            here: None,
            attached_on,
            ..
        }) => match attached_on {
            Some(machine) => format!("  (not on this Machine; attached on {machine})"),
            None => "  (not on this Machine)".to_owned(),
        },
        _ => String::new(),
    }
}

/// A Task's Outputs, one file per line, and how many Work files it has
/// besides; or, when `work_files`, its Work files alone.
pub(crate) fn output_list(outputs: &[OutputInfo], work_files: bool) -> String {
    let (shown, others): (Vec<&OutputInfo>, Vec<&OutputInfo>) = outputs
        .iter()
        .partition(|output| output.work_file == work_files);
    let mut lines: Vec<String> = shown
        .iter()
        .map(|output| output_line(&output.path, output.change))
        .collect();
    if lines.is_empty() {
        let none = if work_files {
            "No Work files."
        } else {
            "No Outputs yet."
        };
        lines.push(none.to_owned());
    }
    if !work_files && !others.is_empty() {
        let files = if others.len() == 1 { "file" } else { "files" };
        lines.push(format!(
            "{} Work {files} besides: --work-files lists them.",
            others.len()
        ));
    }
    // Ends the last line too.
    lines.push(String::new());
    lines.join("\n")
}

/// One Output: whether the Task made or changed the file, and where it is.
pub(crate) fn output_line(path: &Path, change: OutputChange) -> String {
    let change = match change {
        OutputChange::Created => "created",
        OutputChange::Changed => "changed",
    };
    format!("{change}  {}", render::visible(&path.display().to_string()))
}

#[cfg(test)]
mod tests;
