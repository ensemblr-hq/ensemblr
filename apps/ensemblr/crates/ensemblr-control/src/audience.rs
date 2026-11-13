//! Who is calling and when (phase 12's §3.5–3.6), as the one decision
//! function reads them: the [`Audience`] (static: role and depth, chat
//! tab, delegation, review) cuts the tool list, and the
//! [`Moment`] (Plan Mode, AFK, the Permission mode) joins it at dispatch.
//! The types are the lead's; [`crate::policy`] (Builder B) folds them.

use ensemblr_core::PermissionMode;
use ensemblr_core::control::Delegation;
pub use ensemblr_policy::control::OpFacts;

use crate::envelope::Envelope;

/// Where the caller sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudienceKind {
    /// A Session at depth 0: one the user opened, a peer, a review.
    Root,
    /// A sub-agent at depth 1 with a proven root.
    Manager,
    /// A sub-agent at depth 2, or one whose lineage isn't proven.
    Leaf,
    /// A Workspace terminal's origin: an interactive shell.
    Terminal,
    /// A Concierge Task (phase 13): no Workspace of its own, the five
    /// Concierge-only ops, none of the 11 withheld from it, and only the
    /// Projects its token links.
    Concierge,
    /// The Concierge daemon's Bridge token (ADR 0124): no tools listed, no
    /// playbook, and only the Bridge's six ops answer it.
    Bridge,
}

/// The static half of who is calling: what cuts the tool list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent axis of the caller, as the withheld sets read them"
)]
pub struct Audience {
    /// Role and depth, or the kind of origin.
    pub kind: AudienceKind,
    /// It has a chat tab: every Session does; a terminal, the Concierge and
    /// the Bridge don't.
    pub has_chat_tab: bool,
    /// How a root delegates, pinned at open; every descendant's is
    /// [`Delegation::Ensemblr`].
    pub delegation: Delegation,
    /// It is a review (`SpawnKind::Review`), which may not open a review.
    pub review: bool,
    /// A retired origin (phase 13's Concierge after a handover): only the
    /// brief and the gate.
    pub retired: bool,
    /// It is a Session of a tree a Concierge Task started, so even a
    /// sub-agent may write to that Task with `message_concierge`. Only
    /// the daemon knows it; [`crate::policy::audience`] leaves it `false`.
    pub concierge_tree: bool,
}

/// The live half: what the caller's Session is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// Plan Mode is on.
    pub plan: bool,
    /// AFK is on.
    pub afk: bool,
    /// The Workspace's Permission mode.
    pub mode: PermissionMode,
}

/// What the user is asked to confirm before a call runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfirmKind {
    /// A control write under Approval required.
    ControlWrite,
    /// A peer conversation: always.
    Peer,
    /// A named frontier model, unless approved for the Workspace already.
    Frontier,
    /// A change to the app's settings: always.
    AppSettings,
}

/// The one decision's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Run it.
    Allow,
    /// Ask the user first; AFK approves a control write and a settings
    /// change, and refuses the rest (`decide` already turned those into
    /// [`Verdict::Refuse`]).
    Confirm(ConfirmKind),
    /// Refuse it with this envelope.
    Refuse(Envelope),
}
