//! The files a Muse Session moves between Machines with: `session.jsonl` and
//! each subagent's.
//!
//! The data folder `data` is the `XDG_DATA_HOME` Muse ran with, so its
//! sessions are under `data/muse/sessions/<year>/<month>/<day>/<id>/`. The
//! agent can write below `data`, so nothing here follows a link.

use std::fs::{self, FileType};
use std::io;
use std::path::{Path, PathBuf};

use ensemblr_base::SessionId;

/// The log each session and subagent writes.
const LOG: &str = "session.jsonl";

/// The folder of a session's subagents.
const SUBAGENTS: &str = "subagent";

/// The folder of every session below the data folder `data`.
fn sessions_directory(data: &Path) -> PathBuf {
    data.join("muse").join("sessions")
}

/// The type of what is at `path`, a link's own, or `None` when nothing is.
///
/// # Errors
///
/// The I/O error of looking at it.
fn kind(path: &Path) -> io::Result<Option<FileType>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata.file_type())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The names of the real folders in `directory`, sorted; none when it is
/// missing or no real folder itself.
///
/// # Errors
///
/// The I/O error of reading it.
fn folders(directory: &Path) -> io::Result<Vec<String>> {
    if !kind(directory)?.is_some_and(|kind| kind.is_dir()) {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Ok(name) = entry.file_name().into_string()
        {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// The folder of session `id` below `sessions`, as its path relative to it.
///
/// Every date is searched: a fork's id names none.
///
/// # Errors
///
/// The I/O error of reading the folders.
fn session_folder(sessions: &Path, id: &str) -> io::Result<Option<PathBuf>> {
    for year in folders(sessions)? {
        for month in folders(&sessions.join(&year))? {
            for day in folders(&sessions.join(&year).join(&month))? {
                if !names_a_log(&[&year, &month, &day, id, LOG], id) {
                    continue;
                }
                let folder = Path::new(&year).join(&month).join(day).join(id);
                if kind(&sessions.join(&folder))?.is_some_and(|kind| kind.is_dir()) {
                    return Ok(Some(folder));
                }
            }
        }
    }
    Ok(None)
}

/// The files of session `id` under the data folder `data`, as (path below
/// `sessions/`, path on disk): its log first, then each subagent's. Links are
/// left out. None when the session has no log.
///
/// # Errors
///
/// The I/O error of reading the folders.
pub fn session_files(data: &Path, id: SessionId) -> io::Result<Vec<(PathBuf, PathBuf)>> {
    for folder in [data.join("muse"), sessions_directory(data)] {
        if !kind(&folder)?.is_some_and(|kind| kind.is_dir()) {
            return Ok(Vec::new());
        }
    }
    let sessions = sessions_directory(data);
    let Some(folder) = session_folder(&sessions, &id.to_string())? else {
        return Ok(Vec::new());
    };
    let subagents = folder.join(SUBAGENTS);
    let children = folders(&sessions.join(&subagents))?;
    let logs = std::iter::once(folder.join(LOG)).chain(
        children
            .into_iter()
            .map(|child| subagents.join(child).join(LOG)),
    );
    let mut files = Vec::new();
    for relative in logs {
        let path = sessions.join(&relative);
        if kind(&path)?.is_some_and(|kind| kind.is_file())
            && restored_file(data, id, &relative).is_some()
        {
            files.push((relative, path));
        } else if files.is_empty() {
            break;
        }
    }
    Ok(files)
}

/// Whether `text` is `length` ASCII digits.
fn digits(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether `parts` name a log of session `id` below `sessions/`.
fn names_a_log(parts: &[&str], id: &str) -> bool {
    let [year, month, day, session, rest @ ..] = parts else {
        return false;
    };
    let dated = digits(year, 4) && digits(month, 2) && digits(day, 2);
    let log = match rest {
        [log] => *log == LOG,
        [subagents, child, log] => {
            *subagents == SUBAGENTS
                && *log == LOG
                && child
                    .parse::<SessionId>()
                    .is_ok_and(|parsed| parsed.to_string() == *child)
        }
        _ => false,
    };
    dated && *session == id && log
}

/// Where a file of session `id` named by `relative` goes under `data`, or
/// `None` for a name that isn't one, or whose place goes through a link or
/// something else in the way.
#[must_use]
pub fn restored_file(data: &Path, id: SessionId, relative: &Path) -> Option<PathBuf> {
    let parts: Vec<&str> = relative.to_str()?.split('/').collect();
    if !names_a_log(&parts, &id.to_string()) {
        return None;
    }
    let mut path = data.to_owned();
    let names: Vec<&str> = ["muse", "sessions"].into_iter().chain(parts).collect();
    for (index, name) in names.iter().enumerate() {
        path.push(name);
        let last = index + 1 == names.len();
        match kind(&path) {
            Ok(None) => {}
            Ok(Some(found)) if (last && found.is_file()) || (!last && found.is_dir()) => {}
            _ => return None,
        }
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use ensemblr_base::SessionId;

    use super::{restored_file, session_files};

    const ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    const CHILD: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f";

    /// Returns the fixture Session id.
    fn id() -> SessionId {
        ID.parse().unwrap()
    }

    /// Creates a fixture log at `path`, making its parent folders.
    fn write(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "{}\n").unwrap();
    }

    /// Returns the collected fixture log paths relative to `data` sessions.
    fn relatives(data: &Path) -> Vec<PathBuf> {
        session_files(data, id())
            .unwrap()
            .into_iter()
            .map(|(relative, _)| relative)
            .collect()
    }

    #[test]
    fn a_sessions_log_and_each_subagents_are_its_files() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join("muse/sessions/2026/12/31").join(ID);
        write(&folder.join("session.jsonl"));
        write(&folder.join("subagent").join(CHILD).join("session.jsonl"));
        write(&folder.join("tool-outputs/spool"));
        write(&folder.join("session.peer-history.index"));

        assert_eq!(
            relatives(data.path()),
            [
                PathBuf::from(format!("2026/12/31/{ID}/session.jsonl")),
                PathBuf::from(format!("2026/12/31/{ID}/subagent/{CHILD}/session.jsonl")),
            ]
        );
    }

    #[test]
    fn discovery_only_emits_paths_restore_accepts() {
        let data = tempfile::tempdir().unwrap();
        let sessions = data.path().join("muse/sessions");
        write(&sessions.join(format!("000/01/01/{ID}/session.jsonl")));
        let folder = sessions.join(format!("2026/12/31/{ID}"));
        write(&folder.join("session.jsonl"));
        write(&folder.join("subagent/not-a-session/session.jsonl"));
        write(&folder.join(format!("subagent/{CHILD}/session.jsonl")));
        let files = session_files(data.path(), id()).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(
            files[0].0,
            PathBuf::from(format!("2026/12/31/{ID}/session.jsonl"))
        );
        for (relative, path) in files {
            assert_eq!(restored_file(data.path(), id(), &relative), Some(path));
        }
    }

    #[test]
    fn linked_logs_and_folders_are_left_out() {
        let data = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(&outside.path().join("session.jsonl"));
        let day = data.path().join("muse/sessions/2026/12/31");
        fs::create_dir_all(&day).unwrap();
        symlink(outside.path(), day.join(ID)).unwrap();
        assert_eq!(relatives(data.path()), Vec::<PathBuf>::new());

        fs::remove_file(day.join(ID)).unwrap();
        write(&day.join(ID).join("session.jsonl"));
        fs::create_dir_all(day.join(ID).join("subagent").join(CHILD)).unwrap();
        symlink(
            outside.path().join("session.jsonl"),
            day.join(ID)
                .join("subagent")
                .join(CHILD)
                .join("session.jsonl"),
        )
        .unwrap();
        assert_eq!(relatives(data.path()).len(), 1);
    }

    #[test]
    fn only_a_log_of_this_session_is_put_back() {
        let data = Path::new("/nowhere/data");
        for name in [
            format!("2026/12/31/{ID}/session.jsonl"),
            format!("1970/01/01/{ID}/subagent/{CHILD}/session.jsonl"),
        ] {
            assert_eq!(
                restored_file(data, id(), Path::new(&name)),
                Some(data.join("muse/sessions").join(&name)),
                "{name}"
            );
        }
        for name in [
            format!("2026/12/31/{CHILD}/session.jsonl"),
            format!("2026/12/31/{ID}/other.jsonl"),
            format!("2026/12/31/{ID}/subagent/../session.jsonl"),
            format!("../12/31/{ID}/session.jsonl"),
            format!("/2026/12/31/{ID}/session.jsonl"),
            format!("2026//31/{ID}/session.jsonl"),
            String::new(),
        ] {
            assert_eq!(restored_file(data, id(), Path::new(&name)), None, "{name}");
        }
    }

    #[test]
    fn nothing_is_put_back_through_a_link() {
        let data = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let name = PathBuf::from(format!("2026/12/31/{ID}/session.jsonl"));
        fs::create_dir_all(data.path().join("muse/sessions")).unwrap();
        symlink(outside.path(), data.path().join("muse/sessions/2026")).unwrap();

        assert_eq!(restored_file(data.path(), id(), &name), None);
    }
}
