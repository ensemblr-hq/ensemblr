//! The three-way merge that publishes the root checkout's stranded
//! `.ensemblr/settings.toml` edits onto a live Workspace (phase 15 §2.6;
//! Ensemblr 0.2 ADR 0070, fresh code).
//!
//! Base is `HEAD`'s text in the root checkout, theirs the checkout's
//! working copy, ours the Workspace's file; `git merge-file -p` merges
//! them. A preview's token hashes everything the merge was made from: the
//! checkout's `HEAD`, its staged entry and status for the file, and both
//! files' bytes, so publishing refuses once any of them moved. A conflict
//! leaves both files as they are.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Path, PathBuf};

use ensemblr_core::settings::{self, FILE, SCHEMA_LINE};
use ensemblr_core::{DiagnosticCode, ProjectId, WorkspaceId};
use ensemblr_protocol::settings::{DiffLine, DiffLineKind, MergeToken};
use ensemblr_protocol::{Failure, GitCommand};

use crate::config::Config;
use crate::files;
use crate::git::cli::git;

/// What a merge is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Inputs {
    /// `git rev-parse HEAD` in the checkout.
    head: String,
    /// `git ls-files --stage` of the file: its staged entries.
    staged: String,
    /// `git status --porcelain` of the file.
    status: String,
    /// `HEAD`'s text; empty when `HEAD` has none.
    base: Vec<u8>,
    /// The checkout's working copy; `None` when there is none.
    theirs: Option<Vec<u8>>,
    /// The Workspace's file; `None` when there is none.
    ours: Option<Vec<u8>>,
    /// Where the Workspace's file is.
    ours_path: PathBuf,
}

impl Inputs {
    /// Reads them from the checkout at `root` and the worktree at
    /// `worktree`.
    pub(super) async fn read(
        config: &Config,
        root: &Path,
        worktree: &Path,
    ) -> Result<Self, Failure> {
        // `HEAD` resolved once: the size checked, the text read and the
        // token are all of that one commit, whatever moves `HEAD` meanwhile.
        let head = text(run(config, root, &["rev-parse", "--verify", "HEAD"]).await?)
            .trim()
            .to_owned();
        let base = if head.is_empty() {
            None
        } else {
            let show = format!("{head}:{FILE}");
            // Bounded as the working copies are: `git show` buffers it whole.
            let size = text(run(config, root, &["cat-file", "-s", &show]).await?);
            if size
                .trim()
                .parse::<u64>()
                .is_ok_and(|size| size > files::SMALL_FILE_MAX)
            {
                return Err(Failure::SettingsUnparseable {
                    path: root.join(FILE),
                });
            }
            run(config, root, &["show", &show]).await?
        };
        Ok(Self {
            head,
            staged: text(run(config, root, &["ls-files", "--stage", "--", FILE]).await?),
            status: status(config, root).await?,
            base: base.unwrap_or_default(),
            theirs: read_file(&root.join(FILE))?,
            ours: read_file(&worktree.join(FILE))?,
            ours_path: worktree.join(FILE),
        })
    }

    /// The checkout's file has edits `HEAD` doesn't: stranded there.
    pub(super) fn stranded(&self) -> bool {
        !self.status.trim().is_empty()
    }

    /// It is staged or conflicted, so the checkout's copy can't be put
    /// back without losing what the index holds.
    pub(super) fn staged_or_conflicted(&self) -> bool {
        self.status.lines().any(|line| {
            line.chars()
                .next()
                .is_some_and(|index| !matches!(index, ' ' | '?'))
        })
    }

    /// The token naming a merge of these into `workspace` of `project`.
    pub(super) fn token(&self, project: ProjectId, workspace: WorkspaceId) -> MergeToken {
        let mut hasher = DefaultHasher::new();
        (
            &self.head,
            &self.staged,
            &self.status,
            &self.theirs,
            &self.ours,
        )
            .hash(&mut hasher);
        MergeToken(format!("{project}.{workspace}.{:016x}", hasher.finish()))
    }

    /// The Workspace's file as it is.
    pub(super) fn ours(&self) -> &[u8] {
        self.ours.as_deref().unwrap_or_default()
    }

    /// Whether the Workspace's file still holds what was read: an edit
    /// saved while the merge ran makes the merge stale.
    pub(super) fn ours_unchanged(&self) -> Result<bool, Failure> {
        Ok(read_file(&self.ours_path)? == self.ours)
    }

    /// The checkout's working copy as it is.
    pub(super) fn theirs(&self) -> &[u8] {
        self.theirs.as_deref().unwrap_or_default()
    }
}

/// `git status` of the checkout's settings file.
async fn status(config: &Config, root: &Path) -> Result<String, Failure> {
    Ok(text(
        run(config, root, &["status", "--porcelain=v1", "--", FILE]).await?,
    ))
}

/// Whether the checkout's file is stranded, from its status alone: the
/// settings view reads neither file's bytes for it.
pub(super) async fn stranded(config: &Config, root: &Path) -> Result<bool, Failure> {
    Ok(!status(config, root).await?.trim().is_empty())
}

/// Whether the settings reader would ignore `bytes`: too big, not UTF-8,
/// or not TOML.
fn unreadable(bytes: &[u8]) -> bool {
    let small = u64::try_from(bytes.len()).is_ok_and(|len| len <= files::SMALL_FILE_MAX);
    let parses = std::str::from_utf8(bytes).is_ok_and(|text| {
        !settings::parse(text)
            .diagnostics
            .iter()
            .any(|diagnostic| matches!(diagnostic.code, DiagnosticCode::Unparseable { .. }))
    });
    !(small && parses)
}

/// The Project and Workspace a token names; `None` for one this daemon
/// didn't make.
pub(super) fn parse_token(token: &MergeToken) -> Option<(ProjectId, WorkspaceId)> {
    let mut parts = token.0.split('.');
    let project = parts.next()?.parse().ok()?;
    let workspace = parts.next()?.parse().ok()?;
    (parts.next().is_some() && parts.next().is_none()).then_some((project, workspace))
}

/// What merging gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Merged {
    /// The Workspace's file already holds every edit.
    Nothing,
    /// The new text of the Workspace's file.
    Clean(Vec<u8>),
    /// This many conflicts.
    Conflicted(u32),
}

/// Merges `inputs` with `git merge-file`, in a folder under `scratch`
/// that it removes again.
///
/// # Errors
///
/// `settings_unparseable` when the Workspace's file doesn't parse: it is
/// never overwritten (ADR 0107).
pub(super) async fn merge(
    config: &Config,
    scratch: &Path,
    inputs: &Inputs,
) -> Result<Merged, Failure> {
    if inputs.ours.is_some() && unreadable(inputs.ours()) {
        return Err(Failure::SettingsUnparseable {
            path: inputs.ours_path.clone(),
        });
    }
    let dir = scratch.join(format!("merge-{}", uuid::Uuid::now_v7()));
    let files = [
        ("ours", inputs.ours()),
        ("base", &inputs.base[..]),
        ("theirs", inputs.theirs()),
    ];
    let written = std::fs::create_dir_all(&dir).and_then(|()| {
        files
            .iter()
            .try_for_each(|(name, bytes)| std::fs::write(dir.join(name), bytes))
    });
    let merged = match written {
        Ok(()) => merge_file(config, &dir).await,
        Err(error) => {
            tracing::warn!(%error, "couldn't stage the settings merge");
            Err(Failure::Internal)
        }
    };
    let _gone = std::fs::remove_dir_all(&dir);
    let (status, text) = merged?;
    match status {
        Some(0) => {
            let text = keep_schema_line(inputs.ours(), text);
            // A clean textual merge can still be broken TOML (two disjoint
            // `[scripts]` tables), or too big for the reader: a conflict.
            if unreadable(&text) {
                return Ok(Merged::Conflicted(1));
            }
            Ok(if text == inputs.ours() {
                Merged::Nothing
            } else {
                Merged::Clean(text)
            })
        }
        Some(count @ 1..=127) => Ok(Merged::Conflicted(count.unsigned_abs())),
        status => {
            tracing::warn!(?status, "git merge-file failed");
            Err(Failure::GitFailed {
                command: GitCommand::Read,
                status,
            })
        }
    }
}

async fn merge_file(config: &Config, dir: &Path) -> Result<(Option<i32>, Vec<u8>), Failure> {
    let mut command = git(config, dir, &[]);
    command.args(["merge-file", "-p", "ours", "base", "theirs"]);
    let output = command.output().await.map_err(|error| {
        tracing::warn!(%error, "couldn't start git merge-file");
        Failure::GitFailed {
            command: GitCommand::Read,
            status: None,
        }
    })?;
    Ok((output.status.code(), output.stdout))
}

/// `merged`, starting with the `#:schema` line `ours` starts with (ADR
/// 0107), when the merge lost it.
fn keep_schema_line(ours: &[u8], merged: Vec<u8>) -> Vec<u8> {
    let prefix = SCHEMA_LINE.split(' ').next().unwrap_or(SCHEMA_LINE);
    let first = |bytes: &[u8]| {
        bytes
            .split(|byte| *byte == b'\n')
            .next()
            .filter(|line| line.starts_with(prefix.as_bytes()))
            .map(<[u8]>::to_vec)
    };
    match (first(ours), first(&merged)) {
        (Some(line), None) => [line, b"\n".to_vec(), merged].concat(),
        _ => merged,
    }
}

/// Runs a read in `dir`: its output, or `None` when git says there is no
/// such thing.
async fn run(config: &Config, dir: &Path, args: &[&str]) -> Result<Option<Vec<u8>>, Failure> {
    let mut command = git(config, dir, &[]);
    command.args(args);
    let output = command.output().await.map_err(|error| {
        tracing::warn!(%error, "couldn't start git");
        Failure::GitFailed {
            command: GitCommand::Read,
            status: None,
        }
    })?;
    Ok(output.status.success().then_some(output.stdout))
}

/// Removes `root`'s untracked settings file (already gone is success),
/// never through a link: its folder is opened without following one, and
/// the file unlinked inside that descriptor. `.ensemblr` is the one
/// component below the checkout, so no link anywhere is followed.
fn remove_untracked(root: &Path) -> std::io::Result<()> {
    use rustix::fs::{AtFlags, Mode, OFlags};
    use rustix::io::Errno;

    let file = Path::new(FILE);
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Err(std::io::Error::other("the settings file has no folder"));
    };
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let dir = match rustix::fs::open(root.join(folder), flags, Mode::empty()) {
        Ok(dir) => dir,
        Err(Errno::NOENT) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    match rustix::fs::unlinkat(&dir, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn text(bytes: Option<Vec<u8>>) -> String {
    String::from_utf8_lossy(&bytes.unwrap_or_default()).into_owned()
}

/// The settings file at `path`, bounded as every repository file is: a
/// file that isn't regular or is too big can't be merged.
fn read_file(path: &Path) -> Result<Option<Vec<u8>>, Failure> {
    match files::read_small(path, files::SMALL_FILE_MAX) {
        Ok(Some(bytes)) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(None) | Err(_) => Err(Failure::SettingsUnparseable {
            path: path.to_owned(),
        }),
    }
}

/// Restores the checkout's file to `HEAD`'s; when `HEAD` has none, removes
/// the file (already gone is success).
pub(super) async fn restore(config: &Config, root: &Path) -> Result<(), Failure> {
    // Absent only by a tree that was read: a lookup that failed is an
    // error, never a reason to remove the file.
    let listed = run(
        config,
        root,
        &["ls-tree", "--name-only", "HEAD", "--", FILE],
    )
    .await?
    .ok_or(Failure::GitFailed {
        command: GitCommand::Read,
        status: None,
    })?;
    if listed.trim_ascii().is_empty() {
        return remove_untracked(root).map_err(|error| {
            tracing::warn!(%error, "couldn't remove the untracked settings file");
            Failure::Internal
        });
    }
    let mut command = git(config, root, &[]);
    command.args(["restore", "--source=HEAD", "--worktree", "--", FILE]);
    let output = command.output().await.map_err(|error| {
        tracing::warn!(%error, "couldn't start git restore");
        Failure::GitFailed {
            command: GitCommand::Restore,
            status: None,
        }
    })?;
    if output.status.success() {
        Ok(())
    } else {
        tracing::warn!(stderr = %String::from_utf8_lossy(&output.stderr).trim(), "git restore failed");
        Err(Failure::GitFailed {
            command: GitCommand::Restore,
            status: output.status.code(),
        })
    }
}

/// Keeps a copy of `bytes`, the side about to change, under
/// `<data>/settings-snapshots/<project>/<utc>-<side>.toml`: the path.
pub(super) fn snapshot(
    data: &Path,
    project: ProjectId,
    side: &str,
    bytes: &[u8],
) -> Result<PathBuf, Failure> {
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
    let dir = data.join("settings-snapshots").join(project.to_string());
    let path = dir.join(format!("{stamp}-{side}.toml"));
    std::fs::create_dir_all(&dir)
        .and_then(|()| files::write_atomic(&path, bytes))
        .map_err(|error| {
            tracing::warn!(%error, path = %path.display(), "couldn't keep the settings snapshot");
            Failure::Internal
        })?;
    Ok(path)
}

/// The lines from `before` to `after`, by phase 10's line diff
/// (histogram, as review's).
pub(super) fn diff(before: &[u8], after: &[u8]) -> Vec<DiffLine> {
    let (old_text, new_text) = (
        String::from_utf8_lossy(before),
        String::from_utf8_lossy(after),
    );
    let old: Vec<&str> = old_text.lines().collect();
    let new: Vec<&str> = new_text.lines().collect();
    let lines = |kind, from: &[&str], range: std::ops::Range<usize>| {
        from.get(range)
            .unwrap_or_default()
            .iter()
            .map(move |text| DiffLine {
                kind,
                text: (*text).to_owned(),
            })
            .collect::<Vec<_>>()
    };
    let index = |line: u32| usize::try_from(line).unwrap_or(usize::MAX);
    let span = |range: std::ops::Range<u32>| index(range.start)..index(range.end);
    let (mut out, mut at) = (Vec::new(), 0);
    for hunk in crate::stats::side::hunks(old_text.as_bytes(), new_text.as_bytes()) {
        let (gone, came) = (span(hunk.old), span(hunk.new));
        out.extend(lines(DiffLineKind::Context, &old, at..gone.start));
        out.extend(lines(DiffLineKind::Removed, &old, gone.clone()));
        out.extend(lines(DiffLineKind::Added, &new, came));
        at = gone.end;
    }
    out.extend(lines(DiffLineKind::Context, &old, at..old.len()));
    out
}

#[cfg(test)]
mod tests {
    use ensemblr_protocol::settings::DiffLineKind;

    use super::{diff, keep_schema_line, remove_untracked};

    #[test]
    fn a_diff_marks_what_was_added_and_removed() {
        let kinds: Vec<(DiffLineKind, String)> = diff(b"a\nb\nc\n", b"a\nc\nd\n")
            .into_iter()
            .map(|line| (line.kind, line.text))
            .collect();

        assert_eq!(
            kinds,
            [
                (DiffLineKind::Context, "a".to_owned()),
                (DiffLineKind::Removed, "b".to_owned()),
                (DiffLineKind::Context, "c".to_owned()),
                (DiffLineKind::Added, "d".to_owned()),
            ]
        );
    }

    #[test]
    fn the_schema_line_is_kept_when_the_merge_drops_it() {
        let ours = b"#:schema https://www.ensemblr.dev/schemas/settings.schema.json\n[scripts]\n";

        assert_eq!(
            keep_schema_line(ours, b"[scripts]\n".to_vec()),
            ours.to_vec()
        );
        assert_eq!(keep_schema_line(ours, ours.to_vec()), ours.to_vec());
        assert_eq!(
            keep_schema_line(b"[x]\n", b"[y]\n".to_vec()),
            b"[y]\n".to_vec()
        );
    }

    #[test]
    fn an_edit_saved_while_merging_makes_the_merge_stale() {
        let dir = tempfile::tempdir().unwrap();
        let ours_path = dir.path().join("settings.toml");
        std::fs::write(&ours_path, b"[scripts]\n").unwrap();
        let inputs = super::Inputs {
            head: String::new(),
            staged: String::new(),
            status: String::new(),
            base: Vec::new(),
            theirs: None,
            ours: Some(b"[scripts]\n".to_vec()),
            ours_path: ours_path.clone(),
        };
        assert!(inputs.ours_unchanged().unwrap());

        std::fs::write(&ours_path, b"[scripts]\nsetup = \"a\"\n").unwrap();

        assert!(!inputs.ours_unchanged().unwrap());
    }

    #[test]
    fn an_untracked_settings_file_is_removed_but_never_through_a_linked_folder() {
        let (root, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let shared = outside.path().join("settings.toml");
        std::fs::write(&shared, "kept").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join(".ensemblr")).unwrap();

        assert!(remove_untracked(root.path()).is_err());
        assert!(shared.exists());

        let plain = tempfile::tempdir().unwrap();
        assert!(remove_untracked(plain.path()).is_ok(), "no folder, no file");
        std::fs::create_dir(plain.path().join(".ensemblr")).unwrap();
        std::fs::write(plain.path().join(super::FILE), "gone").unwrap();
        remove_untracked(plain.path()).unwrap();
        assert!(!plain.path().join(super::FILE).exists());
    }
}
