//! Picking an Approval mode: which picks ask first, what they ask, and which
//! mode the app marks as a warning (ADR 0084).

use concierge_core::ApprovalMode;

/// The title of the question before Never ask.
pub(crate) const NEVER_ASK_TITLE: &str = "Use Never ask?";

/// What the question before Never ask says.
pub(crate) const NEVER_ASK_DETAIL: &str = "Never ask lets the agent delete files for good without \
     asking you first, and an Automation in it does that with nobody watching. The Access level \
     still limits what the Task can reach.";

/// The button that goes ahead with Never ask.
pub(crate) const USE_NEVER_ASK: &str = "Use Never ask";

/// The question that comes first when a pick would start Never ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NeverAskQuestion {
    pub(crate) title: &'static str,
    pub(crate) detail: &'static str,
    /// The confirm button's label; the other button is Cancel.
    pub(crate) confirm: &'static str,
}

/// The question picking `to` asks while the mode is `from`, or `None` when
/// the pick goes ahead at once. Only starting Never ask asks; leaving it
/// never does.
pub(crate) const fn ask_before(from: ApprovalMode, to: ApprovalMode) -> Option<NeverAskQuestion> {
    match (from, to) {
        (ApprovalMode::NeverAsk, _) | (_, ApprovalMode::Ask | ApprovalMode::Auto) => None,
        (_, ApprovalMode::NeverAsk) => Some(NeverAskQuestion {
            title: NEVER_ASK_TITLE,
            detail: NEVER_ASK_DETAIL,
            confirm: USE_NEVER_ASK,
        }),
    }
}

/// Whether the app shows `mode` in the theme's warning colour: the mode
/// that never stops to ask.
pub(crate) const fn is_warning(mode: ApprovalMode) -> bool {
    matches!(mode, ApprovalMode::NeverAsk)
}

#[cfg(test)]
mod tests {
    use concierge_core::ApprovalMode;

    use super::{USE_NEVER_ASK, ask_before, is_warning};

    #[test]
    fn starting_never_ask_asks_first_with_the_contracts_words() {
        for from in [ApprovalMode::Ask, ApprovalMode::Auto] {
            let question = ask_before(from, ApprovalMode::NeverAsk).unwrap();
            assert_eq!(question.confirm, USE_NEVER_ASK);
            assert!(
                question
                    .detail
                    .starts_with("Never ask lets the agent delete files for good")
            );
            assert!(question.detail.ends_with("what the Task can reach."));
        }
    }

    #[test]
    fn leaving_never_ask_and_every_other_pick_go_ahead_at_once() {
        for to in ApprovalMode::ALL {
            assert_eq!(ask_before(ApprovalMode::NeverAsk, to), None);
        }
        for from in [ApprovalMode::Ask, ApprovalMode::Auto] {
            assert_eq!(ask_before(from, ApprovalMode::Ask), None);
            assert_eq!(ask_before(from, ApprovalMode::Auto), None);
        }
    }

    #[test]
    fn only_never_ask_is_marked_as_a_warning() {
        assert!(is_warning(ApprovalMode::NeverAsk));
        assert!(!is_warning(ApprovalMode::Auto));
        assert!(!is_warning(ApprovalMode::Ask));
    }
}
