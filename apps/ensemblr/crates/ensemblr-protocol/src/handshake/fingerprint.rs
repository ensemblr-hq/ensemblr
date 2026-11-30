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
const RECORDED: (u32, u64) = (53, 0x1de3_c5f2_e102_de6f);
