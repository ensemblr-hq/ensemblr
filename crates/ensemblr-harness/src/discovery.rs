//! Shared mechanics and bounds for scanning user-owned Harness Session stores.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ensemblr_base::SessionId;

/// Aggregate bounds for one complete Harness store scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryLimits {
    /// Directory entries visited, including directories and ignored files.
    pub entries: u64,
    /// Aggregate bytes of regular candidate files.
    pub bytes: u64,
}

impl DiscoveryLimits {
    /// No practical bound, for the existing per-CWD compatibility helpers.
    pub const UNBOUNDED: Self = Self {
        entries: u64::MAX,
        bytes: u64::MAX,
    };
}

/// Which aggregate bound a Harness store exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DiscoveryOverflow {
    /// Too many directory entries.
    #[error("the Harness store exceeds its {limit}-entry limit")]
    Entries {
        /// The configured maximum.
        limit: u64,
    },
    /// Too many aggregate candidate-file bytes.
    #[error("the Harness store exceeds its {limit}-byte limit")]
    Bytes {
        /// The configured maximum.
        limit: u64,
    },
}

/// Why a bounded Harness discovery could not finish.
#[derive(Debug, thiserror::Error)]
pub enum DiscoveryError {
    /// A store directory could not be read.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// An aggregate bound was exceeded.
    #[error(transparent)]
    Overflow(#[from] DiscoveryOverflow),
}

/// The ordering facts every discovered Harness Session exposes.
pub trait DiscoveryItem {
    /// Its Harness-specific Session id.
    fn id(&self) -> SessionId;
    /// The regular file that holds it.
    fn path(&self) -> &Path;
    /// The file modification time used for newest-first presentation.
    fn modified(&self) -> SystemTime;
}

/// The counters for one complete store walk.
#[derive(Debug)]
pub struct DiscoveryBudget {
    limits: DiscoveryLimits,
    entries: u64,
    bytes: u64,
}

impl DiscoveryBudget {
    /// Starts an empty budget.
    #[must_use]
    pub const fn new(limits: DiscoveryLimits) -> Self {
        Self {
            limits,
            entries: 0,
            bytes: 0,
        }
    }

    /// Accounts for one entry and its regular-file bytes.
    ///
    /// # Errors
    ///
    /// [`DiscoveryOverflow`] when either aggregate limit would be exceeded.
    pub fn visit(&mut self, bytes: u64) -> Result<(), DiscoveryOverflow> {
        self.entries = self
            .entries
            .checked_add(1)
            .ok_or(DiscoveryOverflow::Entries {
                limit: self.limits.entries,
            })?;
        self.bytes = self
            .bytes
            .checked_add(bytes)
            .ok_or(DiscoveryOverflow::Bytes {
                limit: self.limits.bytes,
            })?;
        if self.entries > self.limits.entries {
            return Err(DiscoveryOverflow::Entries {
                limit: self.limits.entries,
            });
        }
        if self.bytes > self.limits.bytes {
            return Err(DiscoveryOverflow::Bytes {
                limit: self.limits.bytes,
            });
        }
        Ok(())
    }
}

/// Selects the Sessions for one canonical working directory from a single
/// complete store index.
///
/// # Errors
///
/// Returns an I/O error when `cwd` cannot be canonicalized or the store walk
/// fails. A bounded-walk overflow is preserved as an `io::Error` value.
pub fn discover_for_cwd<T>(
    cwd: &Path,
    index: impl FnOnce(&mut DiscoveryBudget) -> Result<BTreeMap<PathBuf, Vec<T>>, DiscoveryError>,
) -> io::Result<Vec<T>> {
    let expected = fs::canonicalize(cwd)?;
    let mut budget = DiscoveryBudget::new(DiscoveryLimits::UNBOUNDED);
    index(&mut budget)
        .map(|mut indexed| indexed.remove(&expected).unwrap_or_default())
        .map_err(|error| match error {
            DiscoveryError::Io(error) => error,
            DiscoveryError::Overflow(_) => io::Error::other(error),
        })
}

/// Sorts discovered Sessions newest first, then stably by id and path.
pub fn sort_newest_first<T: DiscoveryItem>(items: &mut [T]) {
    items.sort_by(|left, right| {
        right
            .modified()
            .cmp(&left.modified())
            .then_with(|| left.id().cmp(&right.id()))
            .then_with(|| left.path().cmp(right.path()))
    });
}

/// Indexes the transcript files in `directory` into `indexed`, by the working
/// directory each records.
///
/// Every entry counts against `budget`, a regular file with its size; links
/// and directories are skipped. `read` takes a file's path and modification
/// time and answers its working directory and item, or `None` for a file that
/// is no transcript.
///
/// # Errors
///
/// [`DiscoveryError`] when the directory cannot be read or `budget` is
/// exceeded.
pub fn index_directory<T>(
    directory: &Path,
    budget: &mut DiscoveryBudget,
    indexed: &mut BTreeMap<PathBuf, Vec<T>>,
    read: impl Fn(PathBuf, SystemTime) -> Option<(PathBuf, T)>,
) -> Result<(), DiscoveryError> {
    for entry in directory_entries(directory)? {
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
        let Some(modified) = metadata.and_then(|metadata| metadata.modified().ok()) else {
            continue;
        };
        if let Some((recorded, item)) = read(entry.path(), modified) {
            indexed.entry(recorded).or_default().push(item);
        }
    }
    Ok(())
}

/// Reads one directory without following entries. A missing directory is an
/// empty store.
///
/// # Errors
///
/// Returns the directory read error except for `NotFound`.
pub fn directory_entries(path: &Path) -> io::Result<Box<dyn Iterator<Item = fs::DirEntry>>> {
    match fs::read_dir(path) {
        Ok(entries) => Ok(Box::new(entries.flatten())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Box::new(std::iter::empty())),
        Err(error) => Err(error),
    }
}

/// Accounts for and returns the real child directories of `path`.
///
/// # Errors
///
/// [`DiscoveryError`] when the directory cannot be read or the entry budget
/// is exceeded.
pub fn bounded_directories(
    path: &Path,
    budget: &mut DiscoveryBudget,
) -> Result<Vec<PathBuf>, DiscoveryError> {
    let mut directories = Vec::new();
    for entry in directory_entries(path)? {
        budget.visit(0)?;
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            directories.push(entry.path());
        }
    }
    Ok(directories)
}

/// Parses the first JSON line of a regular file, reading at most `limit`
/// bytes. Malformed, missing and oversized-first-line files are ignored.
#[must_use]
pub fn first_json_record(path: &Path, limit: u64) -> Option<serde_json::Value> {
    let mut line = String::new();
    let file = File::open(path).ok()?;
    BufReader::new(file.take(limit)).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use ensemblr_base::SessionId;

    use super::{
        DiscoveryBudget, DiscoveryItem, DiscoveryLimits, DiscoveryOverflow, directory_entries,
        sort_newest_first,
    };

    #[derive(Debug, PartialEq, Eq)]
    struct Item {
        id: SessionId,
        path: PathBuf,
        modified: SystemTime,
    }

    impl DiscoveryItem for Item {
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

    #[test]
    fn aggregate_entry_and_byte_limits_return_typed_overflow() {
        let mut entries = DiscoveryBudget::new(DiscoveryLimits {
            entries: 1,
            bytes: u64::MAX,
        });
        assert_eq!(entries.visit(0), Ok(()));
        assert_eq!(
            entries.visit(0),
            Err(DiscoveryOverflow::Entries { limit: 1 })
        );

        let mut bytes = DiscoveryBudget::new(DiscoveryLimits {
            entries: u64::MAX,
            bytes: 3,
        });
        assert_eq!(bytes.visit(3), Ok(()));
        assert_eq!(bytes.visit(1), Err(DiscoveryOverflow::Bytes { limit: 3 }));
    }

    #[test]
    fn discovery_order_is_newest_then_id_then_path_and_a_missing_store_is_empty() {
        let first: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap();
        let second: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap();
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(2);
        let mut items = vec![
            Item {
                id: second,
                path: PathBuf::from("b"),
                modified: SystemTime::UNIX_EPOCH,
            },
            Item {
                id: second,
                path: PathBuf::from("c"),
                modified: now,
            },
            Item {
                id: first,
                path: PathBuf::from("a"),
                modified: now,
            },
        ];

        sort_newest_first(&mut items);

        assert_eq!(items[0].id, first);
        assert_eq!(items[1].id, second);
        assert_eq!(items[2].modified, SystemTime::UNIX_EPOCH);
        let missing = tempfile::tempdir().unwrap().path().join("missing");
        assert_eq!(directory_entries(&missing).unwrap().count(), 0);
        let existing = tempfile::tempdir().unwrap();
        fs::write(existing.path().join("one"), "x").unwrap();
        assert_eq!(directory_entries(existing.path()).unwrap().count(), 1);
    }
}
