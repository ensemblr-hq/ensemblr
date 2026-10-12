//! Projects, Folders and Outputs on the command line.

use std::convert::Infallible;
use std::env;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::str::FromStr;

use clap::Subcommand;
use concierge_client::{Client, OutputInfo, ProjectInfo};
use concierge_core::{OutputChange, ProjectId};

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
    },
    /// Detach a Folder from a Project.
    Detach {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// The Folder.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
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
    },
    /// Detach a Folder from a Task.
    Detach {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// The Folder.
        #[arg(value_parser = absolute)]
        folder: PathBuf,
    },
}

/// Carries out a Project command.
pub(crate) async fn project(client: &Client, command: ProjectCommand) -> Result<(), CliError> {
    let changed = match command {
        ProjectCommand::Create { name, folders } => client.create_project(name, folders).await?,
        ProjectCommand::Rename { project, name } => {
            let project = project.resolve(client).await?;
            client.rename_project(project, name).await?
        }
        ProjectCommand::Attach { project, folder } => {
            let project = project.resolve(client).await?;
            client.attach_project_folder(project, folder).await?
        }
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
        FolderCommand::Attach { task, folder } => {
            client
                .attach_folder(task.resolve(client).await?, folder)
                .await?;
        }
        FolderCommand::Detach { task, folder } => {
            client
                .detach_folder(task.resolve(client).await?, folder)
                .await?;
        }
    }
    Ok(())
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
    fn pick(&self, projects: &[ProjectInfo]) -> Result<ProjectId, CliError> {
        if self.0.is_empty() {
            return Err(CliError::Usage(
                "name a Project by its name or id".to_owned(),
            ));
        }
        let named: Vec<ProjectId> = projects
            .iter()
            .filter(|project| project.name.eq_ignore_ascii_case(&self.0))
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
/// own.
pub(crate) fn project_table(projects: &[ProjectInfo]) -> String {
    if projects.is_empty() {
        return "No Projects yet. Make one with `concierge project create \"…\"`.\n".to_owned();
    }
    let mut table = String::new();
    for project in projects {
        // Writing to a String can't fail.
        let _infallible = writeln!(table, "{}  {}", project.id, render::visible(&project.name));
        for folder in &project.folders {
            let _infallible = writeln!(
                table,
                "    {}",
                render::visible(&folder.display().to_string())
            );
        }
    }
    table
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
            "{} Work {files} besides, in hidden folders: --work-files lists them.",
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
mod tests {
    use std::path::Path;

    use concierge_client::{OutputInfo, ProjectInfo};
    use concierge_core::OutputChange;

    use super::{ProjectRef, output_list, project_table};

    fn project(id: &str, name: &str) -> ProjectInfo {
        ProjectInfo {
            id: id.parse().unwrap(),
            name: name.to_owned(),
            folders: Vec::new(),
        }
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
            },
            OutputInfo {
                path: Path::new("/scratch/report.md").to_owned(),
                change: OutputChange::Created,
                work_file: false,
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
            },
            OutputInfo {
                path: Path::new("/scratch/.work/page-1.yml").to_owned(),
                change: OutputChange::Created,
                work_file: true,
            },
            OutputInfo {
                path: Path::new("/scratch/.work/page-2.yml").to_owned(),
                change: OutputChange::Changed,
                work_file: true,
            },
        ];

        assert_eq!(
            output_list(&outputs, false),
            "created  /scratch/report.md\n\
             2 Work files besides, in hidden folders: --work-files lists them.\n"
        );
        assert_eq!(
            output_list(&outputs, true),
            "created  /scratch/.work/page-1.yml\nchanged  /scratch/.work/page-2.yml\n"
        );
        assert_eq!(output_list(&outputs[..1], true), "No Work files.\n");
    }

    #[test]
    fn a_project_name_cant_repaint_the_terminal() {
        let table = project_table(&[project(
            "0190f0e2-6c1e-7b1a-9f00-000000000001",
            "Taxes\u{1b}[2J",
        )]);

        assert!(!table.contains('\u{1b}'), "{table:?}");
    }
}
