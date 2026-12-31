//! Drives the user's own `muse` through `muse serve`, so a Session can run on
//! Muse Code as well as on the other Harnesses (ADR 0323).
//!
//! This crate is the only code that reads MSP: a [`MuseSession`] implements
//! [`ensemblr_harness::Session`] and turns Muse's items and turns into the
//! [`ensemblr_harness::Event`]s the daemons already know.
//!
//! - [`Muse`] finds the user's `muse`, reads its version and sign-in, and
//!   signs in by device code. [`install`] installs it on macOS.
//! - [`MuseBackend`] starts a [`MuseSession`]. No tool call runs that the
//!   caller didn't approve: two hooks hold it, and a start that can't check
//!   both is refused.
//! - [`session_files`] and [`restored_file`] name the files a Session moves
//!   between Machines with.

mod config;
mod files;
#[expect(clippy::unused_self, reason = "D2 gate stubs preserve their API")]
mod gate;
mod install;
mod muse;
mod options;
mod session;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "D2 launch uses the merged skill home")
)]
mod skills;
mod translate;
mod wire;

pub use files::{restored_file, session_files};
pub use install::{INSTALL_PLAN, install};
pub use muse::{Muse, OLDEST_SUPPORTED, SignInCode, TESTED_VERSIONS};
pub use session::{MuseBackend, MuseSession, session_not_found};
