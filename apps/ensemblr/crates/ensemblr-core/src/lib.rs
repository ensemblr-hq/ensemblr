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
//! - Sessions: the Harness a model id names ([`session`], [`catalogue`],
//!   ADR 0110), the entries of their timelines ([`timeline`]), how a
//!   Permission mode answers a tool call ([`permission`], ADR 0109), what a
//!   follow-up message does ([`followup`]), and how a recorded Session
//!   starts again ([`resume`]).
//! - What the user sends a Session: a [`message`] with its attachments in
//!   place, and the [`attachment`]s the daemon stores by content (phase 8).
//! - What a Workspace's agents are doing, for the sidebar, the Board and
//!   the tray ([`activity`]), and the Board's order ([`board`]).
//! - Terminals: what the dock runs, the frames a client draws them from,
//!   the input it sends and the detectors that read their output
//!   ([`terminal`], ADR 0114).
//! - Review, diff and pull requests ([`review`], phase 10), and the one
//!   validated path inside a worktree ([`RepoPath`]).
//! - Phase 11: Plan Mode and AFK ([`modes`]), a planning Session's
//!   [`plan`], each turn's [`checkpoint`], [`links`] (linked directories)
//!   and the compute [`queue`]'s ids and settings.
//! - Phase 15: every `config.json` key the Settings window shows
//!   ([`config::spec`]), how a value resolves and a patch applies, the root
//!   directory's verdict ([`root`]), the setup checks ([`setup`]), and the
//!   `.desktop` files Open in reads ([`desktop_entry`]).
//! - Phase 19: a Machine's key and the list of a Fleet's Machines ([`fleet`],
//!   ADR 0190, 0192).
//! - Phase 21: a Workspace's Child worktrees and how they merge back
//!   ([`worktree`], ADR 0205, 0206).
//! - The shared memory agents keep for every Harness and Machine
//!   ([`memory`]).
//!
//! Pure: no I/O, no async runtime, no platform `cfg`. The types carry serde
//! derives, because the log's events and the daemon's wire both hold them.

pub mod activity;
pub mod appimage;
pub mod attachment;
pub mod automation;
pub mod board;
pub mod branch;
pub mod bundle;
pub mod catalogue;
pub mod checkpoint;
pub mod config;
pub mod connector;
pub mod control;
pub mod desktop_entry;
mod diagnostics;
pub mod env;
pub mod events;
pub mod failure;
pub mod fingerprint;
pub mod fleet;
pub mod followup;
pub mod forge;
mod id;
pub mod integrations;
pub mod kaneo_links;
pub mod layers;
pub mod links;
pub mod memory;
pub mod message;
pub mod modes;
mod name;
pub mod naming;
pub mod paths;
pub mod permission;
pub mod plan;
pub mod port;
pub mod product;
mod project;
pub mod project_key;
pub mod queue;
mod repo_path;
pub mod resume;
pub mod review;
pub mod root;
pub mod session;
pub mod settings;
pub mod setup;
pub mod terminal;
pub mod text_generation;
pub mod timeline;
pub mod workspace;
pub mod worktree;

pub use automation::{AutomationName, AutomationNameProblem, AutomationRef};
pub use branch::{BaseBranch, BranchName, Holder, InvalidBranchName, Refusal};
pub use diagnostics::child as diagnostic_child_path;
pub use diagnostics::{Diagnostic, DiagnosticCode, Format, Severity, ValueKind, is_variable_name};
pub use ensemblr_base::harness_activity;
pub use ensemblr_base::{AccountId, EmailAddress, MachineId, ThinkingLevel};
pub use failure::{
    CONTINUE_MESSAGE, CancelledBy, ConnectorTrouble, ContinueBy, DETAIL_MAX, DetailSource,
    FailureDetail, Limit, StartCause, WarningSource,
};
pub use id::{
    AutomationRunId, CallbackId, EnvironmentId, HarnessSessionId, MoveId, ProjectId, SessionId,
    UploadId, WorkspaceId, WorktreeId,
};
pub use name::NameProblem;
pub use permission::PermissionMode;
pub use project::{Project, ProjectName};
pub use repo_path::{PathProblem, RepoPath};
pub use session::{BranchOrigin, HarnessId, SessionRecord};
pub use workspace::{
    BoardColumn, ForkHead, Lifecycle, MovedTo, NameState, Ownership, Source, Tracker, Workspace,
    WorkspaceName,
};
pub use worktree::{ChildWorktree, WorktreeName, WorktreeState};
