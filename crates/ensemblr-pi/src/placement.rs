//! Where a Pi session's file goes on a Machine that didn't write it (phase
//! 16; Concierge ADR 0089): in the session's own
//! [`session_directory`](crate::session_directory), under the name it was
//! made with, `<time>_<id>.jsonl`, since Pi opens a session by its path.
//! These read the file system without an async runtime, for the daemons'
//! blocking file passes.

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_base::SessionId;
use ensemblr_harness::first_json_record;

/// How much of a session file's start is read for its header.
const HEADER_LIMIT: u64 = 64 * 1024;

/// What a session file is named after when its header has no time.
const EPOCH: &str = "1970-01-01T00:00:00.000Z";

/// The first JSON record of the session file at `path`, its header, looked for
/// in its first [`HEADER_LIMIT`] bytes.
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
    let header = first_record(path)?;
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

    use super::{find_session_file, session_file_name};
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
}
