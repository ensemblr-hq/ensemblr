//! Drives the user's own `muse` through `muse serve`, so a Session can run on
//! Muse Code as well as on the other Harnesses (ADR 0324).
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
#[cfg(test)]
#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "../tests/support/fake_model.rs"]
mod fake_model;
mod files;
mod gate;
mod install;
mod muse;
mod options;
mod session;
mod skills;
mod translate;
mod wire;

pub use config::is_off;
pub use files::{restored_file, session_files};
pub use install::{INSTALL_PLAN, install, update_way};
pub use muse::{Muse, OLDEST_SUPPORTED, SignInCode, TESTED_VERSIONS};
pub use session::{MuseBackend, MuseSession, session_not_found};
