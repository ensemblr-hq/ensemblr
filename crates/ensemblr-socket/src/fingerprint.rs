//! With the `test-support` feature: the fingerprint each protocol crate's test
//! holds its `PROTOCOL_VERSION` to (ADR 0174). It covers every `.rs` file
//! under a source folder but one, the file that records it. Blank lines,
//! comments and the version's own line don't count.

#![cfg_attr(
    not(test),
    expect(
        clippy::unwrap_used,
        reason = "a source folder that can't be read fails the test that asked"
    )
)]

use std::fs;
use std::path::{Path, PathBuf};

/// FNV-1a's offset basis and prime, 64-bit: a hash that never changes
/// between Rust releases, as `std`'s may.
const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// Feeds `bytes` into the FNV-1a `hash` so far, and returns the new one.
fn hash(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}

/// Adds every `.rs` file under `dir` to `found`, each with its path relative
/// to `root`, written with `/`.
fn sources(root: &Path, dir: &Path, found: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(root, &path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let relative = path.strip_prefix(root).unwrap();
            let name = relative
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            found.push((name, path));
        }
    }
}

/// The fingerprint of the code under `root` as it is now, leaving out the
/// file at `excluded`, a path relative to `root` written with `/`.
///
/// # Panics
///
/// When a folder or a file under `root` can't be read.
#[must_use]
pub fn fingerprint(root: &Path, excluded: &str) -> u64 {
    let mut found = Vec::new();
    sources(root, root, &mut found);
    found.sort();
    found
        .iter()
        .filter(|(name, _)| name != excluded)
        .fold(BASIS, |sum, (name, path)| {
            let text = fs::read_to_string(path).unwrap();
            let sum = hash(sum, name.as_bytes());
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with("//"))
                .filter(|line| !line.starts_with("pub const PROTOCOL_VERSION"))
                .fold(sum, |sum, line| hash(hash(sum, line.as_bytes()), b"\n"))
        })
}
