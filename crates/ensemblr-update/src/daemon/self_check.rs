//! The staged daemon reports the store formats its binary can write.

use std::collections::BTreeMap;
use std::io::{self, Write as _};
use std::process::ExitCode;

use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// The version of the self-check JSON contract.
const SCHEMA: u32 = 1;

/// The named, versioned formats an app's daemon can write to its stores.
#[derive(Clone, Copy, Debug)]
pub struct StoreFormats(&'static [(&'static str, u32)]);

impl StoreFormats {
    /// Describes all the formats in `versions`, using distinct names.
    #[must_use]
    pub const fn new(versions: &'static [(&'static str, u32)]) -> Self {
        Self(versions)
    }
}

/// The self-check fields needed to decide whether an exchange can be undone.
#[derive(Deserialize, Serialize)]
struct Report<'a> {
    schema: u32,
    version: &'a str,
    store_formats: Option<serde_json::Value>,
}

/// Serializes the running `version` and its `formats` for a staged self-check.
///
/// # Errors
///
/// Returns any JSON serialization error.
pub fn self_check_json(version: &str, formats: StoreFormats) -> serde_json::Result<Vec<u8>> {
    let formats: BTreeMap<_, _> = formats.0.iter().copied().collect();
    serde_json::to_vec(&Report {
        schema: SCHEMA,
        version,
        store_formats: Some(serde_json::to_value(formats)?),
    })
}

/// Handles the hidden self-check argument by writing `version` and `formats`
/// and returning the exit status. Returns `None` for ordinary daemon starts.
#[must_use]
pub fn self_check_entry(version: &str, formats: StoreFormats) -> Option<ExitCode> {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new("--update-self-check")) {
        return None;
    }
    let result = self_check_json(version, formats)
        .map_err(io::Error::other)
        .and_then(|report| io::stdout().write_all(&report));
    Some(if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Verifies the staged daemon's reported `version`. Returns whether `output`
/// proves the same readable store formats as `running`.
///
/// # Errors
///
/// The staged version was missing or was different from `version`.
pub fn permits_rollback(output: &[u8], version: &str, running: StoreFormats) -> io::Result<bool> {
    let report: Report<'_> = serde_json::from_slice(output).map_err(io::Error::other)?;
    if report.version != version {
        return Err(io::Error::other(format!(
            "expected staged daemon version {version}, got {}",
            report.version
        )));
    }
    let reported = report
        .store_formats
        .and_then(|formats| serde_json::from_value::<BTreeMap<String, u32>>(formats).ok());
    Ok(report.schema == SCHEMA
        && reported.is_some_and(|formats| {
            formats.len() == running.0.len()
                && running
                    .0
                    .iter()
                    .all(|(name, version)| formats.get(*name) == Some(version))
        }))
}

/// Reads the version and optional formats reported by one inspected copy.
pub(super) fn inspect_report(output: &[u8]) -> io::Result<crate::inspect::CopyReport> {
    let report: Report<'_> = serde_json::from_slice(output).map_err(io::Error::other)?;
    let version = crate::version::parse(report.version).map_err(io::Error::other)?;
    let formats = if report.schema == SCHEMA {
        report
            .store_formats
            .and_then(|formats| serde_json::from_value(formats).ok())
    } else {
        None
    };
    Ok(crate::inspect::CopyReport { version, formats })
}
