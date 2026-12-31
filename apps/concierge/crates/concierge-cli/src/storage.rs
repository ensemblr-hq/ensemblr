//! `concierge storage`: what Concierge and its Tasks keep on disk, deleted
//! Tasks included, and `storage clean`, which moves deleted Tasks' Scratch
//! and Claude Code files, or the orphans, to the trash (ADR 0051).

use std::fmt::Write as _;
use std::io::{self, BufRead as _, IsTerminal as _};

use clap::{Args, Subcommand};
use concierge_client::{
    Client, StorageItem, StorageItemKind, StorageReport, StorageTotals, TaskStorage, TrashOutcome,
    readable_size,
};
use concierge_core::OutputChange;

use crate::render::{ago, now_millis, one_line, visible};
use crate::sign_out::counted;
use crate::{CliError, out};

/// What to do with the files. Without a command, show them.
#[derive(Debug, Subcommand)]
pub(crate) enum StorageCommand {
    /// Move deleted Tasks' Scratch and session files, or the
    /// orphans, to the trash. Files Tasks made in Folders or the home
    /// directory are never part of it: they are yours, so remove them one
    /// by one in Settings.
    Clean(Clean),
}

/// What `storage` shows.
#[derive(Debug, Args)]
pub(crate) struct Show {
    /// List each Task's files too: its Scratch, its Outputs and its
    /// session files.
    #[arg(long)]
    files: bool,
    /// Only deleted Tasks.
    #[arg(long)]
    deleted: bool,
}

/// What `storage clean` moves to the trash.
#[derive(Debug, Args)]
#[command(group(clap::ArgGroup::new("what").required(true).multiple(true)))]
pub(crate) struct Clean {
    /// The Scratch and session files of every deleted Task.
    #[arg(long, group = "what")]
    deleted_tasks: bool,
    /// Scratch folders and Claude Code entries that belong to no Task.
    #[arg(long, group = "what")]
    orphans: bool,
    /// Don't ask first. Needed when stdin isn't a terminal.
    #[arg(long, short)]
    yes: bool,
}

/// Shows what Concierge keeps on disk, or cleans up and shows what went.
pub(crate) async fn storage(
    client: &Client,
    show: Show,
    command: Option<StorageCommand>,
) -> Result<(), CliError> {
    let report = client.storage().await?;
    let Some(StorageCommand::Clean(clean)) = command else {
        out(&overview(&report, &show, now_millis()));
        return Ok(());
    };
    let picked = picked(&report, &clean);
    if picked.is_empty() {
        out("Nothing to clean up.\n");
        return Ok(());
    }
    out(&preview(&picked));
    if !clean.yes && !confirmed(&picked)? {
        out("Nothing was moved.\n");
        return Ok(());
    }
    let paths = picked.iter().map(|item| item.path.clone()).collect();
    let outcome = client.trash_files(paths).await?;
    out(&summary(&outcome));
    Ok(())
}

/// What `clean` takes from `report`.
fn picked<'a>(report: &'a StorageReport, clean: &Clean) -> Vec<&'a StorageItem> {
    let mut picked = Vec::new();
    if clean.deleted_tasks {
        picked.extend(report.deleted_task_cleanup());
    }
    if clean.orphans {
        picked.extend(report.removable_orphans());
    }
    picked
}

/// Asks on the terminal whether to move the `picked` items to the trash.
/// Returns `true` for `y`, `Y` or `yes`, and `false` for anything else.
///
/// # Errors
///
/// Stdin isn't a terminal, or the answer can't be read.
fn confirmed(picked: &[&StorageItem]) -> Result<bool, CliError> {
    if !io::stdin().is_terminal() {
        return Err(CliError::Usage(
            "storage clean asks before it moves anything; pass --yes to skip the question"
                .to_owned(),
        ));
    }
    out(&format!(
        "Move {} to the trash? [y/N] ",
        counted(picked.len(), "item")
    ));
    let mut answer = String::new();
    io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|error| CliError::App(format!("couldn't read the answer: {error}")))?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

/// The files `clean` would move and their total, before it does.
fn preview(picked: &[&StorageItem]) -> String {
    let mut text = String::new();
    for item in picked {
        let _infallible = writeln!(
            text,
            "{:>9}  {}",
            readable_size(item.size),
            visible(&item.path.display().to_string())
        );
    }
    let total = picked.iter().map(|item| item.size).sum();
    let _infallible = writeln!(
        text,
        "{:>9}  in {}",
        readable_size(total),
        counted(picked.len(), "item")
    );
    text
}

/// What moving the files did.
fn summary(outcome: &TrashOutcome) -> String {
    let mut text = format!(
        "Moved {} ({}) to the trash.\n",
        counted(outcome.trashed.len(), "item"),
        readable_size(outcome.freed)
    );
    for refusal in &outcome.refused {
        let _infallible = writeln!(
            text,
            "Kept {}: {}",
            visible(&refusal.path.display().to_string()),
            refusal.reason
        );
    }
    text.push('\n');
    text.push_str(&totals(&outcome.report.totals));
    text
}

/// The text of `report` as `show` asks for it, with ages told at `now`: the
/// totals, the Tasks, the orphans and the speech model.
fn overview(report: &StorageReport, show: &Show, now: u64) -> String {
    let mut text = totals(&report.totals);
    let tasks: Vec<&TaskStorage> = report
        .tasks
        .iter()
        .filter(|task| !show.deleted || task.deleted.is_some())
        .collect();
    text.push('\n');
    if tasks.is_empty() {
        text.push_str("No Tasks keep anything on disk.\n");
    }
    for task in tasks {
        text.push_str(&task_line(task, now));
        if show.files {
            for item in &task.items {
                text.push_str(&item_line(item));
            }
        }
    }
    if let Some(hidden) = hidden_line(report.hidden_deleted_tasks) {
        let _infallible = writeln!(text, "{hidden}");
    }
    if !report.orphans.is_empty() {
        text.push_str("\nOrphans, which belong to no Task:\n");
        for item in &report.orphans {
            text.push_str(&item_line(item));
        }
    }
    if let Some(model) = &report.speech_model {
        let _infallible = writeln!(
            text,
            "\nSpeech model: {} in {}. Dictation downloads it again the next time it's used.",
            readable_size(model.size),
            visible(&model.path.display().to_string())
        );
    }
    let cleanup: u64 = report
        .deleted_task_cleanup()
        .iter()
        .map(|item| item.size)
        .sum();
    if cleanup > 0 {
        let _infallible = writeln!(
            text,
            "\n`concierge storage clean --deleted-tasks` moves {} of deleted Tasks to the trash.",
            readable_size(cleanup)
        );
    }
    text
}

/// The totals, one kind a line, and everything added up.
fn totals(totals: &StorageTotals) -> String {
    let mut text = String::new();
    for (label, bytes) in [
        ("Scratch", totals.scratch),
        ("Attachments", totals.attachments),
        ("Outputs outside Scratch", totals.outputs_elsewhere),
        ("Claude Code sessions", totals.claude_sessions),
        ("Codex sessions", totals.codex_sessions),
        ("Pi sessions", totals.pi_sessions),
        ("Muse Code sessions", totals.muse_sessions),
        ("Speech models", totals.speech_models),
        ("Database", totals.database),
        ("Total", totals.sum()),
    ] {
        let _infallible = writeln!(text, "{label:<24} {:>9}", readable_size(bytes));
    }
    text
}

/// One Task: its id, whether it's deleted and when, its size, its Project
/// and title.
fn task_line(task: &TaskStorage, now: u64) -> String {
    let state = match task.deleted {
        Some(deleted) => format!("deleted {}", ago(now.saturating_sub(deleted))),
        None => format!("active {}", ago(now.saturating_sub(task.last_activity))),
    };
    let title = task
        .title
        .as_deref()
        .map_or_else(|| "(untitled)".to_owned(), one_line);
    let project = task
        .project_name
        .as_deref()
        .map(|name| format!("{}: ", one_line(name)))
        .unwrap_or_default();
    format!(
        "{}  {state:<18}  {:>9}  {project}{title}\n",
        task.id,
        readable_size(task.size)
    )
}

/// One file under a Task or among the orphans.
fn item_line(item: &StorageItem) -> String {
    let what = match item.kind {
        StorageItemKind::Scratch { .. } => "scratch",
        StorageItemKind::Output {
            change: OutputChange::Created,
            ..
        } => "created",
        StorageItemKind::Output {
            change: OutputChange::Changed,
            ..
        } => "changed",
        StorageItemKind::WorkFolder => "work",
        StorageItemKind::ClaudeCode => "claude",
        StorageItemKind::Codex => "codex",
        StorageItemKind::Pi => "pi",
        StorageItemKind::Muse => "muse",
        StorageItemKind::SpeechModel => "model",
    };
    let size = if item.exists {
        readable_size(item.size)
    } else {
        "missing".to_owned()
    };
    format!(
        "    {what:<8} {size:>9}  {}\n",
        visible(&item.path.display().to_string())
    )
}

/// The line under the list of Tasks that says `count` deleted Tasks with
/// nothing left on disk are left out (ADR 0085), or `None` for none.
fn hidden_line(count: u64) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 deleted Task with nothing left on disk is hidden.".to_owned()),
        count => Some(format!(
            "{count} deleted Tasks with nothing left on disk are hidden."
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use clap::{CommandFactory as _, Parser};
    use concierge_client::{
        StorageItem, StorageItemKind, StorageReport, StorageTotals, TaskStorage,
    };
    use concierge_core::{OutputChange, TaskId};

    use super::{Clean, Show, hidden_line, overview, picked, preview};

    #[derive(Parser)]
    struct Line {
        #[command(flatten)]
        clean: Clean,
    }

    /// Parses `clean` with the command's `flags`. Returns the parsed command,
    /// or why the flags don't parse.
    fn parsed(flags: &[&str]) -> Result<Clean, clap::Error> {
        Line::try_parse_from(std::iter::once("clean").chain(flags.iter().copied()))
            .map(|line| line.clean)
    }

    #[test]
    fn clean_needs_a_target_and_yes_is_not_one() {
        for flags in [&[][..], &["--yes"], &["-y"]] {
            let error = parsed(flags).unwrap_err();
            assert_eq!(
                error.kind(),
                clap::error::ErrorKind::MissingRequiredArgument
            );
            let said = error.to_string();
            assert!(said.contains("--deleted-tasks"), "{said}");
            assert!(said.contains("--orphans"), "{said}");
        }
        for target in [
            &["--deleted-tasks"][..],
            &["--orphans"],
            &["--deleted-tasks", "--orphans"],
        ] {
            assert!(!parsed(target).unwrap().yes);
            for yes in ["--yes", "-y"] {
                assert!(parsed(&[target, &[yes]].concat()).unwrap().yes);
            }
        }
        let usage = Line::command().render_usage().to_string();
        assert!(usage.contains("<--deleted-tasks|--orphans>"), "{usage}");
    }

    fn item(path: &str, kind: StorageItemKind, cleanup: bool) -> StorageItem {
        StorageItem {
            path: PathBuf::from(path),
            kind,
            exists: true,
            directory: false,
            size: 2_100,
            removable: true,
            cleanup,
        }
    }

    fn report() -> StorageReport {
        StorageReport {
            totals: StorageTotals {
                scratch: 4_200,
                database: 1_000,
                ..StorageTotals::default()
            },
            tasks: vec![TaskStorage {
                id: "00000000-0000-0000-0000-000000000001"
                    .parse::<TaskId>()
                    .unwrap(),
                title: Some("Taxes".to_owned()),
                project: None,
                project_name: Some("Home".to_owned()),
                created: 0,
                last_activity: 0,
                deleted: Some(3_600_000),
                size: 4_200,
                items: vec![
                    item(
                        "/data/scratch/1",
                        StorageItemKind::Scratch { attachments: 0 },
                        true,
                    ),
                    item(
                        "/home/ada/notes.md",
                        StorageItemKind::Output {
                            change: OutputChange::Changed,
                            in_scratch: false,
                        },
                        false,
                    ),
                ],
                removable_from_server: false,
            }],
            hidden_deleted_tasks: 41,
            orphans: vec![item(
                "/data/scratch/2",
                StorageItemKind::Scratch { attachments: 0 },
                false,
            )],
            speech_model: None,
            sync_server: None,
        }
    }

    #[test]
    fn the_overview_has_the_totals_the_tasks_and_the_orphans() {
        let shown = overview(
            &report(),
            &Show {
                files: true,
                deleted: false,
            },
            7_200_000,
        );

        assert!(
            shown.contains(&format!("{:<24} {:>9}\n", "Scratch", "4.2 KB")),
            "{shown}"
        );
        assert!(
            shown.contains(&format!("{:<24} {:>9}\n", "Total", "5.2 KB")),
            "{shown}"
        );
        assert!(shown.contains("deleted 1h ago"), "{shown}");
        assert!(shown.contains("Home: Taxes"), "{shown}");
        assert!(
            shown.contains("\n41 deleted Tasks with nothing left on disk are hidden.\n"),
            "{shown}"
        );
        assert!(
            shown.contains("    changed     2.1 KB  /home/ada/notes.md\n"),
            "{shown}"
        );
        assert!(
            shown.contains("Orphans, which belong to no Task:\n"),
            "{shown}"
        );
        assert!(
            shown.contains("clean --deleted-tasks` moves 2.1 KB"),
            "{shown}"
        );
    }

    #[test]
    fn cleaning_deleted_tasks_never_takes_an_output_and_shows_the_total_first() {
        let report = report();
        let clean = Clean {
            deleted_tasks: true,
            orphans: true,
            yes: true,
        };

        let picked = picked(&report, &clean);

        let paths: Vec<_> = picked
            .iter()
            .map(|item| item.path.to_str().unwrap())
            .collect();
        assert_eq!(paths, ["/data/scratch/1", "/data/scratch/2"]);
        assert!(preview(&picked).ends_with("   4.2 KB  in 2 items\n"));
    }

    #[test]
    fn one_hidden_task_is_counted_in_the_singular_and_none_says_nothing() {
        assert_eq!(hidden_line(0), None);
        assert_eq!(
            hidden_line(1).as_deref(),
            Some("1 deleted Task with nothing left on disk is hidden.")
        );
    }
}
