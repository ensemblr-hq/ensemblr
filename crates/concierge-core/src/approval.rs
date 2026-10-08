//! When a Task stops to ask the user before it acts.

use std::fmt;

/// Whether a Task asks the user before acting inside its Access level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApprovalMode {
    /// The user approves each write, shell command and outbound action.
    Ask,
    /// Anything inside the Access level goes ahead without asking.
    Auto,
}

/// Something a Task is about to do, as far as approval is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Action {
    /// What kind of action it is.
    pub kind: ActionKind,
    /// Whether it stays inside the Task's Access level.
    pub reach: Reach,
}

/// The kinds of action that approval tells apart.
///
/// The daemon sorts each tool call by what it does, not by which tool makes
/// it: searching or fetching the web is a [`ActionKind::Read`], and an MCP
/// tool that sends or submits something is an [`ActionKind::OutboundAction`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionKind {
    /// Reading a file or listing a directory.
    Read,
    /// Creating, changing, moving or deleting a file in a way that can be
    /// undone.
    Write,
    /// Deleting something so that it can't be brought back.
    PermanentDelete,
    /// Running a shell command.
    ShellCommand,
    /// Acting on something outside the machine on the user's behalf, such as
    /// sending a message or submitting a form.
    OutboundAction,
}

/// Whether an action stays inside the Task's Access level.
///
/// The daemon works this out, since it needs the paths and hosts the Access
/// level allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    /// Inside what the Access level allows.
    InsideAccessLevel,
    /// Outside what the Access level allows.
    OutsideAccessLevel,
}

impl Action {
    /// An action of `kind` inside the Access level.
    #[must_use]
    pub const fn inside(kind: ActionKind) -> Self {
        Self {
            kind,
            reach: Reach::InsideAccessLevel,
        }
    }

    /// An action of `kind` outside the Access level.
    #[must_use]
    pub const fn outside(kind: ActionKind) -> Self {
        Self {
            kind,
            reach: Reach::OutsideAccessLevel,
        }
    }
}

impl ApprovalMode {
    /// Whether a Task in this mode asks the user before `action`.
    ///
    /// Permanent deletes and anything outside the Access level always ask,
    /// whatever the mode. Inside the Access level, Ask asks before every
    /// write, shell command and outbound action, and Auto goes ahead.
    #[must_use]
    pub const fn asks_before(self, action: Action) -> bool {
        if matches!(action.reach, Reach::OutsideAccessLevel)
            || matches!(action.kind, ActionKind::PermanentDelete)
        {
            return true;
        }
        match self {
            Self::Ask => !matches!(action.kind, ActionKind::Read),
            Self::Auto => false,
        }
    }
}

impl fmt::Display for ApprovalMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ask => "Ask",
            Self::Auto => "Auto",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, ActionKind, ApprovalMode};

    const EVERY_KIND: [ActionKind; 5] = [
        ActionKind::Read,
        ActionKind::Write,
        ActionKind::PermanentDelete,
        ActionKind::ShellCommand,
        ActionKind::OutboundAction,
    ];

    #[test]
    fn ask_asks_before_every_write_shell_command_and_outbound_action() {
        for kind in [
            ActionKind::Write,
            ActionKind::ShellCommand,
            ActionKind::OutboundAction,
        ] {
            assert!(
                ApprovalMode::Ask.asks_before(Action::inside(kind)),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn ask_lets_reads_inside_the_access_level_through() {
        assert!(!ApprovalMode::Ask.asks_before(Action::inside(ActionKind::Read)));
    }

    #[test]
    fn auto_goes_ahead_with_anything_inside_the_access_level_but_a_permanent_delete() {
        for kind in EVERY_KIND {
            let asks = ApprovalMode::Auto.asks_before(Action::inside(kind));
            assert_eq!(asks, kind == ActionKind::PermanentDelete, "{kind:?}");
        }
    }

    #[test]
    fn permanent_deletes_always_ask_whatever_the_mode() {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto] {
            assert!(mode.asks_before(Action::inside(ActionKind::PermanentDelete)));
        }
    }

    #[test]
    fn anything_outside_the_access_level_always_asks_whatever_the_mode() {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto] {
            for kind in EVERY_KIND {
                assert!(mode.asks_before(Action::outside(kind)), "{mode} {kind:?}");
            }
        }
    }
}
