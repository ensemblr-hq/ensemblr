//! A Project's Memory: the Markdown files every Task in the Project reads
//! and adds to, whichever Harness it runs on, in a directory the daemon
//! keeps for it (ADR 0090). Claude Code writes there through
//! `autoMemoryDirectory`; Codex and Pi are told where it is. The daemon
//! lists the files, and reads, writes and deletes one for the user.

use std::ffi::OsStr;
use std::fs::{self, File, Metadata};
use std::io::{self, Read as _};
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use concierge_core::{
    MEMORY_INDEX, MemoryFileName, Project, ProjectId, front_matter_value, index_without,
};
use concierge_protocol::{Failure, FailureKind, MemoryFile, ProjectMemory};
use rustix::fs::{Mode, OFlags};

use crate::layout::Layout;
use crate::registry::{OUTPUTS_PATIENCE, Registry, Shared};
use ensemblr_host::replace::write_replacing_from;

/// How many files a listing carries.
const MAX_FILES: usize = 200;

/// How much of a file is read to find its front matter.
const FRONT_MATTER_LIMIT: u64 = 4 * 1024;

/// The most bytes of a Memory file the daemon reads or writes for the
/// user. Memory files are short notes; the index Claude Code keeps is
/// loaded whole into every Task.
pub(crate) const MAX_TEXT: usize = 256 * 1024;

/// How many lines of the index Codex and Pi are told, as Claude Code
/// loads it.
const INDEX_LINES: usize = 200;

/// The Memory in `directory`. A directory that isn't there, or can't be
/// read, holds nothing: it is made before a Task first runs.
pub(crate) fn read(directory: &Path) -> ProjectMemory {
    let mut found: Vec<(PathBuf, Metadata)> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_memory = !name.starts_with('.')
                && Path::new(&name)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
            // Links are left out, as the sync leaves them out: a Task could
            // point one at a file outside the Memory (ADR 0090).
            let metadata = fs::symlink_metadata(entry.path())
                .ok()
                .filter(Metadata::is_file)?;
            is_memory.then(|| (entry.path(), metadata))
        })
        .collect();
    found.sort_by_cached_key(|(path, _)| {
        let name = path.file_name().map(OsStr::to_os_string);
        (name.as_deref() != Some(MEMORY_INDEX.as_ref()), name)
    });
    // Only the files that stay are opened for their descriptions.
    found.truncate(MAX_FILES);
    ProjectMemory {
        directory: directory.to_owned(),
        files: found
            .into_iter()
            .map(|(path, metadata)| MemoryFile {
                description: description_of(&path),
                modified: modified_millis(&metadata),
                path,
            })
            .collect(),
    }
}

/// When `metadata` says its file last changed, in milliseconds since the
/// Unix epoch, or `None` when the file system doesn't say or the time is
/// before the epoch.
pub(crate) fn modified_millis(metadata: &Metadata) -> Option<u64> {
    let since = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

/// The `description:` in the front matter at the top of the file at
/// `path`, if it has one.
fn description_of(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    open_plain(path)
        .ok()?
        .take(FRONT_MATTER_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    front_matter_value(&String::from_utf8_lossy(&bytes), "description")
}

/// The meta key that says this Machine has looked for the Memory Claude
/// Code kept for `project` before ADR 0090. It never syncs: each Machine
/// imports its own once.
fn imported_key(project: ProjectId) -> String {
    format!("memory_imported:{project}")
}

/// `project`'s Memory directory, with the Memory Claude Code kept for it
/// before ADR 0090 imported the first time this Machine looks, and made
/// when `make` says so and it isn't there.
///
/// A directory that went missing later is left missing unless `make` is
/// on: to a sync pass a missing Memory says nothing about its files, where
/// an empty one says each was removed (ADR 0075). A Task's launch and a
/// write make it, as Claude Code did on its first save.
///
/// # Errors
///
/// A message for the user when the store or the disk fails.
pub(crate) async fn ensure(
    shared: &Shared,
    project: &Project,
    make: bool,
) -> Result<PathBuf, String> {
    let key = imported_key(project.id());
    let looked = shared
        .store
        .meta(&key)
        .await
        .map_err(|error| format!("Couldn't read whether the Memory was imported. ({error})"))?;
    let layout = shared.layout.clone();
    let project = project.clone();
    let first = looked.is_none();
    let directory = tokio::task::spawn_blocking(move || -> io::Result<PathBuf> {
        let directory = layout.memory_directory(project.id());
        unlink_impostor(&directory)?;
        if first {
            import(&layout, &project)?;
        }
        if make && fs::symlink_metadata(&directory).is_err() {
            private_directory(&layout.memories())?;
            private_directory(&directory)?;
        }
        Ok(directory)
    })
    .await
    .map_err(|error| error.to_string())
    .and_then(|made| made.map_err(|error| error.to_string()))
    .map_err(|error| format!("Couldn't make the Project's Memory directory. ({error})"))?;
    if first {
        shared
            .store
            .append_with_meta(Vec::new(), vec![(key, "1".to_owned())])
            .await
            .map_err(|error| format!("Couldn't note that the Memory was imported. ({error})"))?;
    }
    Ok(directory)
}

/// Removes what isn't a directory where the Memory goes, such as a link a
/// Task below Full access left there to point the next one elsewhere.
/// The link itself goes, never what it points at.
fn unlink_impostor(directory: &Path) -> io::Result<()> {
    match fs::symlink_metadata(directory) {
        Ok(metadata) if !metadata.is_dir() => {
            tracing::warn!(directory = %directory.display(), "removing what took the Memory's place");
            fs::remove_file(directory)
        }
        _ => Ok(()),
    }
}

/// Copies the plain files of the Memory Claude Code kept for `project`
/// into the daemon's Memory directory, when that isn't there yet. The
/// files go to a staging directory that is renamed into place, so a sync
/// pass sees all of them or none. Claude Code's directory is left as it
/// was, and nothing is made when it has no Memory.
fn import(layout: &Layout, project: &Project) -> io::Result<()> {
    let directory = layout.memory_directory(project.id());
    let old = layout.claude_memory_directory(&layout.project_directory(project));
    let has_old = fs::metadata(&old).is_ok_and(|metadata| metadata.is_dir());
    if !has_old || fs::symlink_metadata(&directory).is_ok() {
        return Ok(());
    }
    let parent = layout.memories();
    private_directory(&parent)?;
    let staging = parent.join(format!(".import-{}", uuid::Uuid::new_v4().simple()));
    private_directory(&staging)?;
    let staged = copy_files(&old, &staging).and_then(|()| fs::rename(&staging, &directory));
    if staged.is_err() {
        // Nothing to do if it is already gone.
        let _ = fs::remove_dir_all(&staging);
    }
    match staged {
        // Another look made it meanwhile.
        Err(_) if fs::symlink_metadata(&directory).is_ok_and(|m| m.is_dir()) => Ok(()),
        other => other,
    }
}

/// Copies the plain files at the top of `from` into `to`. A `from` that
/// isn't there, or isn't a directory, has nothing to copy; links and
/// directories in it are left behind.
///
/// # Errors
///
/// A `from` that can't be listed, so the import is tried again later rather
/// than noted as done with nothing copied, and a file that can't be copied.
fn copy_files(from: &Path, to: &Path) -> io::Result<()> {
    let entries = match fs::read_dir(from) {
        Ok(entries) => entries,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            fs::copy(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Makes `directory`, private to the user, if it isn't there.
fn private_directory(directory: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
}

/// What the file `name` in `directory` holds, as UTF-8 with anything else
/// replaced. A link or anything but a plain file is refused, so a Task
/// can't point the user's reading elsewhere.
fn read_file(directory: &Path, name: &MemoryFileName) -> io::Result<String> {
    let file = open_plain(&directory.join(name.as_str()))?;
    let mut bytes = Vec::new();
    file.take(u64::try_from(MAX_TEXT).unwrap_or(u64::MAX) + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_TEXT {
        return Err(too_long());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Writes `text` to the file `name` in `directory`, which is made if it
/// isn't there. The new text goes to a file of its own that is renamed
/// into place, so a Task reading the Memory meanwhile never reads half of
/// it. A link or anything but a plain file there is refused.
fn write_file(directory: &Path, name: &MemoryFileName, text: &str) -> io::Result<()> {
    if text.len() > MAX_TEXT {
        return Err(too_long());
    }
    private_directory(directory)?;
    let path = directory.join(name.as_str());
    if let Ok(metadata) = fs::symlink_metadata(&path)
        && !metadata.is_file()
    {
        return Err(not_plain());
    }
    // Staged beside the Memory, on the same file system, so a sync pass
    // never takes the half-written file for one of its own.
    let staging = directory.parent().unwrap_or(directory);
    write_replacing_from(staging, &path, text.as_bytes(), 0o600)
}

/// Deletes the file `name` in `directory`, and the lines of the index that
/// link to it. A link there is removed itself, never what it points at. An
/// index that can't be tidied is left as it is and logged: the file is
/// gone, so the delete didn't fail.
fn delete_file(directory: &Path, name: &MemoryFileName) -> io::Result<()> {
    let path = directory.join(name.as_str());
    let metadata = fs::symlink_metadata(&path)?;
    if metadata.is_dir() {
        return Err(not_plain());
    }
    fs::remove_file(&path)?;
    if name.is_index() {
        return Ok(());
    }
    let index = MemoryFileName::new(MEMORY_INDEX).map_err(io::Error::other)?;
    if let Err(error) = drop_from_index(directory, &index, name) {
        tracing::warn!(%error, "couldn't drop a deleted Memory file from the index");
    }
    Ok(())
}

/// Removes the lines of the file `index` in `directory` that link to
/// `name`. No index is nothing to tidy.
///
/// # Errors
///
/// An index that can't be read or written back.
fn drop_from_index(
    directory: &Path,
    index: &MemoryFileName,
    name: &MemoryFileName,
) -> io::Result<()> {
    match read_file(directory, index) {
        Ok(text) => match index_without(&text, name) {
            Some(kept) => write_file(directory, index, &kept),
            None => Ok(()),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// The first [`INDEX_LINES`] lines of the index in `directory`, for a
/// Harness that doesn't load it itself, or `None` when there is none yet.
pub(crate) fn index_for_prompt(directory: &Path) -> Option<String> {
    let index = MemoryFileName::new(MEMORY_INDEX).ok()?;
    let text = match read_file(directory, &index) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        // Not empty: a Task told so might write a new index over it.
        Err(_) => return Some(UNREADABLE_INDEX.to_owned()),
    };
    let lines: Vec<&str> = text.lines().take(INDEX_LINES).collect();
    let kept = lines.join("\n");
    (!kept.trim().is_empty()).then_some(kept)
}

/// What a Task is told of an index the daemon couldn't read.
const UNREADABLE_INDEX: &str =
    "(Concierge couldn't read it. Read `MEMORY.md` yourself before you change it.)";

/// Opens the plain file at `path` for reading without following a link at
/// its end.
fn open_plain(path: &Path) -> io::Result<File> {
    let file = rustix::fs::open(
        path,
        // `NONBLOCK` keeps a FIFO from holding the open until a writer comes.
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|error| {
        // `O_NOFOLLOW` on a link fails with `ELOOP`.
        if error == rustix::io::Errno::LOOP {
            not_plain()
        } else {
            io::Error::from(error)
        }
    })?;
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(not_plain())
    }
}

fn not_plain() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "it isn't a plain file in the Memory",
    )
}

fn too_long() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("a Memory file is at most {} KiB", MAX_TEXT / 1024),
    )
}

impl Registry {
    /// `project`'s Memory: what its Tasks have saved, whichever Harness
    /// they ran on.
    pub(crate) async fn project_memory(
        &self,
        project: ProjectId,
    ) -> Result<ProjectMemory, Failure> {
        let directory = self.memory_directory(project, false).await?;
        on_disk("The Project's Memory didn't answer in time.", move || {
            Ok(read(&directory))
        })
        .await
    }

    /// What the file `name` of `project`'s Memory holds.
    pub(crate) async fn read_memory_file(
        &self,
        project: ProjectId,
        name: String,
    ) -> Result<String, Failure> {
        let name = file_name(name)?;
        let directory = self.memory_directory(project, false).await?;
        on_disk("The Memory file didn't answer in time.", move || {
            read_file(&directory, &name).map_err(|error| failed("read", &name, &error))
        })
        .await
    }

    /// Writes the file `name` of `project`'s Memory, and returns the
    /// Memory as it is now. The next sync pass carries it to the other
    /// Machines, as it does what a Task writes.
    pub(crate) async fn write_memory_file(
        &self,
        project: ProjectId,
        name: String,
        text: String,
    ) -> Result<ProjectMemory, Failure> {
        let name = file_name(name)?;
        let directory = self.memory_directory(project, true).await?;
        on_disk("The Memory file didn't answer in time.", move || {
            write_file(&directory, &name, &text).map_err(|error| failed("write", &name, &error))?;
            Ok(read(&directory))
        })
        .await
    }

    /// Deletes the file `name` of `project`'s Memory, and the index lines
    /// that link to it, and returns the Memory as it is now.
    pub(crate) async fn delete_memory_file(
        &self,
        project: ProjectId,
        name: String,
    ) -> Result<ProjectMemory, Failure> {
        let name = file_name(name)?;
        let directory = self.memory_directory(project, false).await?;
        on_disk("The Memory file didn't answer in time.", move || {
            delete_file(&directory, &name).map_err(|error| failed("delete", &name, &error))?;
            Ok(read(&directory))
        })
        .await
    }

    /// `project`'s Memory directory, with Claude Code's earlier Memory
    /// imported the first time, and made when `make` says so.
    async fn memory_directory(&self, project: ProjectId, make: bool) -> Result<PathBuf, Failure> {
        let project = self.project(project).await?;
        ensure(&self.shared, &project, make)
            .await
            .map_err(|error| Failure::new(FailureKind::Internal, error))
    }
}

/// `name` as a Memory file's, or a failure for the user.
fn file_name(name: String) -> Result<MemoryFileName, Failure> {
    MemoryFileName::new(name)
        .map_err(|error| Failure::new(FailureKind::InvalidRequest, error.to_string()))
}

/// The failure for a Memory file `name` that couldn't be `done` with.
fn failed(done: &str, name: &MemoryFileName, error: &io::Error) -> Failure {
    let kind = match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::InvalidInput => FailureKind::InvalidRequest,
        _ => FailureKind::Internal,
    };
    let reason = if error.kind() == io::ErrorKind::NotFound {
        "it isn't there".to_owned()
    } else {
        error.to_string()
    };
    Failure::new(
        kind,
        format!("Couldn't {done} the Memory file {name}. ({reason})"),
    )
}

/// Runs `work` off the async threads, failing with `late` when the disk
/// doesn't answer in time.
async fn on_disk<T: Send + 'static>(
    late: &'static str,
    work: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    match tokio::time::timeout(OUTPUTS_PATIENCE, tokio::task::spawn_blocking(work)).await {
        Ok(Ok(done)) => done,
        Ok(Err(error)) => Err(Failure::new(FailureKind::Internal, error.to_string())),
        Err(_) => Err(Failure::new(FailureKind::Internal, late)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(name: &str) -> MemoryFileName {
        MemoryFileName::new(name).unwrap()
    }

    #[test]
    fn an_old_memory_that_cant_be_listed_fails_the_import() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = tempfile::tempdir().unwrap();
        let (old, new) = (root.path().join("old"), root.path().join("new"));
        fs::create_dir(&old).unwrap();
        fs::create_dir(&new).unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o000)).unwrap();
        // Root lists it all the same.
        let listable = fs::read_dir(&old).is_ok();

        let copied = copy_files(&old, &new);

        fs::set_permissions(&old, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(copied.is_err(), !listable);
    }

    #[test]
    fn a_file_is_deleted_when_the_index_cant_be_tidied() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("note.md"), "x").unwrap();
        fs::write(
            directory.path().join(MEMORY_INDEX),
            "x".repeat(MAX_TEXT + 1),
        )
        .unwrap();

        delete_file(directory.path(), &name("note.md")).unwrap();

        assert!(!directory.path().join("note.md").exists());
    }

    #[test]
    fn memory_lists_the_index_first_then_files_by_name() {
        let directory = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("zebra.md", "---\ndescription: Last one\n---\n"),
            ("MEMORY.md", "- [zebra](zebra.md)\n"),
            ("apple.md", "no front matter"),
            ("notes.txt", "not memory"),
            (".hidden.md", "hidden"),
        ] {
            fs::write(directory.path().join(name), text).unwrap();
        }
        fs::create_dir(directory.path().join("nested.md")).unwrap();

        let memory = read(directory.path());

        let names: Vec<_> = memory
            .files
            .iter()
            .filter_map(|file| file.path.file_name()?.to_str())
            .collect();
        assert_eq!(names, ["MEMORY.md", "apple.md", "zebra.md"]);
        assert_eq!(memory.files[0].description, None);
        assert_eq!(memory.files[2].description.as_deref(), Some("Last one"));
        assert!(memory.files.iter().all(|file| file.modified.is_some()));
        assert_eq!(memory.directory, directory.path());
    }

    #[test]
    fn a_missing_memory_directory_lists_nothing_and_keeps_its_path() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("memory");

        let memory = read(&missing);

        assert_eq!(memory.files.len(), 0);
        assert_eq!(memory.directory, missing);
    }

    #[test]
    fn a_long_memory_listing_is_capped() {
        let directory = tempfile::tempdir().unwrap();
        for number in 0..MAX_FILES + 5 {
            fs::write(directory.path().join(format!("file-{number:04}.md")), "x").unwrap();
        }

        assert_eq!(read(directory.path()).files.len(), MAX_FILES);
    }

    #[test]
    fn a_written_file_reads_back_and_a_new_directory_is_made() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("memory");

        write_file(&directory, &name("tone.md"), "Keep it short.\n").unwrap();

        assert_eq!(
            read_file(&directory, &name("tone.md")).unwrap(),
            "Keep it short.\n"
        );
        write_file(&directory, &name("tone.md"), "Shorter.").unwrap();
        assert_eq!(read_file(&directory, &name("tone.md")).unwrap(), "Shorter.");
        let leftovers: Vec<_> = fs::read_dir(&directory).unwrap().flatten().collect();
        assert_eq!(leftovers.len(), 1, "no temporary file stays behind");
    }

    #[test]
    fn a_link_in_the_memory_is_neither_read_nor_written_through() {
        let root = tempfile::tempdir().unwrap();
        let secret = root.path().join("secret.md");
        fs::write(&secret, "private").unwrap();
        let directory = root.path().join("memory");
        fs::create_dir(&directory).unwrap();
        std::os::unix::fs::symlink(&secret, directory.join("link.md")).unwrap();

        assert!(read_file(&directory, &name("link.md")).is_err());
        assert!(write_file(&directory, &name("link.md"), "changed").is_err());
        assert_eq!(fs::read_to_string(&secret).unwrap(), "private");

        delete_file(&directory, &name("link.md")).unwrap();
        assert!(secret.exists(), "deleting a link leaves what it points at");
    }

    #[test]
    fn a_fifo_in_the_place_of_the_index_is_refused_at_once() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("MEMORY.md");
        // rustix has no `mknodat` on macOS.
        let made = std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .unwrap();
        assert!(made.success());

        // Without `NONBLOCK` the open waits for a writer forever.
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || sender.send(open_plain(&path).is_err()));

        let refused = receiver.recv_timeout(crate::PATIENCE);
        assert_eq!(refused, Ok(true));
    }

    #[test]
    fn a_link_in_the_memorys_place_is_removed_and_its_target_kept() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("elsewhere");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep.md"), "mine").unwrap();
        let memory = root.path().join("memory");
        std::os::unix::fs::symlink(&target, &memory).unwrap();

        unlink_impostor(&memory).unwrap();

        assert!(fs::symlink_metadata(&memory).is_err());
        assert!(target.join("keep.md").exists());
        fs::create_dir(&memory).unwrap();
        unlink_impostor(&memory).unwrap();
        assert!(memory.is_dir(), "a real directory stays");
    }

    #[test]
    fn a_link_in_the_memory_is_left_out_of_the_listing() {
        let root = tempfile::tempdir().unwrap();
        let outside = root.path().join("outside.md");
        fs::write(&outside, "---\ndescription: Not the Memory's\n---\n").unwrap();
        let memory = root.path().join("memory");
        fs::create_dir(&memory).unwrap();
        fs::write(memory.join("tone.md"), "short").unwrap();
        std::os::unix::fs::symlink(&outside, memory.join("planted.md")).unwrap();

        let names: Vec<_> = read(&memory)
            .files
            .iter()
            .filter_map(|file| file.path.file_name()?.to_str().map(str::to_owned))
            .collect();

        assert_eq!(names, ["tone.md"]);
    }

    #[test]
    fn deleting_a_file_drops_it_from_the_index() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("tone.md"), "short").unwrap();
        fs::write(
            directory.path().join("MEMORY.md"),
            "- [Tone](tone.md)\n- [Units](units.md)\n",
        )
        .unwrap();

        delete_file(directory.path(), &name("tone.md")).unwrap();

        assert!(!directory.path().join("tone.md").exists());
        assert_eq!(
            fs::read_to_string(directory.path().join("MEMORY.md")).unwrap(),
            "- [Units](units.md)\n"
        );
        assert_eq!(
            delete_file(directory.path(), &name("tone.md"))
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound
        );
    }

    #[test]
    fn a_file_over_the_limit_is_refused() {
        let directory = tempfile::tempdir().unwrap();
        let big = "x".repeat(MAX_TEXT + 1);
        assert!(write_file(directory.path(), &name("big.md"), &big).is_err());
        fs::write(directory.path().join("big.md"), &big).unwrap();
        assert!(read_file(directory.path(), &name("big.md")).is_err());
    }

    fn layout_and_project(root: &Path) -> (Layout, Project) {
        let (data, home) = (root.join("data"), root.join("home"));
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&home).unwrap();
        let project = Project::new(
            ProjectId::from_uuid(uuid::Uuid::from_u128(7)),
            concierge_core::Name::new("Taxes").unwrap(),
        );
        (Layout::new(data, home), project)
    }

    #[test]
    fn claude_codes_earlier_memory_is_imported_whole() {
        let root = tempfile::tempdir().unwrap();
        let (layout, project) = layout_and_project(root.path());
        let old = layout.claude_memory_directory(&layout.project_directory(&project));
        fs::create_dir_all(old.join("nested")).unwrap();
        fs::write(old.join("MEMORY.md"), "- [Tone](tone.md)\n").unwrap();
        fs::write(old.join("tone.md"), "short").unwrap();

        import(&layout, &project).unwrap();

        let directory = layout.memory_directory(project.id());
        assert_eq!(
            fs::read_to_string(directory.join("tone.md")).unwrap(),
            "short"
        );
        assert!(!directory.join("nested").exists(), "only plain files come");
        assert!(old.join("tone.md").exists(), "Claude Code's copy stays");
        let staging: Vec<_> = fs::read_dir(layout.memories())
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with('.'))
            .collect();
        assert!(staging.is_empty());
    }

    #[test]
    fn an_import_leaves_a_memory_that_is_already_there_alone() {
        let root = tempfile::tempdir().unwrap();
        let (layout, project) = layout_and_project(root.path());
        let old = layout.claude_memory_directory(&layout.project_directory(&project));
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("tone.md"), "old").unwrap();
        let directory = layout.memory_directory(project.id());
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("tone.md"), "new").unwrap();

        import(&layout, &project).unwrap();

        assert_eq!(
            fs::read_to_string(directory.join("tone.md")).unwrap(),
            "new"
        );
    }

    #[test]
    fn a_project_without_earlier_memory_imports_nothing() {
        let root = tempfile::tempdir().unwrap();
        let (layout, project) = layout_and_project(root.path());

        import(&layout, &project).unwrap();

        assert!(!layout.memory_directory(project.id()).exists());
    }

    #[test]
    fn the_prompt_gets_the_start_of_the_index() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(index_for_prompt(directory.path()), None);
        let lines: Vec<String> = (0..INDEX_LINES + 10).map(|n| format!("- {n}")).collect();
        fs::write(directory.path().join("MEMORY.md"), lines.join("\n")).unwrap();

        let index = index_for_prompt(directory.path()).unwrap();

        assert_eq!(index.lines().count(), INDEX_LINES);
        assert!(index.ends_with(&format!("- {}", INDEX_LINES - 1)));
    }
}
