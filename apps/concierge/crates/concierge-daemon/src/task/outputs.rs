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
//! whether it existed when the daemon read the call. Claude Code waits for
//! the daemon at its hook before a write (ADR 0299), so that's before the
//! write happens.
//!
//! Only the Scratch is listed: the Project's directory is shared by every
//! Task in the Project, and Folders can be too large to read on every turn.
//!
//! Files in a hidden folder, or in one a package manager fills, are Work
//! files rather than Outputs (ADR 0057). They are recorded all the same,
//! so the user can still reach them, and [`Roots`] tells them apart each
//! time they are read. A scan counts them apart too, so a `node_modules`
//! too large to list leaves only the Work files out.

use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::io;
use std::ops::ControlFlow;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use concierge_core::{Output, OutputChange, is_work_folder};
use serde_json::Value;

use super::attachments;
use crate::sync::files::is_leftover;

mod roots;

pub(crate) use roots::Roots;

/// The most files outside work folders a scan of the Scratch reads. A
/// Scratch holding more is left out, because a partial scan can't tell a
/// new file from one the last scan didn't reach.
const MAX_FILES: usize = 10_000;

/// The most Work files a scan of the Scratch reads. Past it the scan stops
/// going into work folders and reports none of their files, but still
/// reports the Outputs.
const MAX_WORK_FILES: usize = 1_000;

/// What the daemon knows of a Task's Outputs while it runs.
#[derive(Debug)]
pub(crate) struct Outputs {
    /// The Task's Scratch, whether it exists yet or not.
    scratch: PathBuf,
    /// File tool calls waiting for their result, by call id: the Output
    /// each makes if it succeeds and its file is outside the Scratch, and
    /// where its path led when the call was made ([`leads_to`]).
    calls: HashMap<String, (Output, PathBuf)>,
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
        let target = leads_to(&path).await;
        if let Ok(output) = Output::new(path, change) {
            self.calls.insert(call.to_owned(), (output, target));
        }
    }

    /// Notes a tool call's result. Returns the Output a file tool made
    /// outside the Scratch; the next scan reports the ones inside it.
    pub(crate) async fn call_finished(&mut self, call: &str, failed: bool) -> Option<Output> {
        let (output, target) = self.calls.remove(call)?;
        if failed {
            return None;
        }
        let real = leads_to(output.path()).await;
        if real != target {
            tracing::warn!(path = %output.path().display(), "didn't record an Output whose path leads elsewhere than when it was written");
            return None;
        }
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

/// Where `path` leads now: its nearest ancestor that exists with every link
/// resolved, and the names below it.
///
/// An Output is recorded where its file really is, so a file written through
/// a symbolic link is recorded at its target. That has to be the target the
/// path had before the write: a Task that swaps a folder for a link
/// afterwards would otherwise have the daemon record, and trash with the
/// Task, a file it never wrote.
async fn leads_to(path: &Path) -> PathBuf {
    for ancestor in path.ancestors() {
        let Ok(real) = tokio::fs::canonicalize(ancestor).await else {
            continue;
        };
        return match path.strip_prefix(ancestor) {
            Ok(rest) if !rest.as_os_str().is_empty() => real.join(rest),
            _ => real,
        };
    }
    path.to_owned()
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
    /// The files outside work folders.
    files: HashMap<PathBuf, Stamp>,
    /// Whether every one of them was read. A scan stops at [`MAX_FILES`].
    complete: bool,
    /// The files in work folders: the Work files.
    work: HashMap<PathBuf, Stamp>,
    /// Whether every one of those was read too. A scan stops going into
    /// work folders at [`MAX_WORK_FILES`].
    work_complete: bool,
    /// Directories that couldn't be listed, and files whose entry couldn't
    /// be read: nothing is known of what is in them. A directory that went
    /// away meanwhile isn't one.
    unreadable: Vec<PathBuf>,
    /// The temporary files a sync pass left behind, which are no Output.
    leftovers: Vec<PathBuf>,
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
    /// nothing can be told apart, so nothing is reported: of the files
    /// outside work folders, or of the Work files, whichever it was.
    fn changes(&self, after: &Self) -> Vec<Output> {
        let mut outputs = Vec::new();
        if self.complete && after.complete {
            outputs.extend(changed(&self.files, &after.files));
        }
        if self.work_complete && after.work_complete {
            outputs.extend(changed(&self.work, &after.work));
        }
        outputs.sort_by(|a, b| a.path().cmp(b.path()));
        outputs
    }
}

/// The files in `after` that `before` didn't hold, or held differently.
fn changed<'a>(
    before: &'a HashMap<PathBuf, Stamp>,
    after: &'a HashMap<PathBuf, Stamp>,
) -> impl Iterator<Item = Output> + 'a {
    after.iter().filter_map(|(path, stamp)| {
        let change = match before.get(path) {
            None => OutputChange::Created,
            Some(earlier) if earlier != stamp => OutputChange::Changed,
            Some(_) => return None,
        };
        Output::new(path, change).ok()
    })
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
/// at its top, with the files in work folders apart. Symbolic links aren't
/// followed, and a directory that can't be read has no files in the scan,
/// which notes it. A `root` that doesn't exist yet is an empty Scratch.
fn scan(root: &Path) -> Snapshot {
    scan_leaving_out(root, is_left_out)
}

/// A file of a Scratch that a sync reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScannedFile {
    /// Where it is: absolute.
    pub(crate) path: PathBuf,
    /// Its length in bytes.
    pub(crate) size: u64,
    /// When it was last modified, when the system says.
    pub(crate) modified: Option<SystemTime>,
}

/// The files of a Scratch a sync reads, and whether that is all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SyncScan {
    /// Every regular file, Work files and Attachments included.
    pub(crate) files: Vec<ScannedFile>,
    /// Whether the scan read every file. One that stopped at the caps can't
    /// say a file is gone (ADR 0074).
    pub(crate) complete: bool,
    /// Directories that couldn't be listed and files whose entry couldn't be
    /// read. A file under one of them can't be said to be gone, however
    /// complete the scan was otherwise.
    pub(crate) unreadable: Vec<PathBuf>,
    /// The temporary files a sync pass left behind.
    pub(crate) leftovers: Vec<PathBuf>,
}

/// Lists the files of the Scratch at `root` the way a sync needs them: all
/// of them, the Attachments and the work folder too, leaving out only what
/// the daemon put there for `claude` (ADR 0074). Blocks.
pub(crate) fn scan_for_sync(root: &Path) -> SyncScan {
    let snapshot = scan_leaving_out(root, is_daemons);
    let complete = snapshot.complete && snapshot.work_complete;
    let mut files: Vec<ScannedFile> = snapshot
        .files
        .into_iter()
        .chain(snapshot.work)
        .map(|(path, stamp)| ScannedFile {
            path,
            size: stamp.length,
            modified: stamp.modified,
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    SyncScan {
        files,
        complete,
        unreadable: snapshot.unreadable,
        leftovers: snapshot.leftovers,
    }
}

/// Whether `path`, at the top of a Scratch, is Claude Code's configuration
/// the daemon put there.
fn is_daemons(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name == ".claude" || name == ".mcp.json")
}

/// [`scan`], leaving out what `left_out` says is the daemon's at the top of
/// `root`.
fn scan_leaving_out(root: &Path, left_out: fn(&Path) -> bool) -> Snapshot {
    let mut snapshot = Snapshot {
        files: HashMap::new(),
        complete: true,
        work: HashMap::new(),
        work_complete: true,
        unreadable: Vec::new(),
        leftovers: Vec::new(),
    };
    // Each directory with whether it is in a work folder.
    let mut directories = vec![(root.to_owned(), false)];
    while let Some((directory, in_work)) = directories.pop() {
        let Some(entries) = snapshot.list(&directory) else {
            continue;
        };
        for entry in entries {
            let Some(metadata) = snapshot.stat(&directory, &entry) else {
                continue;
            };
            let path = entry.path();
            if !is_scanned(root, &directory, &path, left_out) {
                continue;
            }
            if metadata.is_dir() {
                let work = in_work || is_work_folder(&entry.file_name());
                if !work || snapshot.work_complete {
                    directories.push((path, work));
                }
            } else if metadata.is_file() {
                if is_leftover(&entry.file_name().to_string_lossy()) {
                    snapshot.leftovers.push(path);
                } else if snapshot.add(root, path, &metadata, in_work).is_break() {
                    return snapshot;
                }
            }
        }
    }
    snapshot
}

impl Snapshot {
    /// The entries of `directory`. A directory that isn't there is empty,
    /// since it went away or a Scratch isn't made yet; one that can't be
    /// read is noted, and so is an entry of it that can't be.
    fn list(&mut self, directory: &Path) -> Option<Vec<fs::DirEntry>> {
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) => {
                self.unreadable_unless_gone(directory, &error);
                return None;
            }
        };
        let mut listed = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => listed.push(entry),
                Err(error) => self.unreadable_unless_gone(directory, &error),
            }
        }
        Some(listed)
    }

    /// What the system says of `entry`, which is in `directory`. A file that
    /// went away meanwhile has nothing to say; one it can't be asked about is
    /// noted.
    fn stat(&mut self, directory: &Path, entry: &fs::DirEntry) -> Option<Metadata> {
        match entry.metadata() {
            Ok(metadata) => Some(metadata),
            Err(error) => {
                self.unreadable_unless_gone(&directory.join(entry.file_name()), &error);
                None
            }
        }
    }

    fn unreadable_unless_gone(&mut self, path: &Path, error: &io::Error) {
        if error.kind() != io::ErrorKind::NotFound {
            tracing::debug!(path = %path.display(), %error, "couldn't read a Scratch's directory");
            self.unreadable.push(path.to_owned());
        }
    }
}

/// Whether a scan of `root` reads `path`, which it found in `directory`.
fn is_scanned(root: &Path, directory: &Path, path: &Path, left_out: fn(&Path) -> bool) -> bool {
    // A name that isn't UTF-8 can't be stored or sent to a client.
    if path.to_str().is_none() {
        tracing::debug!(path = %path.display(), "left a file out of the Scratch scan");
        return false;
    }
    !(directory == root && left_out(path))
}

impl Snapshot {
    /// Takes the file at `path`, a Work file when `in_work`, unless the
    /// scan of `root` has read as many of its kind as it may. Breaks when
    /// the whole scan has to stop.
    fn add(
        &mut self,
        root: &Path,
        path: PathBuf,
        metadata: &Metadata,
        in_work: bool,
    ) -> ControlFlow<()> {
        if in_work {
            if self.work.len() < MAX_WORK_FILES {
                self.work.insert(path, Stamp::of(metadata));
            } else if self.work_complete {
                tracing::info!(scratch = %root.display(), "a Scratch holds too many Work files to scan");
                self.work_complete = false;
            }
            return ControlFlow::Continue(());
        }
        if self.files.len() >= MAX_FILES {
            tracing::info!(scratch = %root.display(), "a Scratch holds too many files to scan");
            self.complete = false;
            return ControlFlow::Break(());
        }
        self.files.insert(path, Stamp::of(metadata));
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use concierge_core::{Output, OutputChange};
    use serde_json::json;

    use super::{MAX_WORK_FILES, Outputs, file_tool_path, scan, scan_for_sync};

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
    async fn a_file_whose_folder_was_swapped_for_a_link_after_the_write_is_no_output() {
        let (_directory, scratch, folder) = places();
        let (work, secrets) = (folder.join("work"), folder.join("secrets"));
        fs::create_dir(&secrets).unwrap();
        fs::write(secrets.join("id"), "key").unwrap();
        let mut outputs = Outputs::new(scratch);
        let write = json!({"file_path": work.join("id")});
        outputs.call_started("1", "Write", &write, &folder).await;
        fs::create_dir(&work).unwrap();
        fs::write(work.join("id"), "mine").unwrap();

        fs::remove_dir_all(&work).unwrap();
        std::os::unix::fs::symlink(&secrets, &work).unwrap();

        assert_eq!(outputs.call_finished("1", false).await, None);
    }

    #[tokio::test]
    async fn a_file_written_through_a_link_that_was_there_is_recorded_at_its_target() {
        let (_directory, scratch, folder) = places();
        let (real, linked) = (folder.join("real"), folder.join("linked"));
        fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, &linked).unwrap();
        let mut outputs = Outputs::new(scratch);
        let write = json!({"file_path": linked.join("a.md")});
        outputs.call_started("1", "Write", &write, &folder).await;
        fs::write(linked.join("a.md"), "x").unwrap();

        assert_eq!(
            outputs.call_finished("1", false).await,
            Some(output(&real.join("a.md"), OutputChange::Created))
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
    async fn the_scratch_scan_reports_work_files_as_well() {
        let (_directory, scratch, _) = places();
        let mut outputs = Outputs::new(scratch.clone());
        outputs.begin().await;

        fs::create_dir_all(scratch.join("forms/.playwright-cli")).unwrap();
        fs::write(scratch.join("forms/.playwright-cli/page-1.yml"), "- page").unwrap();
        fs::write(scratch.join("forms/report.md"), "# Gaps").unwrap();

        assert_eq!(
            outputs.settle().await,
            [
                output(
                    &scratch.join("forms/.playwright-cli/page-1.yml"),
                    OutputChange::Created
                ),
                output(&scratch.join("forms/report.md"), OutputChange::Created),
            ]
        );
    }

    #[tokio::test]
    async fn too_many_work_files_leave_only_them_out() {
        let (_directory, scratch, _) = places();
        let mut outputs = Outputs::new(scratch.clone());
        outputs.begin().await;

        let modules = scratch.join("site/node_modules/left-pad");
        fs::create_dir_all(&modules).unwrap();
        for index in 0..=MAX_WORK_FILES {
            fs::write(modules.join(format!("{index}.js")), "").unwrap();
        }
        fs::write(scratch.join("site/index.html"), "<p>").unwrap();

        assert_eq!(
            outputs.settle().await,
            [output(
                &scratch.join("site/index.html"),
                OutputChange::Created
            )]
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

    #[test]
    fn the_temporary_files_of_a_sync_pass_are_no_output_and_are_listed_for_a_sweep() {
        let directory = tempfile::tempdir().unwrap();
        let hash = "b".repeat(64);
        fs::write(directory.path().join("report.md"), "# Report").unwrap();
        fs::write(directory.path().join(".concierge-sync.1.part"), "half").unwrap();
        fs::write(directory.path().join(format!(".{hash}.2.part")), "half").unwrap();

        let files: Vec<PathBuf> = scan(directory.path()).files.into_keys().collect();
        let sync = scan_for_sync(directory.path());

        assert_eq!(files, [directory.path().join("report.md")]);
        assert_eq!(sync.files.len(), 1);
        assert_eq!(sync.leftovers.len(), 2);
        assert!(sync.complete && sync.unreadable.is_empty());
    }

    #[test]
    fn a_directory_that_cant_be_listed_is_noted_and_a_missing_one_is_just_empty() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let closed = directory.path().join("closed");
        fs::create_dir(&closed).unwrap();
        fs::write(closed.join("inside.md"), "x").unwrap();
        fs::write(directory.path().join("open.md"), "x").unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        let can_list = fs::read_dir(&closed).is_ok();

        let sync = scan_for_sync(directory.path());
        let missing = scan_for_sync(&directory.path().join("nothing-here"));

        // Let the temporary directory be removed.
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            missing,
            super::SyncScan {
                complete: true,
                ..super::SyncScan::default()
            }
        );
        if can_list {
            // Running as a user that nothing is closed to.
            return;
        }
        assert_eq!(sync.unreadable, [closed]);
        let names: Vec<_> = sync.files.iter().map(|file| file.path.clone()).collect();
        assert_eq!(names, [directory.path().join("open.md")]);
    }
}
