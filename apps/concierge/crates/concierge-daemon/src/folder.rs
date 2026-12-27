//! Turning a path a client sent into a Folder.

use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_core::{Folder, Project};
use concierge_protocol::{Failure, FailureKind};
use tokio::time::timeout;

/// How long a path gets to resolve. A Folder on a network mount that
/// stopped answering would otherwise hold up every later request on the
/// connection that sent it.
const PATIENCE: Duration = Duration::from_secs(5);

/// The Folder at `path`: an absolute path to a directory that exists,
/// resolved so the same directory always makes the same Folder.
pub(crate) async fn resolve(path: &Path) -> Result<Folder, Failure> {
    if !path.is_absolute() {
        return Err(invalid(format!(
            "A Folder needs an absolute path, and {} isn't one.",
            path.display()
        )));
    }
    let resolved = timeout(PATIENCE, real_directory(path))
        .await
        .map_err(|_| {
            invalid(format!(
                "{} didn't answer within {} seconds.",
                path.display(),
                PATIENCE.as_secs()
            ))
        })??;
    Folder::new(resolved).map_err(|error| invalid(error.to_string()))
}

/// Where the directory at `path` really is.
async fn real_directory(path: &Path) -> Result<PathBuf, Failure> {
    let resolved = tokio::fs::canonicalize(path).await.map_err(|error| {
        invalid(format!(
            "Couldn't find the Folder {}. ({error})",
            path.display()
        ))
    })?;
    let is_directory = tokio::fs::metadata(&resolved)
        .await
        .is_ok_and(|metadata| metadata.is_dir());
    if !is_directory {
        return Err(invalid(format!(
            "{} isn't a directory, so it can't be a Folder.",
            path.display()
        )));
    }
    Ok(resolved)
}

/// The paths a Folder to detach may be attached under: `path` as the
/// client wrote it, and where it resolves to when it still exists and
/// answers in time.
pub(crate) async fn candidates(path: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![path.to_owned()];
    if let Ok(Ok(resolved)) = timeout(PATIENCE, tokio::fs::canonicalize(path)).await
        && resolved != path
    {
        candidates.push(resolved);
    }
    candidates
}

/// The Folder among `attached` that one of `candidates` names.
pub(crate) fn find<'a>(attached: &'a [Folder], candidates: &[PathBuf]) -> Option<&'a Folder> {
    attached
        .iter()
        .find(|folder| candidates.iter().any(|path| folder.path() == path))
}

/// The Folder among `attached` that `path` names. Returns it.
///
/// # Errors
///
/// A path that names none is refused, saying it isn't one of `whose`
/// Folders.
pub(crate) async fn named(
    attached: &[Folder],
    path: &Path,
    whose: &str,
) -> Result<Folder, Failure> {
    one_of(attached, &candidates(path).await, path, whose)
}

/// The Folder among `attached` that one of `candidates` names, the ways a
/// client wrote `path`. Returns it. For a caller that found the candidates
/// before taking a lock, as looking for them waits on the disk.
///
/// # Errors
///
/// As [`named`].
pub(crate) fn one_of(
    attached: &[Folder],
    candidates: &[PathBuf],
    path: &Path,
    whose: &str,
) -> Result<Folder, Failure> {
    find(attached, candidates)
        .cloned()
        .ok_or_else(|| invalid(format!("{} isn't one of {whose} Folders.", path.display())))
}

/// The Folders among `attached` that `paths` name: those a new Task,
/// Project or Automation starts with read only (ADR 0093). A path that
/// names none is refused, as in [`named`].
pub(crate) async fn marked(
    attached: &[Folder],
    paths: &[PathBuf],
    whose: &str,
) -> Result<Vec<Folder>, Failure> {
    let mut marked = Vec::with_capacity(paths.len());
    for path in paths {
        marked.push(named(attached, path, whose).await?);
    }
    Ok(marked)
}

/// The Folders among a new Task's `own` and its `project`'s that `paths`
/// name, which it starts with read only (ADR 0093). An Automation's Runs
/// start the same way.
pub(crate) async fn marked_for_task(
    own: &[Folder],
    project: Option<&Project>,
    paths: &[PathBuf],
) -> Result<Vec<Folder>, Failure> {
    let reachable: Vec<Folder> = own
        .iter()
        .chain(project.map_or(&[][..], Project::folders))
        .cloned()
        .collect();
    marked(&reachable, paths, "the Task's or its Project's").await
}

/// The refusal of a request that `message` says is wrong. Returns the
/// [`Failure`].
pub(crate) fn invalid(message: String) -> Failure {
    Failure::new(FailureKind::InvalidRequest, message)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_core::Folder;
    use concierge_protocol::FailureKind;

    use super::{candidates, find, resolve};

    #[tokio::test]
    async fn a_folder_is_the_directory_a_path_resolves_to() {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().join("Taxes");
        std::fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, root.path().join("link")).unwrap();
        let canonical = std::fs::canonicalize(&real).unwrap();

        let folder = resolve(&root.path().join("link")).await.unwrap();

        assert_eq!(folder.path(), canonical);
    }

    #[tokio::test]
    async fn a_relative_missing_or_non_directory_path_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("notes.txt");
        std::fs::write(&file, "").unwrap();

        for path in [PathBuf::from("Taxes"), root.path().join("missing"), file] {
            let failure = resolve(&path).await.unwrap_err();
            assert_eq!(
                failure.kind,
                FailureKind::InvalidRequest,
                "{}",
                path.display()
            );
        }
    }

    #[tokio::test]
    async fn a_folder_that_is_gone_is_still_found_by_the_path_it_had() {
        let attached = [Folder::new("/gone/Taxes").unwrap()];

        let candidates = candidates(Path::new("/gone/Taxes")).await;

        assert_eq!(find(&attached, &candidates), Some(&attached[0]));
        assert_eq!(find(&attached, &[PathBuf::from("/gone/Bank")]), None);
    }
}
