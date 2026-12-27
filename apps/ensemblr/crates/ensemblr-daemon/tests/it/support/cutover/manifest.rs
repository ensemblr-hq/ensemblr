//! A byte-and-metadata inventory for cutover isolation tests.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io;
use std::os::unix::fs::{FileExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest as _, Sha256};

/// One entry in a [`Manifest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) kind: EntryKind,
    pub(crate) mode: u32,
    pub(crate) inode: u64,
    pub(crate) size: u64,
    pub(crate) modified: (i64, i64),
    pub(crate) content: Content,
}

/// The filesystem kind, recorded without following links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    Directory,
    File,
    Symlink,
    Other,
}

/// What can be compared without interpreting a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Content {
    None,
    Digest([u8; 32]),
    Link(PathBuf),
}

/// A git repository's externally visible refs and worktree registrations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitState {
    pub(crate) refs: Vec<u8>,
    pub(crate) worktrees: Vec<u8>,
}

/// A complete snapshot under a fixture root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Manifest {
    pub(crate) entries: BTreeMap<PathBuf, Entry>,
    pub(crate) git: BTreeMap<PathBuf, GitState>,
}

impl Manifest {
    /// Captures `root` without following links. `open_files` names paths that
    /// must not be reopened, such as the mode-000 legacy database; their
    /// already-open descriptors provide the digest instead.
    pub(crate) fn capture(
        root: &Path,
        open_files: &[(&Path, &File)],
        repositories: &[PathBuf],
        command_environment: &BTreeMap<OsString, OsString>,
    ) -> io::Result<Self> {
        let open_files = open_files
            .iter()
            .map(|(path, file)| ((*path).to_owned(), *file))
            .collect::<BTreeMap<_, _>>();
        let mut entries = BTreeMap::new();
        walk(root, root, &open_files, &mut entries)?;
        let mut git = BTreeMap::new();
        for repository in repositories {
            let relative = repository
                .strip_prefix(root)
                .unwrap_or(repository)
                .to_owned();
            git.insert(
                relative,
                GitState {
                    refs: git_output(
                        repository,
                        ["for-each-ref", "--format=%(refname) %(objectname)"],
                        command_environment,
                    )?,
                    worktrees: git_output(
                        repository,
                        ["worktree", "list", "--porcelain"],
                        command_environment,
                    )?,
                },
            );
        }
        Ok(Self { entries, git })
    }

    /// Every changed path outside `allowed` prefixes. Git snapshots are
    /// represented by their repository path.
    pub(crate) fn changes_outside(&self, after: &Self, allowed: &[PathBuf]) -> Vec<PathBuf> {
        let mut changed = BTreeSet::new();
        for path in self.entries.keys().chain(after.entries.keys()) {
            if self.entries.get(path) != after.entries.get(path) {
                changed.insert(path.clone());
            }
        }
        for path in self.git.keys().chain(after.git.keys()) {
            if self.git.get(path) != after.git.get(path) {
                changed.insert(path.clone());
            }
        }
        changed
            .into_iter()
            .filter(|path| !allowed.iter().any(|prefix| path.starts_with(prefix)))
            .collect()
    }
}

/// Records `path`, and everything under it, into `entries` by its path under
/// `root`, reading a file through its handle in `open_files` when it has one.
///
/// # Errors
///
/// Any filesystem read that fails.
fn walk(
    root: &Path,
    path: &Path,
    open_files: &BTreeMap<PathBuf, &File>,
    entries: &mut BTreeMap<PathBuf, Entry>,
) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    let file_type = metadata.file_type();
    let kind = if file_type.is_dir() {
        EntryKind::Directory
    } else if file_type.is_file() {
        EntryKind::File
    } else if file_type.is_symlink() {
        EntryKind::Symlink
    } else {
        EntryKind::Other
    };
    let content = match kind {
        EntryKind::File => open_files.get(path).map_or_else(
            || {
                File::open(path)
                    .and_then(|file| digest_open(&file, u64::MAX))
                    .map(Content::Digest)
            },
            |file| digest_open(file, metadata.len()).map(Content::Digest),
        )?,
        EntryKind::Symlink => Content::Link(fs::read_link(path)?),
        EntryKind::Directory | EntryKind::Other => Content::None,
    };
    entries.insert(
        path.strip_prefix(root).unwrap_or(path).to_owned(),
        Entry {
            kind,
            mode: metadata.mode(),
            inode: metadata.ino(),
            size: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            content,
        },
    );
    if file_type.is_dir() {
        let mut children = fs::read_dir(path)?
            .flatten()
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        children.sort();
        for child in children {
            walk(root, &child, open_files, entries)?;
        }
    }
    Ok(())
}

/// The SHA-256 of `file`'s first `size` bytes, or of all of it when it is
/// shorter, read at offsets so the handle's position stays where it is.
///
/// # Errors
///
/// The read that failed.
fn digest_open(file: &File, size: u64) -> io::Result<[u8; 32]> {
    let mut digest = Sha256::new();
    let mut offset = 0_u64;
    let mut buffer = [0_u8; 8192];
    while offset < size {
        let read = file.read_at(&mut buffer, offset)?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
        offset += u64::try_from(read)
            .map_err(|_| io::Error::other("a manifest read length does not fit u64"))?;
    }
    Ok(digest.finalize().into())
}

fn git_output<const N: usize>(
    repository: &Path,
    args: [&str; N],
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<Vec<u8>> {
    let mut command = Command::new("git");
    command
        .env_clear()
        .envs(environment)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(repository)
        .args(args);
    let output = command.output()?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(io::Error::other(format!(
            "git {} in {} failed: {}",
            display_args(command.get_args()),
            repository.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

fn display_args<'a>(args: impl Iterator<Item = &'a OsStr>) -> String {
    args.map(|arg| arg.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ")
}
