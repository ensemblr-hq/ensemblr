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
#[cfg(test)]
mod fake_muse;
mod files;
#[expect(
    dead_code,
    clippy::unused_self,
    reason = "D2's stubs: their signatures are final and their bodies come next"
)]
mod gate;
mod install;
mod muse;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the session and the launch call it, and are next")
)]
mod options;
#[expect(
    dead_code,
    clippy::unused_async,
    clippy::unused_async_trait_impl,
    reason = "stubs: their signatures are final and their bodies come next"
)]
mod session;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the session and the launch call it, and are next")
)]
mod skills;
#[expect(dead_code, reason = "a stub until the translator lands")]
mod translate;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the session and the launch call it, and are next")
)]
mod wire;

pub use files::{restored_file, session_files};
pub use install::{INSTALL_PLAN, install};
pub use muse::{Muse, OLDEST_SUPPORTED, SignInCode, TESTED_VERSIONS};
pub use session::{MuseBackend, MuseSession, session_not_found};
