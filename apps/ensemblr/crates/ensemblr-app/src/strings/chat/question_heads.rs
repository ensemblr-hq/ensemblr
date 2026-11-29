//! The heads of a Questions panel: answered, dismissed or withdrawn.

use crate::strings::tr_with;

/// The head of a panel of `total` Questions of which `answered` got an
/// answer: "You answered 3 questions", "You answered 2 of 3 questions", or
/// "You left 2 questions unanswered".
pub(crate) fn answered_questions(answered: usize, total: usize) -> String {
    if answered == 0 {
        tr_with("chat-timeline-questions-left", &[("total", total.into())])
    } else if answered == total {
        tr_with(
            "chat-timeline-questions-answered",
            &[("total", total.into())],
        )
    } else {
        tr_with(
            "chat-timeline-questions-answered-of",
            &[("answered", answered.into()), ("total", total.into())],
        )
    }
}

/// The head of a panel of `total` Questions the user dismissed.
pub(crate) fn dismissed_questions(total: usize) -> String {
    tr_with(
        "chat-timeline-questions-dismissed",
        &[("total", total.into())],
    )
}

/// The head of a panel of `total` Questions the agent withdrew.
pub(crate) fn withdrawn_questions(total: usize) -> String {
    tr_with(
        "chat-timeline-questions-withdrawn",
        &[("total", total.into())],
    )
}
