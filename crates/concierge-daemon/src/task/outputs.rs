//! Finding the Outputs of a Task: the files it created or changed
//! (ADR 0014).
//!
//! Inside the Task's Scratch, the daemon lists the files when a turn starts
//! and again when it ends. Every file that appeared or changed in between
//! is an Output, whether a file tool or a shell command wrote it. A file
//! that came and went within the turn isn't one, because it isn't there.
//!
//! Outside the Scratch only Claude Code's file tools are seen. A call to
//! Write, Edit, `MultiEdit` or `NotebookEdit` names its file, and when it
//! succeeds that file is an Output. It was created or changed depending on
//! whether it existed when the daemon read the call. Claude Code asks
//! before a write unless the user's own rules allow it, so that's before
//! the write happens; a call their rules let through at once can be read
//! after it ran, and a new file then counts as changed.
//!
//! Only the Scratch is listed: the Project's directory is shared by every
//! Task in the Project, and Folders can be too large to read on every turn.

use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use concierge_core::{Output, OutputChange};
use serde_json::Value;

use super::attachments;

/// The most files a scan of the Scratch reads. A Scratch holding more is
/// left out, because a partial scan can't tell a new file from one the last
/// scan didn't reach.
const MAX_FILES: usize = 10_000;

/// What the daemon knows of a Task's Outputs while it runs.
#[derive(Debug)]
pub(crate) struct Outputs {
    /// The Task's Scratch, whether it exists yet or not.
    scratch: PathBuf,
    /// File tool calls waiting for their result, by call id: the Output
    /// each makes if it succeeds and its file is outside the Scratch.
    calls: HashMap<String, Output>,
    /// The Scratch as the last scan found it, or `None` before the first.
    baseline: Option<Snapshot>,
}

impl Outputs {
    /// Nothing known yet about the Outputs of the Task whose Scratch is
    /// `scratch`.
    pub(crate) fn new(scratch: PathBuf) -> Self {
        Self {
            scratch,
            calls: HashMap::new(),
            baseline: None,
        }
    }

    /// Notes a tool call Claude asked for. A file tool's Output is known
    /// once its result says it succeeded.
    ///
    /// `working_directory` is the one `claude` runs in, for a path the call
    /// gives relative to it.
    pub(crate) async fn call_started(
        &mut self,
        call: &str,
        tool: &str,
        input: &Value,
        working_directory: &Path,
    ) {
        let Some(path) = file_tool_path(tool, input, working_directory) else {
            return;
        };
        let change = match tokio::fs::try_exists(&path).await {
            Ok(true) => OutputChange::Changed,
            Ok(false) | Err(_) => OutputChange::Created,
        };
        if let Ok(output) = Output::new(path, change) {
            self.calls.insert(call.to_owned(), output);
        }
    }

    /// Notes a tool call's result. Returns the Output a file tool made
    /// outside the Scratch; the next scan reports the ones inside it.
    pub(crate) async fn call_finished(&mut self, call: &str, failed: bool) -> Option<Output> {
        let output = self.calls.remove(call)?;
        if failed {
            return None;
        }
        // Where the file really is decides, so a file written through a
        // symbolic link is recorded at its target.
        let real = tokio::fs::canonicalize(output.path())
            .await
            .unwrap_or_else(|_| output.path().to_owned());
        if real.starts_with(&self.scratch) {
            return None;
        }
        Output::new(real, output.change()).ok()
    }

    /// Reads the Scratch before a turn, unless a scan since the daemon
    /// started already did.
    pub(crate) async fn begin(&mut self) {
        if self.baseline.is_none() {
            self.baseline = Some(scan_off_thread(&self.scratch).await);
        }
    }

    /// Reads the Scratch after a turn. Returns the files in it that
    /// appeared or changed since the last scan, by path.
    ///
    /// File tool calls still waiting belong to the turn that ended; their
    /// results won't come.
    pub(crate) async fn settle(&mut self) -> Vec<Output> {
        self.calls.clear();
        let after = scan_off_thread(&self.scratch).await;
        let outputs = self
            .baseline
            .as_ref()
            .map_or_else(Vec::new, |before| before.changes(&after));
        self.baseline = Some(after);
        outputs
    }
}

/// The file a call to one of Claude Code's file tools writes, or `None`
/// for any other tool. A relative path is taken from `working_directory`.
pub(crate) fn file_tool_path(
    tool: &str,
    input: &Value,
    working_directory: &Path,
) -> Option<PathBuf> {
    let field = match tool {
        "Write" | "Edit" | "MultiEdit" => "file_path",
        "NotebookEdit" => "notebook_path",
        _ => return None,
    };
    let path = Path::new(input.get(field)?.as_str()?);
    if path.as_os_str().is_empty() {
        return None;
    }
    Some(tidy(&working_directory.join(path)))
}

/// `path` without `.` and with each `..` taking out the name before it,
/// the way Claude Code reads it. Nothing touches disk.
fn tidy(path: &Path) -> PathBuf {
    let mut tidy = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                tidy.pop();
            }
            other => tidy.push(other),
        }
    }
    tidy
}

/// The files under a directory, each with what says whether it changed.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Snapshot {
    files: HashMap<PathBuf, Stamp>,
    /// Whether every file was read. A scan stops at [`MAX_FILES`].
    complete: bool,
}

/// What tells a changed file from an untouched one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    length: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    fn of(metadata: &Metadata) -> Self {
        Self {
            length: metadata.len(),
            modified: metadata.modified().ok(),
        }
    }
}

impl Snapshot {
    /// What `after` holds that this snapshot didn't, or held differently.
    /// Files that went away aren't Outputs. When either scan stopped short,
    /// nothing can be told apart, so nothing is reported.
    fn changes(&self, after: &Self) -> Vec<Output> {
        if !self.complete || !after.complete {
            return Vec::new();
        }
        let mut outputs: Vec<Output> = after
            .files
            .iter()
            .filter_map(|(path, stamp)| {
                let change = match self.files.get(path) {
                    None => OutputChange::Created,
                    Some(before) if before != stamp => OutputChange::Changed,
                    Some(_) => return None,
                };
                Output::new(path, change).ok()
            })
            .collect();
        outputs.sort_by(|a, b| a.path().cmp(b.path()));
        outputs
    }
}

async fn scan_off_thread(root: &Path) -> Snapshot {
    let root = root.to_owned();
    tokio::task::spawn_blocking(move || scan(&root))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "couldn't read a Scratch");
            Snapshot::default()
        })
}

/// Whether `path`, at the top of a Scratch, is something the daemon put
/// there rather than something a Task made: Claude Code's configuration,
/// which below Full access the daemon puts there read-only so a sandbox
/// can't write its own (ADR 0018), or the user's Attachments (ADR 0026).
fn is_left_out(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        name == ".claude" || name == ".mcp.json" || name == attachments::DIRECTORY
    })
}

/// Every regular file under `root`, leaving out what [`is_left_out`] names
/// at its top. Symbolic links aren't followed, and a directory that can't
/// be read counts as empty. A `root` that doesn't exist yet is an empty
/// Scratch.
fn scan(root: &Path) -> Snapshot {
    let mut snapshot = Snapshot {
        files: HashMap::new(),
        complete: true,
    };
    let mut directories = vec![root.to_owned()];
    while let Some(directory) = directories.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let path = entry.path();
            // A name that isn't UTF-8 can't be stored or sent to a client.
            if path.to_str().is_none() {
                tracing::debug!(path = %path.display(), "left a file out of the Scratch scan");
                continue;
            }
            if directory == root && is_left_out(&path) {
                continue;
            }
            if metadata.is_dir() {
                directories.push(path);
            } else if metadata.is_file() {
                if snapshot.files.len() >= MAX_FILES {
                    tracing::info!(scratch = %root.display(), "a Scratch holds too many files to scan");
                    snapshot.complete = false;
                    return snapshot;
                }
                snapshot.files.insert(path, Stamp::of(&metadata));
            }
        }
    }
    snapshot
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use concierge_core::{Output, OutputChange};
    use serde_json::json;

    use super::{Outputs, file_tool_path, scan};

    fn output(path: &Path, change: OutputChange) -> Output {
        Output::new(path, change).unwrap()
    }

    /// A Scratch and a Folder beside it, both empty and resolved.
    fn places() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        let (scratch, folder) = (root.join("scratch"), root.join("folder"));
        fs::create_dir(&scratch).unwrap();
        fs::create_dir(&folder).unwrap();
        (directory, scratch, folder)
    }

    #[test]
    fn the_file_tools_name_the_file_they_write() {
        let cwd = Path::new("/home/ada");
        let at = |tool: &str, input| file_tool_path(tool, &input, cwd);

        assert_eq!(
            at("Write", json!({"file_path": "/tmp/a.md", "content": ""})),
            Some(PathBuf::from("/tmp/a.md"))
        );
        assert_eq!(
            at("Edit", json!({"file_path": "notes/../b.md"})),
            Some(PathBuf::from("/home/ada/b.md"))
        );
        assert_eq!(
            at("MultiEdit", json!({"file_path": "./c.md"})),
            Some(PathBuf::from("/home/ada/c.md"))
        );
        assert_eq!(
            at("NotebookEdit", json!({"notebook_path": "/tmp/d.ipynb"})),
            Some(PathBuf::from("/tmp/d.ipynb"))
        );
        assert_eq!(at("Bash", json!({"command": "touch e"})), None);
        assert_eq!(at("Write", json!({"file_path": 3})), None);
        assert_eq!(at("Write", json!({"file_path": ""})), None);
    }

    #[tokio::test]
    async fn a_file_tool_outside_the_scratch_records_whether_it_made_or_changed_the_file() {
        let (_directory, scratch, folder) = places();
        let existing = folder.join("old.md");
        fs::write(&existing, "old").unwrap();
        let mut outputs = Outputs::new(scratch);

        let write = json!({"file_path": folder.join("new.md")});
        outputs.call_started("1", "Write", &write, &folder).await;
        let edit = json!({"file_path": existing});
        outputs.call_started("2", "Edit", &edit, &folder).await;
        fs::write(folder.join("new.md"), "new").unwrap();

        assert_eq!(
            outputs.call_finished("1", false).await,
            Some(output(&folder.join("new.md"), OutputChange::Created))
        );
        assert_eq!(
            outputs.call_finished("2", false).await,
            Some(output(&existing, OutputChange::Changed))
        );
    }

    #[tokio::test]
    async fn a_failed_or_unknown_call_records_nothing() {
        let mut outputs = Outputs::new("/scratch".into());
        let write = json!({"file_path": "/nowhere/a.md"});
        outputs
            .call_started("1", "Write", &write, Path::new("/"))
            .await;

        assert_eq!(outputs.call_finished("1", true).await, None);
        assert_eq!(outputs.call_finished("1", false).await, None);
        assert_eq!(outputs.call_finished("2", false).await, None);
    }

    #[tokio::test]
    async fn the_scratch_scan_finds_what_a_shell_made_or_changed() {
        let (_directory, scratch, _) = places();
        fs::write(scratch.join("kept.txt"), "same").unwrap();
        fs::write(scratch.join("edited.txt"), "before").unwrap();
        fs::write(scratch.join("removed.txt"), "gone soon").unwrap();
        let mut outputs = Outputs::new(scratch.clone());
        outputs.begin().await;

        fs::create_dir(scratch.join("charts")).unwrap();
        fs::write(scratch.join("charts/plot.svg"), "<svg/>").unwrap();
        fs::write(scratch.join("edited.txt"), "after, and longer").unwrap();
        fs::remove_file(scratch.join("removed.txt")).unwrap();
        let found = outputs.settle().await;

        assert_eq!(
            found,
            [
                output(&scratch.join("charts/plot.svg"), OutputChange::Created),
                output(&scratch.join("edited.txt"), OutputChange::Changed),
            ]
        );
        assert_eq!(outputs.settle().await, []);
    }

    #[tokio::test]
    async fn a_file_tool_writing_in_the_scratch_is_left_to_the_scan() {
        let (_directory, scratch, _) = places();
        let mut outputs = Outputs::new(scratch.clone());
        outputs.begin().await;
        // Whether the daemon reads the call before or after the file is
        // written, the scan says it's new.
        fs::write(scratch.join("report.md"), "# Report").unwrap();
        let write = json!({"file_path": scratch.join("report.md")});
        outputs.call_started("1", "Write", &write, &scratch).await;
        let script = json!({"file_path": scratch.join("plot.py")});
        outputs.call_started("2", "Write", &script, &scratch).await;
        fs::write(scratch.join("plot.py"), "print()").unwrap();

        let from_tools = [
            outputs.call_finished("1", false).await,
            outputs.call_finished("2", false).await,
        ];
        fs::remove_file(scratch.join("plot.py")).unwrap();
        let from_scan = outputs.settle().await;

        assert_eq!(from_tools, [None, None]);
        assert_eq!(
            from_scan,
            [output(&scratch.join("report.md"), OutputChange::Created)]
        );
    }

    #[tokio::test]
    async fn a_scratch_that_appears_during_the_turn_counts_as_empty_before() {
        let (_directory, root, _) = places();
        let scratch = root.join("later");
        let mut outputs = Outputs::new(scratch.clone());
        outputs.begin().await;

        fs::create_dir(&scratch).unwrap();
        fs::write(scratch.join("a.txt"), "a").unwrap();

        assert_eq!(
            outputs.settle().await,
            [output(&scratch.join("a.txt"), OutputChange::Created)]
        );
    }

    #[test]
    fn a_scan_doesnt_follow_symbolic_links() {
        let directory = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.txt"), "no").unwrap();
        std::os::unix::fs::symlink(outside.path(), directory.path().join("link")).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("secret.txt"),
            directory.path().join("file-link"),
        )
        .unwrap();

        assert!(scan(directory.path()).files.is_empty());
    }

    #[test]
    fn claude_codes_configuration_at_the_top_of_the_scratch_is_no_output() {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir_all(directory.path().join(".claude")).unwrap();
        fs::write(directory.path().join(".claude/settings.json"), "{}").unwrap();
        fs::write(directory.path().join(".mcp.json"), "{}").unwrap();
        fs::create_dir_all(directory.path().join("site")).unwrap();
        fs::write(directory.path().join("site/.mcp.json"), "{}").unwrap();

        let files: Vec<PathBuf> = scan(directory.path()).files.into_keys().collect();

        assert_eq!(files, [directory.path().join("site/.mcp.json")]);
    }

    #[test]
    fn attachments_at_the_top_of_the_scratch_are_no_outputs() {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir_all(directory.path().join("attachments")).unwrap();
        fs::write(directory.path().join("attachments/receipt.pdf"), "").unwrap();
        fs::create_dir_all(directory.path().join("report/attachments")).unwrap();
        fs::write(directory.path().join("report/attachments/chart.png"), "").unwrap();

        let files: Vec<PathBuf> = scan(directory.path()).files.into_keys().collect();

        assert_eq!(
            files,
            [directory.path().join("report/attachments/chart.png")]
        );
    }

    // APFS refuses a name that isn't UTF-8.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_whose_name_isnt_utf8_is_left_out_of_a_scan() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join(OsStr::from_bytes(b"caf\xe9.txt")), "").unwrap();
        fs::write(directory.path().join("cafe.txt"), "").unwrap();

        let files: Vec<PathBuf> = scan(directory.path()).files.into_keys().collect();

        assert_eq!(files, [directory.path().join("cafe.txt")]);
    }
}
