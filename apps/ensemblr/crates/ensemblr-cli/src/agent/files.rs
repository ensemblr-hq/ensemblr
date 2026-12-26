//! `ensemblr checkpoint|link` (phase 11, Builder C).

use std::path::PathBuf;

use chrono::Utc;
use ensemblr_client::{CheckpointInfo, Client};
use ensemblr_core::checkpoint::TurnId;

use super::CheckpointCommand;
use crate::refs::SessionRef;
use crate::render::visible;
use crate::{CliError, json, out};

/// Runs `command` through `client`. `list` prints the Workspace's checkpoints
/// as a table, or as JSON when asked. `restore` puts a turn's files back as
/// unstaged changes and prints how many, the command that undoes it and, when
/// a branch of the conversation was asked for or made, what came of it.
///
/// # Errors
///
/// An unknown Workspace, a turn id that isn't one, a request the daemon
/// refuses or output that can't be written.
pub(super) async fn checkpoint(
    client: &Client,
    command: CheckpointCommand,
) -> Result<(), CliError> {
    match command {
        CheckpointCommand::List { workspace, json } => {
            let workspace = workspace.resolve(client).await?;
            let checkpoints = client.list_checkpoints(workspace, None).await?;
            if json {
                out(&json::pretty(&checkpoints)?)
            } else {
                out(&checkpoint_table(
                    &checkpoints,
                    Utc::now().timestamp_millis().max(0),
                ))
            }
        }
        CheckpointCommand::Restore {
            workspace,
            turn,
            branch,
        } => {
            let workspace = workspace.resolve(client).await?;
            let turn: TurnId = turn
                .parse()
                .map_err(|_| CliError::Usage(format!("{turn:?} isn't a checkpoint's turn id")))?;
            let restored = client.restore_checkpoint(workspace, turn, branch).await?;
            let branched = match (restored.branched, branch) {
                (Some(branched), _) => format!("Branched the conversation: {}\n", branched.id),
                (None, true) => "The conversation wasn't branched.\n".to_owned(),
                (None, false) => String::new(),
            };
            out(&format!(
                "Restored {} files as unstaged changes. Undo with `ensemblr checkpoint restore {workspace} {}`.\n{branched}",
                restored.files, restored.backup
            ))
        }
    }
}

/// `ensemblr link <session> [DIR…]`: relative directories are taken from
/// where the command runs.
pub(super) async fn link(
    client: &Client,
    session: &SessionRef,
    dirs: Vec<PathBuf>,
) -> Result<(), CliError> {
    let session = session.resolve(client).await?;
    let dirs = dirs
        .into_iter()
        .map(|dir| std::path::absolute(&dir).map_err(|source| CliError::Path { path: dir, source }))
        .collect::<Result<Vec<_>, _>>()?;
    let linked = client.set_linked_directories(session, dirs).await?;
    let mut lines: Vec<String> = linked
        .dirs
        .iter()
        .map(|dir| visible(&dir.display().to_string()))
        .collect();
    if lines.is_empty() {
        lines.push("No linked directories.".to_owned());
    }
    if linked.pending {
        lines.push("A turn is running: they apply on the next send.".to_owned());
    }
    out(&(lines.join("\n") + "\n"))
}

/// One line per checkpoint, newest first: its turn id, its age, how many
/// files a restore changes, and its prompt.
fn checkpoint_table(checkpoints: &[CheckpointInfo], now: i64) -> String {
    if checkpoints.is_empty() {
        return "No checkpoints yet: each turn takes one as it starts.\n".to_owned();
    }
    checkpoints
        .iter()
        .map(|checkpoint| {
            let files = checkpoint
                .files
                .map_or_else(|| "?".to_owned(), |files| files.to_string());
            let prompt = if checkpoint.session.is_none() {
                "(before a restore)".to_owned()
            } else {
                visible(&checkpoint.prompt)
            };
            format!(
                "{}  {:>8}  {files:>4} files  {prompt}\n",
                checkpoint.turn,
                age(now.saturating_sub(checkpoint.at)),
            )
        })
        .collect::<Vec<_>>()
        .concat()
}

/// `elapsed` milliseconds as the largest whole unit, "3m ago".
fn age(elapsed: i64) -> String {
    let seconds = elapsed.max(0) / 1000;
    match seconds {
        0..60 => format!("{seconds}s ago"),
        60..3600 => format!("{}m ago", seconds / 60),
        3600..86_400 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::CheckpointInfo;

    use super::{age, checkpoint_table};

    #[test]
    fn a_checkpoint_shows_its_age_files_and_prompt() {
        let turn = "0190f0e2-6c1e-7b1a-9f00-0000000000d1".parse().unwrap();
        let checkpoints = [
            CheckpointInfo {
                turn,
                session: Some("0190f0e2-6c1e-7b1a-9f00-0000000000c1".parse().unwrap()),
                prompt: "Fix the build".to_owned(),
                at: 1_000,
                files: Some(3),
            },
            CheckpointInfo {
                turn,
                session: None,
                prompt: String::new(),
                at: 1_000,
                files: None,
            },
        ];

        let table = checkpoint_table(&checkpoints, 1_000 + 190_000);

        assert_eq!(
            table,
            format!(
                "{turn}    3m ago     3 files  Fix the build\n{turn}    3m ago     ? files  (before a restore)\n"
            )
        );
        assert_eq!(age(59_999), "59s ago");
        assert_eq!(age(7_200_000), "2h ago");
        assert_eq!(age(-5), "0s ago");
        assert!(checkpoint_table(&[], 0).starts_with("No checkpoints"));
    }
}
