//! A mark's shape, colour key and accessible name, and an unread row's
//! weight (the design language, §2.3; phase 7, Builder B).
//!
//! Shape comes first, so colour is never the only cue: an icon per state
//! from the shared set (ADR 0138): a dashed circle for idle, the spinner
//! for working, a bell for needs you, a crossed circle for failed, a
//! stopped circle for a turn the user stopped and a check for finished.
//! A Workspace's mark adds its git state (`model::workspace_mark`).

use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::timeline::TurnFailure;

/// What a mark draws and its colour key: `ensemblr_ui::status_mark`'s,
/// which Concierge shares (ADR 0129).
pub(crate) use ensemblr_ui::status_mark::{Shape, Tone};

/// What a mark says to a screen reader and in its tooltip: a code
/// `strings::sidebar::mark_name` words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkName {
    /// Idle.
    Idle,
    /// Working.
    Working,
    /// Needs you, for a permission.
    NeedsApproval,
    /// Needs you, for an answer.
    NeedsAnswer,
    /// Needs you, for a script's password (phase 9).
    NeedsPassword,
    /// Needs you, for a plan's review (phase 11).
    NeedsReview,
    /// Needs you, for a message an agent left that no Concierge took (ADR 0252).
    NeedsNotification,
    /// Failed, and why.
    Failed(TurnFailure),
    /// Finished, unread.
    Finished,
}

/// What a tab's icon shows (the dock's and the chat strip's): its own
/// icon at rest, a spinner badge over it while it works, and a glyph of its own in the
/// needs or failed hue when it waits for the user or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabGlyph {
    /// The tab's own icon, in its ink: idle or finished.
    Identity,
    /// The tab's own icon under a spinner badge.
    Spinner,
    /// It waits for the user, and why.
    Needs(NeedsYou),
    /// It failed.
    Failed,
}

/// A tab's glyph for its mark.
pub(crate) const fn tab_glyph(mark: &Mark) -> TabGlyph {
    match mark {
        Mark::Idle | Mark::Finished => TabGlyph::Identity,
        Mark::Working => TabGlyph::Spinner,
        Mark::NeedsYou { why } => TabGlyph::Needs(*why),
        Mark::Failed { .. } => TabGlyph::Failed,
    }
}

/// How a name is set: unread rows and tabs are bolder, never a second
/// mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Weight {
    /// 500.
    Read,
    /// 600.
    Unread,
}

/// A mark's shape.
pub(crate) const fn shape(mark: &Mark) -> Shape {
    match mark {
        Mark::Idle => Shape::Pending,
        Mark::Working => Shape::Working,
        Mark::NeedsYou { .. } => Shape::NeedsYou,
        Mark::Failed {
            failure: TurnFailure::Interrupted,
        } => Shape::Stopped,
        Mark::Failed { .. } => Shape::Failed,
        Mark::Finished => Shape::Finished,
    }
}

/// A mark's colour: muted ink at rest, finished and stopped, the accent
/// for needs you, red for failed.
pub(crate) const fn tone(mark: &Mark) -> Tone {
    match mark {
        Mark::Idle
        | Mark::Finished
        | Mark::Failed {
            failure: TurnFailure::Interrupted,
        } => Tone::Idle,
        Mark::Working => Tone::Ink,
        Mark::NeedsYou { .. } => Tone::Needs,
        Mark::Failed { .. } => Tone::Failed,
    }
}

/// A mark's accessible name.
pub(crate) const fn name(mark: &Mark) -> MarkName {
    match mark {
        Mark::Idle => MarkName::Idle,
        Mark::Working => MarkName::Working,
        Mark::NeedsYou {
            why: NeedsYou::Approval,
        } => MarkName::NeedsApproval,
        Mark::NeedsYou {
            why: NeedsYou::Question,
        } => MarkName::NeedsAnswer,
        Mark::NeedsYou {
            why: NeedsYou::Password,
        } => MarkName::NeedsPassword,
        Mark::NeedsYou {
            why: NeedsYou::Plan,
        } => MarkName::NeedsReview,
        Mark::NeedsYou {
            why: NeedsYou::Notification,
        } => MarkName::NeedsNotification,
        Mark::Failed { failure } => MarkName::Failed(*failure),
        Mark::Finished => MarkName::Finished,
    }
}

/// How a name with `unread` entries is set.
pub(crate) const fn weight(unread: bool) -> Weight {
    if unread { Weight::Unread } else { Weight::Read }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::activity::{Mark, NeedsYou};
    use ensemblr_core::timeline::TurnFailure;

    use super::{MarkName, Shape, Tone, Weight, name, shape, tone, weight};

    #[test]
    fn every_state_has_its_own_shape() {
        let marks = [
            Mark::Idle,
            Mark::Working,
            Mark::NeedsYou {
                why: NeedsYou::Approval,
            },
            Mark::Failed {
                failure: TurnFailure::Refusal,
            },
            Mark::Finished,
        ];
        let shapes: Vec<Shape> = marks.iter().map(shape).collect();
        assert_eq!(
            shapes,
            [
                Shape::Pending,
                Shape::Working,
                Shape::NeedsYou,
                Shape::Failed,
                Shape::Finished
            ]
        );
        let stopped = Mark::Failed {
            failure: TurnFailure::Interrupted,
        };
        assert_eq!(
            (shape(&stopped), tone(&stopped)),
            (Shape::Stopped, Tone::Idle)
        );
        assert_eq!(tone(&Mark::Finished), Tone::Idle);
    }

    #[test]
    fn only_needs_you_is_blue_and_says_why() {
        let approval = Mark::NeedsYou {
            why: NeedsYou::Approval,
        };
        let question = Mark::NeedsYou {
            why: NeedsYou::Question,
        };
        assert_eq!(tone(&approval), Tone::Needs);
        assert_eq!(name(&approval), MarkName::NeedsApproval);
        assert_eq!(name(&question), MarkName::NeedsAnswer);
        for other in [Mark::Idle, Mark::Working, Mark::Finished] {
            assert_ne!(tone(&other), Tone::Needs);
        }
    }

    #[test]
    fn a_tab_wears_its_own_icon_unless_it_works_waits_or_failed() {
        use super::{TabGlyph, tab_glyph};
        assert_eq!(tab_glyph(&Mark::Idle), TabGlyph::Identity);
        assert_eq!(tab_glyph(&Mark::Finished), TabGlyph::Identity);
        assert_eq!(tab_glyph(&Mark::Working), TabGlyph::Spinner);
        assert_eq!(
            tab_glyph(&Mark::NeedsYou {
                why: NeedsYou::Password
            }),
            TabGlyph::Needs(NeedsYou::Password)
        );
        assert_eq!(
            tab_glyph(&Mark::Failed {
                failure: TurnFailure::Refusal
            }),
            TabGlyph::Failed
        );
    }

    #[test]
    fn unread_is_a_weight_not_a_mark() {
        assert_eq!(weight(true), Weight::Unread);
        assert_eq!(weight(false), Weight::Read);
    }
}
