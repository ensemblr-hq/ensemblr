//! Where Codex keeps a thread's rollout on this Machine (Concierge ADR
//! 0087): `rollout-<time>-<thread>.jsonl` in a date directory under
//! `$CODEX_HOME/sessions`. Codex finds a rollout by the thread id its name
//! ends with, wherever it is under `sessions`, so a rollout another Machine
//! wrote can be put back under the date its id was made (phase 16).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::DateTime;
use ensemblr_base::SessionId;

/// Where Codex keeps its rollouts, below its home directory.
const SESSIONS: &str = "sessions";

/// The directory under `codex_home` where Codex keeps its rollouts.
#[must_use]
pub fn sessions_directory(codex_home: &Path) -> PathBuf {
    codex_home.join(SESSIONS)
}

/// The rollout of `thread` under `sessions`: the one that is there, found
/// by the thread id its name ends with, else where one is put back.
#[must_use]
pub fn rollout_path(sessions: &Path, thread: SessionId) -> PathBuf {
    find_rollout(sessions, &thread.to_string())
        .unwrap_or_else(|| restored_rollout(sessions, thread))
}

/// The rollout in `sessions/<year>/<month>/<day>` whose name ends with
/// `-<thread>.jsonl`. Links aren't looked through.
#[must_use]
pub fn find_rollout(sessions: &Path, thread: &str) -> Option<PathBuf> {
    let suffix = format!("-{thread}.jsonl");
    day_directories(sessions).into_iter().find_map(|day| {
        fs::read_dir(day)
            .ok()?
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .find(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                name.starts_with("rollout-") && name.ends_with(&suffix)
            })
            .map(|entry| entry.path())
    })
}

/// Every rollout in `sessions/<year>/<month>/<day>`, by the thread id its
/// name ends with: `rollout-<time>-<thread>.jsonl`, the thread a 36-character
/// UUID. The first of a thread's files wins. Links aren't looked through.
#[must_use]
pub fn rollouts_by_thread(sessions: &Path) -> HashMap<String, PathBuf> {
    let mut found = HashMap::new();
    for day in day_directories(sessions) {
        for entry in fs::read_dir(day).into_iter().flatten().flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let thread = name
                .strip_prefix("rollout-")
                .and_then(|name| name.strip_suffix(".jsonl"))
                .and_then(|stem| stem.get(stem.len().checked_sub(37)?..))
                .and_then(|tail| tail.strip_prefix('-'));
            if let Some(thread) = thread {
                found
                    .entry(thread.to_owned())
                    .or_insert_with(|| entry.path());
            }
        }
    }
    found
}

/// Every `<year>/<month>/<day>` directory under `sessions`. Links aren't
/// looked through.
fn day_directories(sessions: &Path) -> Vec<PathBuf> {
    let directories = |parent: &Path| -> Vec<PathBuf> {
        fs::read_dir(parent)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect()
    };
    directories(sessions)
        .iter()
        .flat_map(|year| directories(year))
        .flat_map(|month| directories(&month))
        .collect()
}

/// Where a rollout of `thread` that isn't on this Machine is put: the date
/// is the one Codex gave it when its id (a `UUIDv7`) was made, or the Unix
/// epoch when the id has no time.
#[must_use]
pub fn restored_rollout(sessions: &Path, thread: SessionId) -> PathBuf {
    let uuid = thread.uuid();
    let made = uuid
        .get_timestamp()
        .filter(|_| uuid.get_version_num() == 7)
        .and_then(|timestamp| {
            let (seconds, _) = timestamp.to_unix();
            DateTime::from_timestamp(i64::try_from(seconds).ok()?, 0)
        })
        .unwrap_or(DateTime::UNIX_EPOCH);
    sessions
        .join(made.format("%Y/%m/%d").to_string())
        .join(format!(
            "rollout-{}-{thread}.jsonl",
            made.format("%Y-%m-%dT%H-%M-%S")
        ))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use ensemblr_base::SessionId;

    use super::{
        find_rollout, restored_rollout, rollout_path, rollouts_by_thread, sessions_directory,
    };

    fn thread(text: &str) -> SessionId {
        text.parse().unwrap()
    }

    #[test]
    fn a_rollout_not_here_is_put_back_under_the_date_its_id_was_made() {
        // 0x0192f2a07c1e ms is 2024-11-03T15:24:16Z.
        let id = thread("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e");
        let sessions = sessions_directory(Path::new("/home/ada/.codex"));

        assert_eq!(
            restored_rollout(&sessions, id),
            Path::new("/home/ada/.codex/sessions/2024/11/03")
                .join(format!("rollout-2024-11-03T15-24-16-{id}.jsonl"))
        );
        let undated = thread("6f9619ff-8b86-4d01-b42d-00cf4fc964ff");
        assert_eq!(
            restored_rollout(&sessions, undated),
            sessions
                .join("1970/01/01")
                .join(format!("rollout-1970-01-01T00-00-00-{undated}.jsonl"))
        );
    }

    #[test]
    fn a_rollout_that_is_here_is_found_by_its_thread_wherever_its_date_is() {
        let home = tempfile::tempdir().unwrap();
        let sessions = sessions_directory(home.path());
        let id = thread("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e");
        let day = sessions.join("2026/10/26");
        fs::create_dir_all(&day).unwrap();
        let rollout = day.join(format!("rollout-2026-10-26T09-00-00-{id}.jsonl"));
        fs::write(&rollout, "{}\n").unwrap();
        fs::write(day.join("rollout-other.jsonl"), "{}\n").unwrap();

        assert_eq!(
            find_rollout(&sessions, &id.to_string()),
            Some(rollout.clone())
        );
        assert_eq!(rollout_path(&sessions, id), rollout);
        assert_eq!(find_rollout(&sessions, "nobody"), None);
    }

    #[test]
    fn every_rollout_is_found_by_its_thread_ignoring_other_files_and_directories() {
        let home = tempfile::tempdir().unwrap();
        let sessions = sessions_directory(home.path());
        let one = thread("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e");
        let two = thread("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f");
        let day = sessions.join("2026/10/26");
        let other_day = sessions.join("2026/10/27");
        fs::create_dir_all(&day).unwrap();
        fs::create_dir_all(&other_day).unwrap();
        let first = day.join(format!("rollout-2026-10-26T09-00-00-{one}.jsonl"));
        let second = other_day.join(format!("rollout-2026-10-27T09-00-00-{two}.jsonl"));
        fs::write(&first, "{}\n").unwrap();
        fs::write(&second, "{}\n").unwrap();
        fs::write(day.join(format!("notes-{one}.jsonl")), "{}\n").unwrap();
        fs::create_dir(day.join(format!("rollout-2026-10-26T10-00-00-{two}.jsonl"))).unwrap();

        let found = rollouts_by_thread(&sessions);

        assert_eq!(found.len(), 2);
        assert_eq!(found.get(&one.to_string()), Some(&first));
        assert_eq!(found.get(&two.to_string()), Some(&second));
    }
}
