//! Reading the header line of a Harness's session file.

use std::fs::File;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::Path;

/// Parses the first JSON line of the regular file at `path`, reading at most
/// `limit` bytes. Returns `None` for a missing file and for a first line that
/// is malformed or longer than `limit`.
#[must_use]
pub fn first_json_record(path: &Path, limit: u64) -> Option<serde_json::Value> {
    let mut line = String::new();
    let file = File::open(path).ok()?;
    BufReader::new(file.take(limit)).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}
