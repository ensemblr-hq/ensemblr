//! How the daemon describes the Harnesses it can run (spec 3, ADR 0110):
//! each one's readiness, as a code (ADR 0115), and whether it branches.

use std::path::PathBuf;

use ensemblr_core::HarnessId;
use serde::{Deserialize, Serialize};

/// Where a Harness's version falls against the range its driver was tested
/// with (ADR 0228).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionFit {
    /// Inside it.
    Tested,
    /// Newer than all of it: it works, though Ensemblr may not support what
    /// the version added.
    Newer,
    /// Older than all of it: Ensemblr may rely on what the version lacks.
    Older,
}

/// Whether a Harness can run here. Ensemblr is ready when one is
/// (ADR 0110).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Readiness {
    /// It runs.
    Ready {
        /// Its version, as it reports it.
        version: String,
        /// Where the version falls against the ones its driver was tested
        /// with.
        fit: VersionFit,
    },
    /// The daemon hasn't asked yet: it asks in the background as it
    /// starts.
    Unprobed,
    /// No program of its name on the login shell's `PATH`, and no
    /// override in config.json.
    NotInstalled,
    /// The program is there but can't be run.
    NotExecutable {
        /// The program.
        path: PathBuf,
    },
    /// It ran, but its version couldn't be read.
    VersionUnreadable,
    /// The program is older than the oldest version that can run safely, so
    /// no Session starts.
    TooOld {
        /// Its version.
        version: String,
        /// The oldest version that runs.
        needed: String,
    },
    /// It isn't signed in.
    NotSignedIn,
    /// It offers no model Ensemblr may run: Pi with only Anthropic's
    /// (ADR 0089).
    NoModels,
    /// Its model list could not be read.
    ModelsUnreadable,
    /// It didn't answer in time.
    ProbeTimedOut,
}

impl Readiness {
    /// Whether it runs.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }
}

/// A Harness, as the footer, Settings and the CLI show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessInfo {
    /// Which.
    pub harness: HarnessId,
    /// Whether it runs.
    pub readiness: Readiness,
    /// The program the daemon runs, once found.
    pub program: Option<PathBuf>,
    /// It can branch a Session; the app offers Branch only then (spec 6).
    pub can_branch: bool,
}
