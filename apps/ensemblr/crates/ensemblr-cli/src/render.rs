//! How things look in a terminal, as `concierge`'s CLI has it: plain lines
//! with fields two spaces apart, and every string from the daemon made
//! [`visible`].

use std::collections::HashMap;
use std::error::Error;
use std::fmt::Write as _;

use ensemblr_client::{Notice, ProjectInfo, SetupState, WorkState, WorkspaceSummary};
use ensemblr_core::{Lifecycle, ProjectId};

/// `text` with every control character but newline and tab written out as
/// an escape such as `\u{1b}`, so a name or a path can't move the cursor
/// or repaint the terminal.
pub(crate) fn visible(text: &str) -> String {
    text.chars()
        .fold(String::with_capacity(text.len()), |mut shown, character| {
            if is_hidden(character) {
                shown.extend(character.escape_unicode());
            } else {
                shown.push(character);
            }
            shown
        })
}

/// Whether `character` could move the cursor, repaint the terminal or
/// change how the text around it reads: a control character other than a
/// newline or a tab, or an invisible formatting character such as a bidi
/// override.
fn is_hidden(character: char) -> bool {
    (character.is_control() && character != '\n' && character != '\t')
        || matches!(
            character,
            '\u{00AD}'
                | '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

/// An error and its sources, one after the other, made [`visible`].
pub(crate) fn error_chain(error: &dyn Error) -> String {
    let causes = std::iter::successors(error.source(), |&cause| cause.source());
    let text = causes.fold(error.to_string(), |mut text, cause| {
        let cause = cause.to_string();
        // thiserror's `transparent` repeats the inner message.
        if !text.ends_with(&cause) {
            text.push_str(": ");
            text.push_str(&cause);
        }
        text
    });
    visible(&text)
}

/// `bytes` the way a file manager says it: "512 bytes", "2.1 KB", "240 KB",
/// in powers of 1000 (Concierge's `readable_size`).
pub(crate) fn readable_size(bytes: u64) -> String {
    const UNITS: [(u128, &str); 4] = [
        (1_000, "KB"),
        (1_000_000, "MB"),
        (1_000_000_000, "GB"),
        (1_000_000_000_000, "TB"),
    ];
    if bytes < 1_000 {
        return format!("{bytes} bytes");
    }
    let bytes = u128::from(bytes);
    UNITS
        .iter()
        .enumerate()
        .find_map(|(n, &(scale, unit))| {
            // Rounded half up, to tenths under ten and to wholes above.
            let tenths = (bytes * 10 + scale / 2) / scale;
            let whole = (bytes + scale / 2) / scale;
            if tenths < 100 {
                Some(format!("{}.{} {unit}", tenths / 10, tenths % 10))
            } else if whole < 1_000 || n + 1 == UNITS.len() {
                Some(format!("{whole} {unit}"))
            } else {
                None
            }
        })
        .unwrap_or_default()
}

/// One Project's line: id, name and checkout.
pub(crate) fn project_line(project: &ProjectInfo) -> String {
    format!(
        "{}  {}  {}\n",
        project.id,
        visible(project.name.as_str()),
        visible(&project.path.display().to_string())
    )
}

/// Projects as a table, or what to run when there are none.
pub(crate) fn project_table(projects: &[ProjectInfo]) -> String {
    if projects.is_empty() {
        return "No Projects yet. Add one with `ensemblr project add <PATH>`.\n".to_owned();
    }
    projects.iter().map(project_line).collect()
}

/// One Workspace's line: id, Project, name, branch and what it is doing.
/// `projects` names the Projects; one it doesn't know shows its id.
pub(crate) fn workspace_line(
    workspace: &WorkspaceSummary,
    projects: &HashMap<ProjectId, &str>,
) -> String {
    let project = projects
        .get(&workspace.project)
        .map_or_else(|| workspace.project.to_string(), |name| visible(name));
    format!(
        "{}  {project}  {}  {}  {}\n",
        workspace.id,
        visible(workspace.name.as_str()),
        visible(workspace.branch.as_str()),
        status(workspace)
    )
}

/// Workspaces as a table, or what to run when there are none.
pub(crate) fn workspace_table(
    workspaces: &[WorkspaceSummary],
    projects: &[ProjectInfo],
    archived: bool,
) -> String {
    if workspaces.is_empty() {
        return if archived {
            "No archived Workspaces.\n".to_owned()
        } else {
            "No Workspaces yet. Create one with `ensemblr workspace create <PROJECT>`.\n".to_owned()
        };
    }
    let names: HashMap<ProjectId, &str> = projects
        .iter()
        .map(|project| (project.id, project.name.as_str()))
        .collect();
    workspaces
        .iter()
        .map(|workspace| workspace_line(workspace, &names))
        .collect()
}

/// What a Workspace is doing, in a word or two: `ready`, `archived`,
/// `missing`, with its setup script when it runs or failed.
fn status(workspace: &WorkspaceSummary) -> String {
    let mut status = match (workspace.lifecycle, workspace.state) {
        (Lifecycle::Archived, WorkState::Ready) => "archived",
        (_, WorkState::Ready) => "ready",
        (_, WorkState::Creating) => "creating",
        (_, WorkState::Archiving) => "archiving",
        (_, WorkState::Restoring) => "restoring",
        (_, WorkState::Deleting) => "deleting",
        (_, WorkState::Moving) => "moving",
        (_, WorkState::Missing) => "missing",
    }
    .to_owned();
    match workspace.setup {
        SetupState::Running => status.push_str(", setting up"),
        SetupState::Failed { status: Some(code) } => {
            // Writing to a String can't fail.
            let _infallible = write!(status, ", setup failed ({code})");
        }
        SetupState::Failed { status: None } => status.push_str(", setup failed"),
        SetupState::NotConfigured
        | SetupState::NotRun
        | SetupState::Succeeded
        | SetupState::Skipped => {}
    }
    status
}

/// What went differently, one line each, for standard error.
pub(crate) fn notices(notices: &[Notice]) -> String {
    notices.iter().fold(String::new(), |mut text, notice| {
        // Writing to a String can't fail.
        let _infallible = writeln!(text, "note: {}", visible(&notice.to_string()));
        text
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use ensemblr_client::{Notice, ProjectInfo, RefreshSkip, SetupState, WorkState};
    use ensemblr_core::Lifecycle;

    use super::{
        error_chain, notices, project_table, readable_size, visible, workspace_line,
        workspace_table,
    };
    use crate::tests::{project, workspace};

    #[test]
    fn control_characters_in_a_name_are_written_out() {
        assert_eq!(visible("a\u{1b}[2Jb"), "a\\u{1b}[2Jb");
        assert_eq!(visible("tab\tand\nnewline"), "tab\tand\nnewline");
        assert_eq!(visible("\u{202e}evil"), "\\u{202e}evil");
    }

    #[test]
    fn an_error_reads_once_however_many_layers_repeat_it() {
        let error = crate::CliError::Client(ensemblr_client::ClientError::Daemon(
            ensemblr_client::Failure::NoLiveWorkspace,
        ));

        assert_eq!(
            error_chain(&error),
            "the Workspace has no worktree to write settings into"
        );
        let error = crate::CliError::Places(ensemblr_core::paths::PlacesError::Unset {
            variable: "XDG_RUNTIME_DIR",
        });
        assert_eq!(
            error_chain(&error),
            "couldn't work out where the daemon is: XDG_RUNTIME_DIR is not set"
        );
    }

    #[test]
    fn sizes_read_like_a_file_managers() {
        assert_eq!(readable_size(512), "512 bytes");
        assert_eq!(readable_size(2_140), "2.1 KB");
        assert_eq!(readable_size(240_400), "240 KB");
        assert_eq!(readable_size(1_200_000_000), "1.2 GB");
    }

    #[test]
    fn projects_are_lines_of_id_name_and_path_two_spaces_apart() {
        let project = ProjectInfo {
            path: PathBuf::from("/tmp/root/repos/con\u{7}cierge"),
            ..project("0192f2a0-7c1e-7d3a-9b4e-000000000001", "concierge")
        };

        assert_eq!(
            project_table(&[project]),
            "0192f2a0-7c1e-7d3a-9b4e-000000000001  concierge  /tmp/root/repos/con\\u{7}cierge\n"
        );
    }

    #[test]
    fn an_empty_list_names_the_command_that_fills_it() {
        assert!(project_table(&[]).contains("ensemblr project add"));
        assert!(workspace_table(&[], &[], false).contains("ensemblr workspace create"));
        assert_eq!(workspace_table(&[], &[], true), "No archived Workspaces.\n");
    }

    #[test]
    fn a_workspace_line_names_its_project_branch_and_status() {
        let owner = project("0192f2a0-7c1e-7d3a-9b4e-000000000001", "concierge");
        let mut summary = workspace("0192f2a0-7c1e-7d3a-9b4e-0000000000a1", "bach");
        summary.project = owner.id;

        let table = workspace_table(&[summary.clone()], &[owner], false);
        assert_eq!(
            table,
            "0192f2a0-7c1e-7d3a-9b4e-0000000000a1  concierge  bach  me/bach  ready\n"
        );

        summary.lifecycle = Lifecycle::Archived;
        let line = workspace_line(&summary, &HashMap::new());
        assert!(
            line.contains(&format!("  {}  bach", summary.project)),
            "{line}"
        );
        assert!(line.ends_with("  archived\n"), "{line}");

        summary.lifecycle = Lifecycle::Live;
        summary.state = WorkState::Missing;
        summary.setup = SetupState::Failed { status: Some(2) };
        let line = workspace_line(&summary, &HashMap::new());
        assert!(line.ends_with("  missing, setup failed (2)\n"), "{line}");
    }

    #[test]
    fn each_notice_is_a_line_of_its_own() {
        let text = notices(&[
            Notice::SetupSkipped,
            Notice::BaseRefreshSkipped {
                reason: RefreshSkip::Offline,
            },
        ]);

        assert_eq!(text.lines().count(), 2);
        assert!(
            text.lines().all(|line| line.starts_with("note: ")),
            "{text}"
        );
    }
}
