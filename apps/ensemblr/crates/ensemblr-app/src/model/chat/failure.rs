//! What a failed turn offers to do about it (phase 8, Builder B): only
//! the recoveries each `TurnFailure` earns (the phase 8 plan, §1.4). A
//! rate limit offers Continue, with a countdown to its reset; billing,
//! Continue; a refusal, Edit prompt; a crash, a lost connection or
//! anything else, Retry; signed out, the command to sign in, as text; an
//! interrupted turn, nothing. A tool refused in Read only offers to change
//! the Workspace's Permission mode.

/// One thing a failure row offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Recovery {
    /// Sends the Session a message to carry on: a rate limit or billing
    /// stop, once cleared. The composer sends it (`command::chat::Recover`).
    Continue,
    /// Sends the turn's prompt again through the composer, so the follow-up
    /// rules apply (`command::chat::Recover`).
    Retry,
    /// Puts the turn's prompt back in the draft, sending nothing
    /// (`command::chat::Recover`).
    EditPrompt,
    /// Opens the Workspace's Permission mode menu, on the row itself.
    ChangePermissionMode,
}
