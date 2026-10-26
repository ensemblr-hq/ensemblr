//! The fake Harness's switches (phase 5): the daemon offers it only when
//! `ENSEMBLR_NEXT_FAKE_HARNESS=1`, so a release build's default config
//! never does. The variables are `ensemblr_core::env::FAKE_*`.

use std::ffi::{OsStr, OsString};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

use ensemblr_core::env::{
    FAKE_HARNESS, FAKE_RATE, FAKE_SCRIPTS, FAKE_SEED, FAKE_STALL_MS, FAKE_STAMP_EVERY,
};
use ensemblr_fake_harness::{FakeConfig, ScriptError, load_dir};

/// `1` makes the fake run each allowed `Bash` call's command, `sh -c` in
/// the Session's worktree, as its result (phase 11's AFK-to-pull-request
/// test; `FakeConfig::exec_bash`). Off unless set.
pub(crate) const FAKE_EXEC_BASH: &str = "ENSEMBLR_NEXT_FAKE_EXEC_BASH";

/// The fake sends each scripted `mcp__ensemblr__ensemblr_<op>` call to the
/// control server its Session's environment names, the answer being the
/// call's result (phase 12; `FakeConfig::control_calls`), as a real
/// Harness would: the bench's control load runs on it. `0` plays the
/// scripts' results instead.
pub(crate) const FAKE_CONTROL: &str = "ENSEMBLR_NEXT_FAKE_CONTROL";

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
pub fn fake_from_env(
    var: impl Fn(&str) -> Option<OsString>,
) -> Result<Option<FakeConfig>, FakeEnvError> {
    if var(FAKE_HARNESS).as_deref() != Some(OsStr::new("1")) {
        return Ok(None);
    }
    let scripts = var(FAKE_SCRIPTS)
        .map(PathBuf::from)
        .filter(|scripts| scripts.is_absolute())
        .ok_or(FakeEnvError::Scripts)?;
    let mut config = FakeConfig::new(load_dir(&scripts)?);
    if let Some(rate) = read(&var, FAKE_RATE, |rate: &f64| {
        rate.is_finite() && *rate > 0.0
    })? {
        config.rate = rate;
    }
    if let Some(seed) = read(&var, FAKE_SEED, |_: &u64| true)? {
        config.seed = seed;
    }
    config.stamp_every = read(&var, FAKE_STAMP_EVERY, |_: &NonZeroU32| true)?;
    config.stall = read(&var, FAKE_STALL_MS, |_: &u64| true)?.map(Duration::from_millis);
    config.exec_bash = var(FAKE_EXEC_BASH).as_deref() == Some(OsStr::new("1"));
    config.control_calls = var(FAKE_CONTROL).as_deref() != Some(OsStr::new("0"));
    Ok(Some(config))
}

/// `variable`'s value as a `T` that `valid` takes, or `None` when it is
/// unset.
fn read<T: FromStr>(
    var: &impl Fn(&str) -> Option<OsString>,
    variable: &'static str,
    valid: impl Fn(&T) -> bool,
) -> Result<Option<T>, FakeEnvError> {
    let Some(value) = var(variable) else {
        return Ok(None);
    };
    let text = value.to_string_lossy();
    match text.parse::<T>() {
        Ok(parsed) if valid(&parsed) => Ok(Some(parsed)),
        _ => Err(FakeEnvError::Invalid {
            variable,
            value: text.into_owned(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;

    use ensemblr_core::env::{FAKE_HARNESS, FAKE_SCRIPTS};

    use super::{FAKE_CONTROL, fake_from_env};

    /// The fake's config with `control` as its control switch.
    fn control_calls(control: Option<&str>) -> bool {
        let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts");
        let var = |name: &str| match name {
            FAKE_HARNESS => Some(OsString::from("1")),
            FAKE_SCRIPTS => Some(scripts.clone().into_os_string()),
            FAKE_CONTROL => control.map(OsString::from),
            _ => None,
        };
        fake_from_env(var).unwrap().unwrap().control_calls
    }

    #[test]
    fn the_fake_makes_its_control_calls_unless_told_not_to() {
        assert!(control_calls(None));
        assert!(control_calls(Some("1")));
        assert!(!control_calls(Some("0")));
    }
}
