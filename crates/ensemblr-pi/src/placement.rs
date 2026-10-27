//! Where a Pi session's file goes on a Machine that didn't write it (phase
//! 16; Concierge ADR 0089): in the session's own
//! [`session_directory`](crate::session_directory), under the name it was
//! made with, `<time>_<id>.jsonl`, since Pi opens a session by its path.
//! These read the file system without an async runtime, for the daemons'
//! blocking file passes.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ensemblr_base::SessionId;
use ensemblr_harness::{
    DiscoveryBudget, DiscoveryError, DiscoveryItem, bounded_directories, directory_entries,
    discover_for_cwd, first_json_record, sort_newest_first,
};

/// How much of a session file's start is read for its header.
const HEADER_LIMIT: u64 = 64 * 1024;

/// What a session file is named after when its header has no time.
const EPOCH: &str = "1970-01-01T00:00:00.000Z";

/// One resumable Pi session for a working directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredSession {
    /// Pi's session id, recorded in the session header and file name.
    pub id: SessionId,
    /// The session file. It is always a regular file, never a link.
    pub path: PathBuf,
    /// The file's modification time, for newest-first presentation.
    pub modified: SystemTime,
}

impl DiscoveryItem for DiscoveredSession {
    fn id(&self) -> SessionId {
        self.id
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn modified(&self) -> SystemTime {
        self.modified
    }
}

/// Finds Pi sessions whose header records `cwd`.
///
/// `pi_home` is explicit (normally `$PI_CODING_AGENT_DIR` or `~/.pi/agent`);
/// no environment variable or user default is read. The result is newest
/// first and then stable by id.
///
/// # Errors
///
/// Returns an error when `cwd` cannot be resolved or the sessions directory
/// exists but cannot be read. Missing stores yield an empty result.
pub fn sessions_for_cwd(pi_home: &Path, cwd: &Path) -> io::Result<Vec<DiscoveredSession>> {
    discover_for_cwd(cwd, |budget| sessions_by_cwd(pi_home, budget))
}

/// Indexes every Pi session by its canonical recorded CWD in one bounded
/// store walk.
///
/// # Errors
///
/// [`DiscoveryError`] when a directory cannot be read or the aggregate
/// limits are exceeded.
pub fn sessions_by_cwd(
    pi_home: &Path,
    budget: &mut DiscoveryBudget,
) -> Result<BTreeMap<PathBuf, Vec<DiscoveredSession>>, DiscoveryError> {
    let mut indexed = BTreeMap::<PathBuf, Vec<DiscoveredSession>>::new();
    for directory in bounded_directories(&pi_home.join("sessions"), budget)? {
        for entry in directory_entries(&directory)? {
            let Ok(kind) = entry.file_type() else {
                budget.visit(0)?;
                continue;
            };
            let metadata = entry.metadata().ok();
            budget.visit(
                metadata
                    .as_ref()
                    .filter(|_| kind.is_file())
                    .map_or(0, fs::Metadata::len),
            )?;
            if !kind.is_file() {
                continue;
            }
            let path = entry.path();
            let Some((id, recorded)) = session_header(&path) else {
                continue;
            };
            if !file_names_session(&path, id) {
                continue;
            }
            let Some(modified) = metadata.and_then(|metadata| metadata.modified().ok()) else {
                continue;
            };
            indexed
                .entry(recorded)
                .or_default()
                .push(DiscoveredSession { id, path, modified });
        }
    }
    for found in indexed.values_mut() {
        sort_newest_first(found);
    }
    Ok(indexed)
}

fn session_header(path: &Path) -> Option<(SessionId, PathBuf)> {
    let header = first_record(path)?;
    if header.get("type")?.as_str()? != "session" {
        return None;
    }
    let id = header.get("id")?.as_str()?.parse().ok()?;
    let cwd = Path::new(header.get("cwd")?.as_str()?);
    if !cwd.is_absolute() {
        return None;
    }
    let cwd = fs::canonicalize(cwd).ok()?;
    Some((id, cwd))
}

fn file_names_session(path: &Path, id: SessionId) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(&format!("_{id}.jsonl")))
}

fn first_record(path: &Path) -> Option<serde_json::Value> {
    first_json_record(path, HEADER_LIMIT)
}

/// The file Pi keeps `session` in, in its own `directory`: the newest
/// `<time>_<session>.jsonl` there, as [`session_file`](crate::session_file)
/// finds it. Links aren't looked through.
#[must_use]
pub fn find_session_file(directory: &Path, session: SessionId) -> Option<PathBuf> {
    let suffix = format!("_{session}.jsonl");
    fs::read_dir(directory)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(&suffix))
        .map(|entry| entry.path())
        // The time leads the name, so the newest sorts last.
        .max()
}

/// The name Pi gives the file of `session`, `<time>_<session>.jsonl` with
/// the `:` and `.` of the time as `-`, from the time in the session's
/// header, the first line of `first_part`. Without a header the time is
/// the Unix epoch.
#[must_use]
pub fn session_file_name(first_part: Option<&Path>, session: SessionId) -> String {
    let time = first_part
        .and_then(header_time)
        .unwrap_or_else(|| EPOCH.to_owned());
    format!("{}_{session}.jsonl", time.replace([':', '.'], "-"))
}

/// The `timestamp` of the Pi session header at the start of `path`, when it
/// holds nothing that could leave a file name.
fn header_time(path: &Path) -> Option<String> {
    let mut line = String::new();
    let file = File::open(path).ok()?;
    BufReader::new(file.take(HEADER_LIMIT))
        .read_line(&mut line)
        .ok()?;
    let header: serde_json::Value = serde_json::from_str(&line).ok()?;
    let time = header.get("timestamp")?.as_str()?;
    let safe = !time.is_empty()
        && time.len() <= 64
        && time.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, ':' | '.' | '-' | '+')
        });
    safe.then(|| time.to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use ensemblr_base::SessionId;

    use super::{find_session_file, session_file_name, sessions_for_cwd};
    use crate::session_directory;

    const ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

    #[test]
    fn a_session_put_back_keeps_the_name_its_header_gives_it() {
        let directory = tempfile::tempdir().unwrap();
        let session: SessionId = ID.parse().unwrap();
        let first = directory.path().join("part0");
        fs::write(
            &first,
            "{\"type\":\"session\",\"timestamp\":\"2026-10-26T09:15:00.123Z\"}\n{}\n",
        )
        .unwrap();
        let unsafe_header = directory.path().join("bad");
        fs::write(&unsafe_header, "{\"timestamp\":\"../../etc\"}\n").unwrap();

        assert_eq!(
            session_file_name(Some(&first), session),
            format!("2026-10-26T09-15-00-123Z_{ID}.jsonl")
        );
        assert_eq!(
            session_file_name(Some(&unsafe_header), session),
            format!("1970-01-01T00-00-00-000Z_{ID}.jsonl")
        );
        assert_eq!(
            session_file_name(None, session),
            format!("1970-01-01T00-00-00-000Z_{ID}.jsonl")
        );
    }

    #[test]
    fn the_newest_file_of_the_session_in_its_directory_is_found_and_a_link_isnt() {
        let home = tempfile::tempdir().unwrap();
        let session: SessionId = ID.parse().unwrap();
        let directory = session_directory(home.path(), session);
        fs::create_dir_all(&directory).unwrap();
        let older = directory.join(format!("2026-01-01T00-00-00-000Z_{ID}.jsonl"));
        let newer = directory.join(format!("2026-10-26T00-00-00-000Z_{ID}.jsonl"));
        fs::write(&older, "{}\n").unwrap();
        fs::write(&newer, "{}\n").unwrap();
        symlink(
            &older,
            directory.join(format!("2027-01-01T00-00-00-000Z_{ID}.jsonl")),
        )
        .unwrap();

        assert_eq!(find_session_file(&directory, session), Some(newer));
        assert_eq!(find_session_file(&home.path().join("none"), session), None);
    }

    #[test]
    fn sessions_match_their_bounded_header_and_never_follow_links() {
        let home = tempfile::tempdir().unwrap();
        let cwd = home.path().join("work");
        let elsewhere = home.path().join("elsewhere");
        fs::create_dir(&cwd).unwrap();
        fs::create_dir(&elsewhere).unwrap();
        let sessions = home.path().join("pi/sessions");
        let here_directory = sessions.join(format!("concierge-{ID}"));
        fs::create_dir_all(&here_directory).unwrap();
        let here = here_directory.join(format!("2026-10-27T01-00-00-000Z_{ID}.jsonl"));
        fs::write(&here, header(&cwd, ID)).unwrap();
        let other_id = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f";
        let other_directory = sessions.join(format!("concierge-{other_id}"));
        fs::create_dir(&other_directory).unwrap();
        fs::write(
            other_directory.join(format!("2026-10-27T02-00-00-000Z_{other_id}.jsonl")),
            header(&elsewhere, other_id),
        )
        .unwrap();
        fs::write(here_directory.join("malformed.jsonl"), "not json\n").unwrap();
        symlink(
            &here,
            here_directory
                .join("2026-10-27T03-00-00-000Z_0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70.jsonl"),
        )
        .unwrap();

        let found = sessions_for_cwd(&home.path().join("pi"), &cwd).unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id.to_string(), ID);
        assert_eq!(found[0].path, here);
    }

    fn header(cwd: &std::path::Path, id: &str) -> String {
        serde_json::json!({
            "type": "session",
            "id": id,
            "timestamp": "2026-10-27T01:00:00.000Z",
            "cwd": cwd,
        })
        .to_string()
            + "\n"
    }
}
