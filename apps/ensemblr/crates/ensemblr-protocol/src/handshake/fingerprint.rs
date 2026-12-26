//! Holds [`super::PROTOCOL_VERSION`] to the code it versions (ADR 0174): a
//! fingerprint of every file under `src/` but this one, recorded with the
//! version it was taken at. A change to a message changes the fingerprint,
//! and the test fails until the version is raised and both are recorded
//! again. Blank lines, comments and the version's own line don't count, so
//! rewording a doc comment needs no new version.
//!
//! It covers this crate only: a change to a type of `ensemblr-core` that
//! a message carries still needs the version raised by hand.

use std::fs;
use std::path::{Path, PathBuf};

use super::PROTOCOL_VERSION;

/// The version, and the fingerprint of the code it was recorded with.
///
/// Phase 30 adds Kaneo messages, neutral account selectors, account- and
/// organization-scoped link resolution and the tracker problem cases at
/// version 79; legacy Linear messages retain their serialized fields and tags.
/// Version 80 adds a Kaneo account's instance name.
/// Version 82 adds the user a Tracker issue's account is signed in as.
/// Version 83 adds the refusal of an issue that is no longer open.
/// Version 86 adds the forge's own id to a Workspace's GitHub or GitLab issue.
/// Version 87 adds the Child worktree to a Workspace file's blob place.
/// Version 88 adds the question before someone else's pull request is run.
/// Version 89 adds carried-history protection to `MergePreview`, a core type.
/// Version 90 drops the rebased flag of the Update pull request action, a core
/// type.
/// Version 91 adds issue pickup and the automations Machine (ADR 0275, 0276).
const RECORDED: (u32, u64) = (91, 0xe236_0541_06cf_0e41);

/// This file, which the fingerprint leaves out.
const ITSELF: &str = "handshake/fingerprint.rs";

/// FNV-1a's offset basis and prime, 64-bit: a hash that never changes
/// between Rust releases, as `std`'s may.
const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

fn hash(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}

/// Every `.rs` file under `dir`, as paths relative to `root` with `/`.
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

/// The fingerprint of the crate's code as it is now.
fn fingerprint() -> u64 {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    sources(&root, &root, &mut found);
    found.sort();
    found
        .iter()
        .filter(|(name, _)| name != ITSELF)
        .fold(BASIS, |sum, (name, path)| {
            let text = fs::read_to_string(path).unwrap();
            let sum = hash(sum, name.as_bytes());
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with("//"))
                // The version itself is held by `RECORDED.0`.
                .filter(|line| !line.starts_with("pub const PROTOCOL_VERSION"))
                .fold(sum, |sum, line| hash(hash(sum, line.as_bytes()), b"\n"))
        })
}

#[test]
fn the_protocol_version_is_raised_with_every_change_to_its_code() {
    let now = fingerprint();
    assert_eq!(
        (PROTOCOL_VERSION, now),
        RECORDED,
        "ensemblr-protocol's code changed since PROTOCOL_VERSION was recorded: \
         raise PROTOCOL_VERSION in src/handshake.rs to {next}, and record \
         `({next}, {now:#x})` as RECORDED in src/{ITSELF}",
        next = RECORDED.0.max(PROTOCOL_VERSION) + 1,
    );
}
