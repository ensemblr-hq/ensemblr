//! The fake Harness's switches (phase 5): the daemon offers it only when
//! `ENSEMBLR_NEXT_FAKE_HARNESS=1`, so a release build's default config
//! never does. The variables are `ensemblr_core::env::FAKE_*`.

use std::ffi::OsString;

use ensemblr_fake_harness::{FakeConfig, ScriptError};

/// Why the fake's variables can't be used. The daemon doesn't start on
/// one: a benchmark that silently ran without its fake would measure
/// nothing.
#[derive(Debug, thiserror::Error)]
pub enum FakeEnvError {
    /// `ENSEMBLR_NEXT_FAKE_SCRIPTS` is unset, or not an absolute path.
    #[error("ENSEMBLR_NEXT_FAKE_SCRIPTS must name the scripts' directory, absolute")]
    Scripts,
    /// A script doesn't read.
    #[error(transparent)]
    Script(#[from] ScriptError),
    /// A variable holds a value it can't.
    #[error("{variable} can't be {value:?}")]
    Invalid {
        /// The variable.
        variable: &'static str,
        /// Its value.
        value: String,
    },
}

/// The fake's config from the variables `var` reads, or `None` unless
/// `ENSEMBLR_NEXT_FAKE_HARNESS` is `1`. `main.rs` passes
/// `std::env::var_os`; tests pass their own.
///
/// # Errors
///
/// A [`FakeEnvError`] when the switch is on and the rest doesn't read.
#[expect(clippy::unimplemented, reason = "step 0: part B reads them")]
pub fn fake_from_env(
    var: impl Fn(&str) -> Option<OsString>,
) -> Result<Option<FakeConfig>, FakeEnvError> {
    drop(var);
    unimplemented!("phase 5, part B")
}
