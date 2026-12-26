//! Holds [`super::PROTOCOL_VERSION`] to the code it versions, as ADR 0174
//! does for Ensemblr's: a fingerprint of every file under `src/` but this
//! one, recorded with the version it was taken at. A change to a message changes the fingerprint,
//! and the test fails until the version is raised and both are recorded
//! again. Blank lines, comments and the version's own line don't count, so
//! rewording a doc comment needs no new version.
//!
//! It covers this crate only: a change to a type of `concierge-core` or
//! `ensemblr-base` that a message carries still needs the version raised
//! by hand.

use std::path::Path;

use ensemblr_socket::fingerprint::fingerprint;

use super::PROTOCOL_VERSION;

/// The version, and the fingerprint of the code it was recorded with.
const RECORDED: (u32, u64) = (56, 0x1ddf_f7e1_ec55_f4a0);

/// This file, which the fingerprint leaves out.
const ITSELF: &str = "handshake/fingerprint.rs";

#[test]
fn the_protocol_version_is_raised_with_every_change_to_its_code() {
    let now = fingerprint(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), ITSELF);
    assert_eq!(
        (PROTOCOL_VERSION, now),
        RECORDED,
        "concierge-protocol's code changed since PROTOCOL_VERSION was recorded: \
         raise PROTOCOL_VERSION in src/handshake.rs to {next}, and record \
         `({next}, {now:#x})` as RECORDED in src/{ITSELF}",
        next = RECORDED.0.max(PROTOCOL_VERSION) + 1,
    );
}
