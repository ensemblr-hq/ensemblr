//! Phase 17's cutover requests, answers and stable failure codes.

use std::path::PathBuf;

use ensemblr_core::cutover::{CutoverFingerprint, CutoverPathProblem, CutoverPlan};
use ensemblr_core::product::Channel;
use serde::{Deserialize, Serialize};

/// Scan a plan, or apply exactly the plan the user reviewed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum CutoverRequest {
    /// First-launch review. An absent confirmation asks the user to choose.
    Review {
        /// Root explicitly confirmed by the user.
        confirmed_root: Option<PathBuf>,
    },
    /// Apply a reviewed plan for the explicitly confirmed root.
    ApplyReview {
        /// Root explicitly confirmed by the user.
        confirmed_root: PathBuf,
        /// Fingerprint from the review of that root.
        fingerprint: CutoverFingerprint,
    },
    /// Permanently decline automatic review offers.
    Decline,
    /// Claim the available offer for the current local connection.
    Claim,
    /// Confirm the desktop opened the review for its claim.
    Acknowledge {
        /// The token issued with the claim, also valid on a replacement connection.
        token: String,
    },
}

/// A cutover answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum CutoverResponse {
    /// The user must choose or explicitly confirm the proposed root.
    ChooseRoot {
        /// The daemon's suggested root.
        suggested_root: PathBuf,
    },
    /// The caller's claim, if the daemon still has an offer.
    Offer {
        /// Evidence and token associated with the claim.
        claim: Option<CutoverClaim>,
    },
    /// The canonical dry-run plan.
    Plan {
        /// What Apply would do.
        plan: CutoverPlan,
    },
    /// The plan Apply completed. Counts may all be zero on a safe repeat.
    Applied {
        /// The exact applied plan.
        plan: CutoverPlan,
        /// Projects newly adopted by this request.
        adopted_projects: u32,
        /// Workspaces newly adopted by this request.
        adopted_workspaces: u32,
        /// Harness Sessions newly adopted by this request.
        adopted_sessions: u32,
    },
}

/// An automatic review claim held by a local desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverClaim {
    /// The evidence and root associated with the offer.
    pub offer: CutoverOffer,
    /// An opaque acknowledgement token. A new claim supersedes this token.
    pub token: String,
}

/// A claimed offer and any problem inspecting the Electron installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverOffer {
    /// The selected root for which the offer was made.
    pub suggested_root: PathBuf,
    /// Inspection failed at this path, when evidence could not be determined.
    pub evidence_problem: Option<CutoverEvidenceProblem>,
}

/// A metadata failure is distinct from a missing installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverEvidenceProblem {
    /// The path whose metadata could not be inspected.
    pub path: PathBuf,
    /// The stable I/O failure kind.
    pub kind: crate::settings::IoKind,
}

/// A stable problem found while scanning the legacy installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum CutoverScanProblem {
    /// The source config could not be read.
    ConfigRead,
    /// The source config could not be parsed.
    ConfigParse,
    /// A source directory could not be enumerated.
    DirectoryRead,
    /// Git facts could not be read without ambiguity.
    GitFacts,
    /// A Git facts command exceeded its deadline.
    GitTimeout,
    /// Harness Session metadata could not be read.
    HarnessSessions,
    /// A bounded scan would exceed a declared resource limit.
    ResourceLimit {
        /// Which bounded resource was exhausted.
        resource: CutoverResource,
    },
}

/// A resource whose bound keeps cutover discovery finite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutoverResource {
    /// The legacy config file's bytes.
    ConfigBytes,
    /// Entries below the legacy repos and workspaces containers.
    DirectoryEntries,
    /// Entries below the three Harness stores.
    HarnessEntries,
    /// Aggregate bytes of candidate Harness Session files.
    HarnessBytes,
    /// Valid Harness Sessions returned by discovery.
    HarnessResults,
    /// Aggregate stdout or stderr from one Git facts command.
    GitOutputBytes,
}

/// A stable problem found while applying a verified plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum CutoverApplyProblem {
    /// A destination could not be prepared.
    Destination,
    /// Config could not be installed atomically.
    Config,
    /// A Project could not be adopted.
    Project,
    /// A Workspace could not be adopted.
    Workspace,
    /// Harness Session metadata could not be adopted.
    HarnessSession,
    /// A completed operation could not be recorded for safe repetition.
    Receipt,
}

/// Why cutover did not return a plan or apply it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum CutoverFailure {
    /// Only a release build performs the legacy cutover.
    #[error("cutover is unavailable in a developer build ({channel:?} channel)")]
    WrongChannel {
        /// The running channel.
        channel: Channel,
    },
    /// Cutover has no implementation for this operating system.
    #[error("cutover is unavailable on this platform")]
    UnsupportedPlatform,
    /// The legacy application or daemon is still running.
    #[error("the legacy Ensemblr process is running")]
    LegacyRunning,
    /// No current offer matches the acknowledgement token.
    #[error("the cutover review claim is no longer valid")]
    ClaimRefused,
    /// The confirmed directory was replaced during apply.
    #[error("the cutover root was replaced during apply")]
    RootChanged,
    /// The source changed after the user reviewed the dry run.
    #[error("the cutover plan changed after review")]
    StalePlan {
        /// The reviewed fingerprint.
        expected: CutoverFingerprint,
        /// The fresh scan's fingerprint.
        actual: CutoverFingerprint,
    },
    /// The source location cannot safely be represented.
    #[error("the cutover source path is unsafe: {path_problem:?}")]
    UnsafeSource {
        /// Why it is unsafe.
        path_problem: CutoverPathProblem,
    },
    /// The scan could not complete.
    #[error("the cutover scan failed: {detail:?}")]
    Scan {
        /// Its stable problem code.
        detail: CutoverScanProblem,
    },
    /// Apply could not complete.
    #[error("the cutover apply failed: {detail:?}")]
    Apply {
        /// Its stable problem code.
        detail: CutoverApplyProblem,
    },
}
