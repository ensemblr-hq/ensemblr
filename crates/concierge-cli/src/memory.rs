//! `concierge memory`: a Project's Memory on the command line, the files
//! every Task in it reads and adds to, whichever Harness it runs on
//! (ADR 0090).

use std::borrow::Cow;
use std::fmt::Write as _;
use std::io::{self, IsTerminal as _, Read as _};
use std::path::PathBuf;

use clap::Subcommand;
use concierge_client::{Client, MemoryFile, ProjectMemory};

use crate::project::ProjectRef;
use crate::render::{ago, now_millis, visible};
use crate::{CliError, out};

/// What to do with a Project's Memory.
#[derive(Debug, Subcommand)]
pub(crate) enum MemoryCommand {
    /// List the files of a Project's Memory, the index `MEMORY.md` first,
    /// each with what it is about and when it last changed, and the
    /// directory they are in.
    List {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
    },
    /// Print one file of a Project's Memory.
    Show {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// The file, such as `MEMORY.md` or `tone.md`.
        file: String,
    },
    /// Write one file of a Project's Memory, making it if it isn't there.
    /// The text comes from `--file`, or from stdin when that is left out.
    /// A file is Markdown whose name ends in `.md`; the index `MEMORY.md`
    /// has one line per file, linking to it.
    Write {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// The file, such as `tone.md`.
        file: String,
        /// Read the text from this file instead of stdin.
        #[arg(long = "file", value_name = "PATH")]
        from: Option<PathBuf>,
    },
    /// Delete one file of a Project's Memory, and the lines of the index
    /// that link to it.
    Delete {
        /// The Project: its name, its id, or the start of its id.
        project: ProjectRef,
        /// The file, such as `tone.md`.
        file: String,
    },
}

/// Carries out a Memory command.
pub(crate) async fn memory(client: &Client, command: MemoryCommand) -> Result<(), CliError> {
    match command {
        MemoryCommand::List { project } => {
            let memory = client
                .project_memory(project.resolve(client).await?)
                .await?;
            out(&memory_table(&memory, now_millis()));
        }
        MemoryCommand::Show { project, file } => {
            let text = client
                .read_memory_file(project.resolve(client).await?, file)
                .await?;
            out_file(&text);
        }
        MemoryCommand::Write {
            project,
            file,
            from,
        } => {
            let text = input_text(from.as_deref(), "the file's text")?;
            let project = project.resolve(client).await?;
            client
                .write_memory_file(project, file.as_str(), text)
                .await?;
            eprintln!("Wrote {}.", visible(&file));
        }
        MemoryCommand::Delete { project, file } => {
            let project = project.resolve(client).await?;
            client.delete_memory_file(project, file.as_str()).await?;
            eprintln!("Deleted {}.", visible(&file));
        }
    }
    Ok(())
}

/// Prints a file's text a Task may have written. On a terminal, control
/// characters are written out so the text can't repaint it; piped, the
/// bytes go through untouched, so `show > file` round-trips.
pub(crate) fn out_file(text: &str) {
    out(&for_stdout(text, io::stdout().is_terminal()));
}

/// `text` as `out_file` prints it, given whether stdout is a terminal.
fn for_stdout(text: &str, terminal: bool) -> Cow<'_, str> {
    if terminal {
        Cow::Owned(visible(text))
    } else {
        Cow::Borrowed(text)
    }
}

/// The text in `path`, or on stdin when there is no `path`. Stdin that is
/// a terminal is refused: nobody means to type a file there.
pub(crate) fn input_text(path: Option<&std::path::Path>, what: &str) -> Result<String, CliError> {
    match path {
        Some(path) => std::fs::read_to_string(path)
            .map_err(|error| CliError::App(format!("couldn't read {}: {error}", path.display()))),
        None if io::stdin().is_terminal() => Err(CliError::Usage(format!(
            "give {what} with --file <PATH>, or pipe it to stdin"
        ))),
        None => {
            let mut text = String::new();
            io::stdin()
                .read_to_string(&mut text)
                .map_err(CliError::Stdin)?;
            Ok(text)
        }
    }
}

/// A Memory as text: the directory, then a line per file with its
/// description and how long ago it changed.
pub(crate) fn memory_table(memory: &ProjectMemory, now: u64) -> String {
    let mut table = format!("{}\n", visible(&memory.directory.display().to_string()));
    if memory.files.is_empty() {
        table.push_str("Nothing is remembered in this Project yet.\n");
        return table;
    }
    let width = memory
        .files
        .iter()
        .map(|file| file_name(file).chars().count())
        .max()
        .unwrap_or(0);
    for file in &memory.files {
        let name = file_name(file);
        let padding = width - name.chars().count();
        // Writing to a String can't fail.
        let _infallible = write!(table, "  {name}{:padding$}", "");
        if let Some(modified) = file.modified {
            let _infallible = write!(table, "  {}", ago(now.saturating_sub(modified)));
        }
        if let Some(description) = &file.description {
            let _infallible = write!(table, "  {}", visible(description));
        }
        table.push('\n');
    }
    table
}

fn file_name(file: &MemoryFile) -> String {
    file.path
        .file_name()
        .map_or_else(String::new, |name| visible(&name.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn file(name: &str, description: Option<&str>, modified: Option<u64>) -> MemoryFile {
        MemoryFile {
            path: PathBuf::from("/data/memory").join(name),
            description: description.map(str::to_owned),
            modified,
        }
    }

    #[test]
    fn a_memory_lists_its_directory_then_each_file_with_its_age_and_description() {
        let memory = ProjectMemory {
            directory: PathBuf::from("/data/memory"),
            files: vec![
                file("MEMORY.md", None, Some(0)),
                file("tone.md", Some("How to sound"), Some(0)),
            ],
        };

        let table = memory_table(&memory, 3 * 60 * 60 * 1000);

        assert_eq!(
            table,
            "/data/memory\n  MEMORY.md  3h ago\n  tone.md    3h ago  How to sound\n"
        );
    }

    #[test]
    fn a_file_shown_on_a_terminal_cannot_repaint_it_but_piped_it_is_untouched() {
        let planted = "# Notes\n\t\u{1b}[2J\u{7}done\n";

        assert!(!for_stdout(planted, true).contains('\u{1b}'));
        assert!(for_stdout(planted, true).starts_with("# Notes\n\t"));
        assert_eq!(for_stdout(planted, false), planted);
    }

    #[test]
    fn an_empty_memory_says_nothing_is_remembered() {
        let memory = ProjectMemory {
            directory: PathBuf::from("/data/memory"),
            files: Vec::new(),
        };

        assert!(memory_table(&memory, 0).contains("Nothing is remembered"));
    }

    #[test]
    fn a_file_without_a_known_change_time_shows_no_age() {
        let memory = ProjectMemory {
            directory: PathBuf::from("/m"),
            files: vec![file("a.md", Some("About a"), None)],
        };

        assert_eq!(memory_table(&memory, 0), "/m\n  a.md  About a\n");
    }

    #[test]
    fn a_description_cannot_repaint_the_terminal() {
        let memory = ProjectMemory {
            directory: PathBuf::from("/m"),
            files: vec![file("a.md", Some("\u{1b}[2J"), None)],
        };

        assert!(!memory_table(&memory, 0).contains('\u{1b}'));
    }
}
