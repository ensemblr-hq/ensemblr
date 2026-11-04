//! When a Task stops to ask the user before it acts.

use std::fmt;

/// Whether a Task asks the user before acting inside its Access level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApprovalMode {
    /// The user approves each write, shell command and outbound action.
    Ask,
    /// Anything inside the Access level goes ahead without asking, except a
    /// permanent delete.
    Auto,
    /// Nothing stops to ask: anything inside the Access level goes ahead,
    /// permanent deletes included, and anything outside it is refused
    /// (ADR 0084).
    NeverAsk,
}

impl ApprovalMode {
    /// Every Approval mode, from the one that asks most to the one that
    /// asks least.
    pub const ALL: [Self; 3] = [Self::Ask, Self::Auto, Self::NeverAsk];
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

/// What approval decides about an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Decision {
    /// It goes ahead without asking.
    GoAhead,
    /// The Task stops and asks the user first, for this reason.
    Ask(AskReason),
    /// It doesn't happen, and Claude is told why. Only Never ask refuses:
    /// it asks nothing, so what the other modes would ask about because it
    /// reaches outside the Access level is refused instead.
    Refuse,
}

/// Why a Task stops to ask the user before a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AskReason {
    /// The Approval mode asks before this kind of action: Ask asks before
    /// every write, shell command and outbound action.
    ApprovalMode,
    /// It deletes something so that it can't be brought back.
    PermanentDelete,
    /// It reaches outside the Task's Access level.
    OutsideAccessLevel,
    /// It is a tool of a Connector set to Ask first, which asks whatever
    /// the Approval mode (ADR 0056). The daemon decides this one, since it
    /// knows the Connectors; [`ApprovalMode::decide`] never gives it.
    ConnectorAsksFirst,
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
    /// What a Task in this mode does about `action`.
    ///
    /// Anything outside the Access level asks in Ask and Auto, and is
    /// refused in Never ask. Inside it, a permanent delete asks in Ask and
    /// Auto; Ask also asks before every write, shell command and outbound
    /// action. Everything else goes ahead.
    #[must_use]
    pub const fn decide(self, action: Action) -> Decision {
        if matches!(action.reach, Reach::OutsideAccessLevel) {
            return match self {
                Self::Ask | Self::Auto => Decision::Ask(AskReason::OutsideAccessLevel),
                Self::NeverAsk => Decision::Refuse,
            };
        }
        match (self, action.kind) {
            (Self::Ask | Self::Auto, ActionKind::PermanentDelete) => {
                Decision::Ask(AskReason::PermanentDelete)
            }
            (Self::Ask, ActionKind::Read) | (Self::Auto | Self::NeverAsk, _) => Decision::GoAhead,
            (Self::Ask, _) => Decision::Ask(AskReason::ApprovalMode),
        }
    }

    /// Whether a Task in this mode stops to ask the user before `action`.
    #[must_use]
    pub const fn asks_before(self, action: Action) -> bool {
        matches!(self.decide(action), Decision::Ask(_))
    }
}

impl fmt::Display for ApprovalMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ask => "Ask",
            Self::Auto => "Auto",
            Self::NeverAsk => "Never ask",
        })
    }
}

/// The sentence a prompt opens with to say why it asks.
impl fmt::Display for AskReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ApprovalMode => {
                "The Approval mode Ask checks with you before every write, shell command and outbound action."
            }
            Self::PermanentDelete => "This deletes something for good.",
            Self::OutsideAccessLevel => "This reaches outside the Task's Access level.",
            Self::ConnectorAsksFirst => "This Connector is set to Ask first.",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, ActionKind, ApprovalMode, AskReason, Decision};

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
            assert_eq!(
                ApprovalMode::Ask.decide(Action::inside(kind)),
                Decision::Ask(AskReason::ApprovalMode),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn ask_lets_reads_inside_the_access_level_through() {
        assert_eq!(
            ApprovalMode::Ask.decide(Action::inside(ActionKind::Read)),
            Decision::GoAhead
        );
    }

    #[test]
    fn auto_goes_ahead_with_anything_inside_the_access_level_but_a_permanent_delete() {
        for kind in EVERY_KIND {
            let asks = ApprovalMode::Auto.asks_before(Action::inside(kind));
            assert_eq!(asks, kind == ActionKind::PermanentDelete, "{kind:?}");
        }
    }

    #[test]
    fn never_ask_goes_ahead_with_anything_inside_the_access_level() {
        for kind in EVERY_KIND {
            assert_eq!(
                ApprovalMode::NeverAsk.decide(Action::inside(kind)),
                Decision::GoAhead,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn permanent_deletes_ask_in_ask_and_auto_and_say_so() {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto] {
            assert_eq!(
                mode.decide(Action::inside(ActionKind::PermanentDelete)),
                Decision::Ask(AskReason::PermanentDelete),
                "{mode}"
            );
        }
    }

    #[test]
    fn anything_outside_the_access_level_asks_in_ask_and_auto_and_says_so() {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto] {
            for kind in EVERY_KIND {
                assert_eq!(
                    mode.decide(Action::outside(kind)),
                    Decision::Ask(AskReason::OutsideAccessLevel),
                    "{mode} {kind:?}"
                );
            }
        }
    }

    #[test]
    fn never_ask_refuses_anything_outside_the_access_level() {
        for kind in EVERY_KIND {
            assert_eq!(
                ApprovalMode::NeverAsk.decide(Action::outside(kind)),
                Decision::Refuse,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn no_mode_ever_decides_a_connector_asks_first() {
        for mode in ApprovalMode::ALL {
            for kind in EVERY_KIND {
                for action in [Action::inside(kind), Action::outside(kind)] {
                    assert_ne!(
                        mode.decide(action),
                        Decision::Ask(AskReason::ConnectorAsksFirst)
                    );
                }
            }
        }
    }

    #[test]
    fn the_modes_read_as_the_glossary_names_them() {
        let names: Vec<String> = ApprovalMode::ALL.iter().map(ToString::to_string).collect();

        assert_eq!(names, ["Ask", "Auto", "Never ask"]);
    }
}
