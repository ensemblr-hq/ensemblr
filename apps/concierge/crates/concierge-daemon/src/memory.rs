//! A Project's Memory: the Markdown files every Task in the Project reads
//! and adds to, whichever Harness it runs on, in a directory the daemon
//! keeps for it (ADR 0090). Claude Code writes there through
//! `autoMemoryDirectory`; Codex and Pi are told where it is. The daemon
//! lists the files, and reads, writes and deletes one for the user.

use std::ffi::OsStr;
use std::fs::{self, File, Metadata};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use concierge_core::{
    MEMORY_INDEX, MemoryFileName, Project, ProjectId, front_matter_value, index_without,
};
use concierge_protocol::{Failure, FailureKind, MemoryFile, ProjectMemory};
use rustix::fs::{Mode, OFlags};

use crate::layout::Layout;
use crate::projects::blocking as on_disk;
use crate::registry::{Registry, Shared};
use ensemblr_host::files::{create_private, private_directory};
use ensemblr_host::replace::write_replacing_from;
use ensemblr_sync::files::below::open_below;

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

/// Held while a Memory directory is imported or made, so a launch and a sync
/// pass that look at the same time don't take each other's staged files.
static IMPORTING: Mutex<()> = Mutex::new(());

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
/// An import that fails is logged and tried again the next time, so an
/// earlier Memory that can't be read keeps no Task from starting.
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
    let (directory, imported) = tokio::task::spawn_blocking(move || -> io::Result<_> {
        let _importing = IMPORTING.lock().unwrap_or_else(PoisonError::into_inner);
        let directory = layout.memory_directory(project.id());
        unlink_impostor(&directory)?;
        let imported = first
            && import(&layout, &project)
                .inspect_err(|error| {
                    tracing::warn!(project = %project.id(), %error, "couldn't import the Project's earlier Memory; it is tried again later");
                })
                .is_ok();
        if make && fs::symlink_metadata(&directory).is_err() {
            private_directory(&layout.memories())?;
            private_directory(&directory)?;
        }
        Ok((directory, imported))
    })
    .await
    .map_err(|error| error.to_string())
    .and_then(|made| made.map_err(|error| error.to_string()))
    .map_err(|error| format!("Couldn't make the Project's Memory directory. ({error})"))?;
    if imported {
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
/// into the daemon's Memory directory, when that isn't there yet or a Task's
/// launch made it empty after an import that failed. Claude Code's directory
/// is left as it was, and nothing is made when it has no Memory.
///
/// The files go to a staging directory first, so a sync pass never sees half
/// a file. Once all are there it becomes the Project's pending import, which
/// stays until each file is in the Memory: an import that stops halfway goes
/// on with the files left, whatever the Memory holds by then.
///
/// # Errors
///
/// Claude Code's Memory can't be looked at or copied, or a file can't be put
/// in the Memory, so the import is tried again later rather than noted as
/// done.
fn import(layout: &Layout, project: &Project) -> io::Result<()> {
    let directory = layout.memory_directory(project.id());
    let pending = layout.pending_memory_import(project.id());
    if fs::exists(&pending)? {
        return put_in_place(&pending, &directory);
    }
    let old = layout.claude_memory_directory(&layout.project_directory(project));
    if !is_vacant(&directory) {
        return Ok(());
    }
    match fs::symlink_metadata(&old) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(());
        }
        Err(error) => return Err(error),
    }
    let parent = layout.memories();
    private_directory(&parent)?;
    let staging = parent.join(format!(".import-{}", uuid::Uuid::new_v4().simple()));
    private_directory(&staging)?;
    copy_files(&old, &staging)
        .and_then(|()| fs::rename(&staging, &pending))
        .inspect_err(|_| {
            let _ = fs::remove_dir_all(&staging);
        })?;
    put_in_place(&pending, &directory)
}

/// Whether nothing is at `directory`, or an empty directory is. One that
/// can't be listed counts as filled.
fn is_vacant(directory: &Path) -> bool {
    match fs::read_dir(directory) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

/// Moves the files of `staging` to `directory`: the whole directory at once
/// when nothing is there, else each file. A `directory` that is there is never
/// replaced: a running Task's sandbox shows that very one, and would go on
/// writing to what was removed. Nor is a file in it, which a Task may have
/// written meanwhile. `staging` is gone afterwards.
///
/// # Errors
///
/// When the staging can't be listed or removed, or a file can't be moved. The
/// other files are moved all the same, and `staging` keeps those that weren't.
fn put_in_place(staging: &Path, directory: &Path) -> io::Result<()> {
    if fs::symlink_metadata(directory).is_err() {
        return fs::rename(staging, directory);
    }
    let staged = fs::read_dir(staging)?.collect::<io::Result<Vec<_>>>()?;
    let mut moved = Ok(());
    for entry in staged {
        moved = moved.and(move_new(&entry.path(), &directory.join(entry.file_name())));
    }
    moved?;
    fs::remove_dir(staging)
}

/// Moves the file at `from` to `to` on the same file system. When `to` is
/// taken, what is there stays and `from` is removed. It is a hard link
/// because a rename would replace a file made at `to` meanwhile.
///
/// # Errors
///
/// When the file can't be linked at `to`, or `from` can't be removed.
fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
        _ => fs::remove_file(from),
    }
}

/// Copies the plain files at the top of `from` into `to`. A `from` that
/// isn't there, or isn't a directory, has nothing to copy; links and
/// directories in it are left behind. A Task writes around `from`, so each
/// file is opened from the directory that holds it without following a link
/// ([`copy_file`]).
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
            copy_file(from, &entry.file_name(), to)?;
        }
    }
    Ok(())
}

/// Copies the file `name` of the directory `from` into a new file of the same
/// name in `to`, which only the user may read. Neither `from`, the directory
/// that holds it, nor the file may be a link: a Task could have swapped any
/// of them for one since `from` was listed. Anything but a plain file is left
/// behind.
///
/// # Errors
///
/// What opening, reading or writing failed with.
fn copy_file(from: &Path, name: &OsStr, to: &Path) -> io::Result<()> {
    let holding = from.parent().unwrap_or(from);
    let relative = from.strip_prefix(holding).unwrap_or(from).join(name);
    let mut source = open_below(holding, &relative)?;
    if source.metadata()?.is_file() {
        io::copy(&mut source, &mut create_private(&to.join(name))?)?;
    }
    Ok(())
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
/// its end. Returns the open file.
///
/// `O_NOFOLLOW` fails on a link with `ELOOP`, and `O_NONBLOCK` keeps a FIFO
/// from holding the open until a writer comes.
///
/// # Errors
///
/// What opening it failed with, or that it isn't a plain file.
pub(crate) fn open_plain(path: &Path) -> io::Result<File> {
    let file = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|error| {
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

/// The error for something that isn't a plain file where one is read.
fn not_plain() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "it isn't a plain file")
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
            read(&directory)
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
        .await?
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
        .await?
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
        .await?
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

#[cfg(test)]
mod tests {
    use super::*;

    fn name(name: &str) -> MemoryFileName {
        MemoryFileName::new(name).unwrap()
    }

    /// Root lists it all the same.
    #[test]
    fn an_old_memory_that_cant_be_listed_fails_the_import() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = tempfile::tempdir().unwrap();
        let (old, new) = (root.path().join("old"), root.path().join("new"));
        fs::create_dir(&old).unwrap();
        fs::create_dir(&new).unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o000)).unwrap();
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

    /// Root lists the earlier Memory all the same, so its first import does it.
    #[tokio::test]
    async fn a_launch_goes_on_without_a_memory_it_cant_read_and_a_later_look_imports_it() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let root = tempfile::tempdir().unwrap();
        let (layout, project) = layout_and_project(root.path());
        let old = layout.claude_memory_directory(&layout.project_directory(&project));
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("tone.md"), "short").unwrap();
        let database = root.path().join("data").join("concierge.db");
        let (store, _thread) = crate::store::StoreHandle::open(&database).unwrap();
        let sockets = root.path().to_owned();
        let shared = Shared::for_tests(store, layout, sockets, "none in this test", 47831);

        fs::set_permissions(&old, fs::Permissions::from_mode(0o000)).unwrap();
        let launched = ensure(&shared, &project, true).await;
        fs::set_permissions(&old, fs::Permissions::from_mode(0o700)).unwrap();

        let directory = launched.unwrap();
        let shown = fs::metadata(&directory).unwrap().ino();
        ensure(&shared, &project, false).await.unwrap();
        assert_eq!(
            fs::read_to_string(directory.join("tone.md")).unwrap(),
            "short"
        );
        assert_eq!(
            fs::metadata(&directory).unwrap().ino(),
            shown,
            "a sandbox that shows the directory still does"
        );
    }

    #[test]
    fn a_file_a_task_wrote_while_the_import_was_staged_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let (staging, directory) = (root.path().join("staging"), root.path().join("memory"));
        fs::create_dir(&staging).unwrap();
        fs::create_dir(&directory).unwrap();
        fs::write(staging.join("tone.md"), "old").unwrap();
        fs::write(staging.join("taxes.md"), "old").unwrap();
        fs::write(directory.join("tone.md"), "the Task's").unwrap();

        put_in_place(&staging, &directory).unwrap();

        let read = |name: &str| fs::read_to_string(directory.join(name)).unwrap();
        assert_eq!(read("tone.md"), "the Task's");
        assert_eq!(read("taxes.md"), "old");
        assert!(!staging.exists());
    }

    /// A directory can't be hard-linked, so one among the staged files stands
    /// for the file that couldn't be moved.
    #[tokio::test]
    async fn an_import_that_stopped_halfway_goes_on_with_the_files_left() {
        let root = tempfile::tempdir().unwrap();
        let (layout, project) = layout_and_project(root.path());
        let directory = layout.memory_directory(project.id());
        let pending = layout.pending_memory_import(project.id());
        fs::create_dir_all(&directory).unwrap();
        fs::create_dir_all(pending.join("taxes.md")).unwrap();
        fs::write(pending.join("tone.md"), "old").unwrap();
        let database = root.path().join("data").join("concierge.db");
        let (store, _thread) = crate::store::StoreHandle::open(&database).unwrap();
        let sockets = root.path().to_owned();
        let shared = Shared::for_tests(store, layout, sockets, "none in this test", 47831);
        let key = imported_key(project.id());

        ensure(&shared, &project, true).await.unwrap();

        let read = |name: &str| fs::read_to_string(directory.join(name)).unwrap();
        assert_eq!(read("tone.md"), "old");
        assert_eq!(shared.store.meta(&key).await.unwrap(), None);

        fs::write(directory.join("tone.md"), "the Task's").unwrap();
        fs::remove_dir(pending.join("taxes.md")).unwrap();
        fs::write(pending.join("taxes.md"), "old").unwrap();
        ensure(&shared, &project, false).await.unwrap();

        assert_eq!(read("tone.md"), "the Task's");
        assert_eq!(read("taxes.md"), "old");
        assert!(!pending.exists());
        assert!(shared.store.meta(&key).await.unwrap().is_some());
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
    fn nothing_is_imported_from_an_earlier_memory_that_is_a_link() {
        let root = tempfile::tempdir().unwrap();
        let (layout, project) = layout_and_project(root.path());
        let old = layout.claude_memory_directory(&layout.project_directory(&project));
        let secrets = root.path().join("secrets");
        fs::create_dir_all(&secrets).unwrap();
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(secrets.join("id"), "key").unwrap();
        std::os::unix::fs::symlink(&secrets, &old).unwrap();

        import(&layout, &project).unwrap();
        let copied = copy_files(&old, root.path());

        assert!(!layout.memory_directory(project.id()).exists());
        assert!(copied.is_err());
        assert!(!root.path().join("id").exists());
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
