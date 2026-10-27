//! The machine a run measured on (ADR 0108: platform, architecture, CPU,
//! RAM, GPU, kernel and display refresh rate), best effort: what cannot be
//! read is `unknown`.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

use crate::report::Machine;
use crate::setup::command;

/// What a field is when the machine does not say.
pub(super) const UNKNOWN: &str = "unknown";

/// The machine, with `refresh_hz` filling only refresh data the system did
/// not report.
pub(crate) fn gather(refresh_hz: Option<f64>) -> Machine {
    #[cfg(target_os = "linux")]
    return linux::gather(refresh_hz);
    #[cfg(target_os = "macos")]
    return macos::gather(refresh_hz);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _unused = refresh_hz;
        Machine::default()
    }
}

/// The checkout's commit, and whether it has changes the commit does not
/// hold.
pub(crate) fn commit() -> (String, bool) {
    let head = run("git", &["rev-parse", "HEAD"]).map(|out| out.trim().to_owned());
    let dirty = run("git", &["status", "--porcelain"]).is_some_and(|out| !out.trim().is_empty());
    (head.unwrap_or_else(|| UNKNOWN.to_owned()), dirty)
}

/// What `program args` prints, if it ran and succeeded.
pub(super) fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = command(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Rust's architecture name in the spelling macOS uses.
pub(super) fn architecture() -> String {
    match std::env::consts::ARCH {
        "aarch64" => "arm64".to_owned(),
        architecture => architecture.to_owned(),
    }
}
