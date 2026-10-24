//! Ensemblr's domain, named after `apps/ensemblr/GLOSSARY.md`.
//!
//! - Projects and Workspaces, the branch each Workspace owns and whether it
//!   cut or adopted it, its Base branch, Board column and pin ([`workspace`],
//!   [`branch`]), and the rules of Ensemblr 0.2's ADR 0043 that govern them.
//! - How a Workspace is named ([`naming`]).
//! - The events they are recorded as in the shared log ([`events`],
//!   ADR 0113, 0117).
//! - `.ensemblr/settings.toml` ([`settings`]) and `config.json`
//!   ([`config`]) as Ensemblr 0.2 writes them (ADR 0107), their
//!   per-key [`Diagnostic`]s, and which layer a setting comes from
//!   ([`layers`]).
//! - The places the app keeps its state ([`paths`], ADR 0106) and the
//!   variables a Workspace's processes get or lose ([`env`]).
//! - The setup script's [`fingerprint`] and the Workspace's [`port`].
//! - Sessions: the Harness a model id names ([`session`], ADR 0110), and
//!   the entries of their timelines ([`timeline`]).
//!
//! Pure: no I/O, no async runtime, no platform `cfg`. The types carry serde
//! derives, because the log's events and the daemon's wire both hold them.

pub mod branch;
pub mod config;
mod diagnostics;
pub mod env;
pub mod events;
pub mod fingerprint;
mod id;
pub mod layers;
mod name;
pub mod naming;
pub mod paths;
pub mod port;
mod project;
pub mod session;
pub mod settings;
pub mod timeline;
pub mod workspace;

pub use branch::{BaseBranch, BranchName, Holder, InvalidBranchName, Refusal};
pub use diagnostics::{Diagnostic, DiagnosticCode, Severity, ValueKind};
pub use id::{ProjectId, SessionId, WorkspaceId};
pub use name::NameProblem;
pub use project::{Project, ProjectName};
pub use session::{HarnessId, SessionRecord};
pub use workspace::{
    BoardColumn, Lifecycle, NameState, Ownership, Source, Tracker, Workspace, WorkspaceName,
};
