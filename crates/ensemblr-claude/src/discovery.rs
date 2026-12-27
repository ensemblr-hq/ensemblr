//! Claude Code transcripts already on this Machine, discovered without
//! starting Claude Code or changing its files.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ensemblr_base::SessionId;
use ensemblr_harness::{
    DiscoveryBudget, DiscoveryError, DiscoveryItem, directory_entries, first_json_record,
    index_directory, sort_newest_first,
};

/// Enough for Claude Code's first transcript record, without trusting an
/// unbounded line from a user-owned file.
const FIRST_RECORD_LIMIT: u64 = 64 * 1024;

/// One resumable Claude Code transcript for a working directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    /// Claude Code's session id, taken from the transcript file name.
    pub id: SessionId,
    /// The transcript file. It is always a regular file, never a link.
    pub path: PathBuf,
    /// The file's modification time, for newest-first presentation.
    pub modified: SystemTime,
}

impl DiscoveryItem for Transcript {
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

/// Indexes every Claude Code transcript under `claude_home`, Claude Code's
/// config folder, by its canonical recorded CWD in one store walk bounded by
/// `budget`.
///
/// # Errors
///
/// [`DiscoveryError`] when a directory cannot be read or the aggregate limits
/// are exceeded.
pub fn transcripts_by_cwd(
    claude_home: &Path,
    budget: &mut DiscoveryBudget,
) -> Result<BTreeMap<PathBuf, Vec<Transcript>>, DiscoveryError> {
    let projects = claude_home.join("projects");
    let mut indexed = BTreeMap::<PathBuf, Vec<Transcript>>::new();
    for project in directory_entries(&projects)? {
        let Ok(project_kind) = project.file_type() else {
            budget.visit(0)?;
            continue;
        };
        budget.visit(0)?;
        if !project_kind.is_dir() {
            continue;
        }
        index_directory(&project.path(), budget, &mut indexed, |path, modified| {
            let id = transcript_id(&path)?;
            let recorded = recorded_cwd(&path)?;
            Some((recorded, Transcript { id, path, modified }))
        })?;
    }
    for found in indexed.values_mut() {
        sort_newest_first(found);
    }
    Ok(indexed)
}

fn transcript_id(path: &Path) -> Option<SessionId> {
    (path.extension()? == "jsonl").then(|| path.file_stem()?.to_str()?.parse().ok())?
}

/// The canonical working directory the transcript at `path` records first,
/// or `None` when it records none that still exists.
fn recorded_cwd(path: &Path) -> Option<PathBuf> {
    let record = first_json_record(path, FIRST_RECORD_LIMIT)?;
    let cwd = Path::new(record.get("cwd")?.as_str()?);
    cwd.is_absolute().then(|| fs::canonicalize(cwd).ok())?
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use ensemblr_harness::discover_for_cwd;

    use super::transcripts_by_cwd;

    const HERE: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    const COLLISION: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f";

    #[test]
    fn transcripts_match_the_recorded_cwd_not_only_claudes_lossy_directory_name() {
        let fixture = tempfile::tempdir().unwrap();
        let cwd = fixture.path().join("a/b-c");
        let collision = fixture.path().join("a/b/c");
        fs::create_dir_all(&cwd).unwrap();
        fs::create_dir_all(&collision).unwrap();
        let projects = fixture.path().join("claude/projects/-a-b-c");
        fs::create_dir_all(&projects).unwrap();
        let here = projects.join(format!("{HERE}.jsonl"));
        fs::write(&here, record(&cwd)).unwrap();
        fs::write(
            projects.join(format!("{COLLISION}.jsonl")),
            record(&collision),
        )
        .unwrap();
        fs::write(projects.join("not-a-session.jsonl"), record(&cwd)).unwrap();
        fs::write(projects.join("malformed.jsonl"), "not json\n").unwrap();
        symlink(
            &here,
            projects.join("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70.jsonl"),
        )
        .unwrap();

        let found = discover_for_cwd(&cwd, |budget| {
            transcripts_by_cwd(&fixture.path().join("claude"), budget)
        })
        .unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id.to_string(), HERE);
        assert_eq!(found[0].path, here);
    }

    #[test]
    fn a_missing_claude_store_has_no_transcripts() {
        let fixture = tempfile::tempdir().unwrap();
        let cwd = fixture.path().join("work");
        fs::create_dir(&cwd).unwrap();

        assert_eq!(
            discover_for_cwd(&cwd, |budget| {
                transcripts_by_cwd(&fixture.path().join("claude"), budget)
            })
            .unwrap(),
            Vec::<super::Transcript>::new()
        );
    }

    fn record(cwd: &std::path::Path) -> String {
        serde_json::json!({"type": "user", "cwd": cwd}).to_string() + "\n"
    }
}
