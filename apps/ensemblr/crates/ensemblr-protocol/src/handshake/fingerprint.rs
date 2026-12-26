//! Holds [`super::PROTOCOL_VERSION`] to the code it versions (ADR 0174): a
//! fingerprint of every file under `src/` but this one, recorded with the
//! version it was taken at. A change to a message changes the fingerprint,
//! and the test fails until the version is raised and both are recorded
//! again. Blank lines, comments and the version's own line don't count, so
//! rewording a doc comment needs no new version.
//!
//! It covers this crate only: a change to a type of `ensemblr-core` that
//! a message carries still needs the version raised by hand.

use std::path::Path;

use ensemblr_socket::fingerprint::fingerprint;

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
const RECORDED: (u32, u64) = (91, 0xfe15_3495_e6a0_42c1);

/// This file, which the fingerprint leaves out.
const ITSELF: &str = "handshake/fingerprint.rs";

#[test]
fn the_protocol_version_is_raised_with_every_change_to_its_code() {
    let now = fingerprint(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), ITSELF);
    assert_eq!(
        (PROTOCOL_VERSION, now),
        RECORDED,
        "ensemblr-protocol's code changed since PROTOCOL_VERSION was recorded: \
         raise PROTOCOL_VERSION in src/handshake.rs to {next}, and record \
         `({next}, {now:#x})` as RECORDED in src/{ITSELF}",
        next = RECORDED.0.max(PROTOCOL_VERSION) + 1,
    );
}
