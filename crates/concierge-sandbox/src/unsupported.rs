//! The sandbox on platforms that don't have one yet. macOS gets Seatbelt in
//! phase 13; until then every Task there runs at Full access.

use std::ffi::OsString;
use std::path::Path;

use crate::reach::Reach;

/// The program's name.
pub(crate) const PROGRAM: &str = "sandbox-exec";

/// Why no sandbox was tried at all.
pub(crate) const MISSING: &str = "Concierge has no sandbox for this platform yet";

/// No arguments: nothing can be prepared without a sandbox.
pub(crate) fn arguments(
    _reach: &Reach,
    _overlays: bool,
    _init: &Path,
    _session: &Path,
    _working_directory: &Path,
) -> Vec<OsString> {
    Vec::new()
}

/// Always fails: there's no sandbox to try.
pub(crate) async fn try_sandbox(_program: &Path, _init: &Path) -> Result<(), String> {
    Err(MISSING.to_owned())
}

/// Always fails: there's no sandbox to try.
pub(crate) async fn try_overlay(_program: &Path, _init: &Path) -> Result<(), String> {
    Err(MISSING.to_owned())
}

/// What to do meanwhile.
pub(crate) fn fix(_found: bool, _failure: Option<&str>) -> String {
    "Run Tasks at Full access until it arrives.".to_owned()
}
