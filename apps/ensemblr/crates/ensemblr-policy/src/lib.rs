//! Ensemblr's one judge of agent tool calls (phase 11, ADR 0121): a pure
//! function the daemon asks about every call of every Harness, for Plan
//! Mode, the Read only Permission mode, AFK, the compute queue and Harness
//! CLIs started from a shell (agents start agents only as Sessions).
//!
//! - [`gate`] takes the Session's [`Moment`] (its modes, Permission mode,
//!   role, trust lists and the queue's settings, from the daemon's memory)
//!   and one [`Call`], and answers a [`Gate`]: pass, refuse with a code
//!   and the sentence the model reads, or the plan a planning root
//!   submitted. It never waits on a person and never does I/O, so the
//!   daemon answers Claude Code's `PreToolUse` hook, Codex's approvals and
//!   Pi's permission dialog from it synchronously. It is total: a call it
//!   can't classify while classifying is refused (Plan Mode fails closed).
//!   It allocates only to read a shell command it must judge, or a write's
//!   path against linked directories.
//! - [`tool`](kind) sorts a tool by the names the drivers report
//!   ([`ToolKind`]).
//! - [`shell`]: a quote-aware lexer, the read-only bash classifier that
//!   denies by default, AFK's history deny list, and what counts as heavy
//!   for the compute queue, and the Harness CLIs an agent may not start
//!   from a shell (ADR 0235).
//! - [`control`]: which control-layer operations Plan Mode and AFK refuse,
//!   as data phase 12's `decide` consumes.
//! - [`brief`]: the per-turn preamble (the Plan Mode block, the AFK
//!   directive and the delivery loop, linked directories, a restore's note)
//!   and how it wraps the user's prompt.
//! - [`reason`]: the shared sentences refusals end with: Plan Mode's escape
//!   hatch, a planning investigator's, Read only's, AFK's.
//!
//! What the model reads is English here (ADR 0115: model-facing text stays
//! English); what the app shows is the [`RefuseReason`] code.

pub mod brief;
mod connector;
pub mod control;
mod gate;
pub mod reason;
pub mod shell;
mod tool;

pub use ensemblr_core::permission::RefuseReason;
pub use gate::{
    Call, Gate, Moment, Refusal, Role, Spelling, codex_tool_label, gate, gate_with_display_name,
    in_other_worktree, in_scratch,
};
pub use tool::{ToolKind, kind};
