//! What needs the user: a permission request and the agent's Questions,
//! each as a card while it waits and as one line once resolved.

use gpui::SharedString;

use super::ToolKind;
use crate::parts::Asker;

/// A permission request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Approval {
    /// Waiting for the user, as the attention card.
    Pending(ApprovalCard),
    /// Answered or withdrawn, as one line.
    Resolved {
        /// How it ended.
        outcome: ApprovalOutcome,
        /// The outcome in a word, in ink: "Allowed".
        word: SharedString,
        /// Why it asked, or the tool and its target: what comes before the
        /// trigger.
        sentence: SharedString,
        /// What made it ask, in mono.
        trigger: Option<SharedString>,
        /// The words that follow the trigger, in a language that puts some
        /// of the sentence after its target.
        sentence_after: Option<SharedString>,
        /// What a lasting allow covers, under it.
        lasting: Option<SharedString>,
    },
}

/// How a permission request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalOutcome {
    /// The user allowed it.
    Allowed,
    /// The user denied it.
    Denied,
    /// It went before anyone answered.
    Withdrawn,
}

/// A permission request waiting for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalCard {
    /// Handed back with the user's answer.
    pub request: SharedString,
    /// Which sub-agent asks, in words, when it isn't the chat's own agent.
    pub asker: Option<Asker>,
    /// The call's kind, for its icon.
    pub kind: ToolKind,
    /// The call in words: "Claude wants to run a command".
    pub title: SharedString,
    /// What kind of thing it is, under the title.
    pub subtitle: Option<SharedString>,
    /// Which of several waiting requests it is: "1 of 2".
    pub position: Option<(usize, usize)>,
    /// Why it asks.
    pub why: Option<Why>,
    /// What made it ask, quoted in mono.
    pub trigger: Option<SharedString>,
    /// What the agent said about it.
    pub reason: Option<SharedString>,
    /// A note on why it can't be answered now.
    pub held: Option<SharedString>,
    /// The call's input, under Details.
    pub input: SharedString,
    /// Whether Details is open.
    pub details_open: bool,
    /// Deny, the lasting allow and the one-time allow, in that order.
    pub choices: Vec<Choice>,
}

/// Why a card asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Why {
    pub sentence: SharedString,
    /// How loud it is.
    pub tone: WhyTone,
}

/// How loud a card's reason is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyTone {
    /// The plain why.
    Plain,
    /// A routine reason, as a note: it shows only under Details.
    Note,
    /// Something that can't be undone: the triangle, in the danger colour.
    Warning,
}

/// One of a card's answers, as a button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// Handed back with the user's answer.
    pub id: SharedString,
    pub label: SharedString,
    /// What the answer covers beyond this call: its tooltip, and the line
    /// beside it on its own row under the answers to this call.
    pub tooltip: Option<SharedString>,
    /// How loud it is.
    pub style: ChoiceStyle,
    /// Whether it can't be pressed now.
    pub disabled: bool,
    /// Whether the answer is on its way.
    pub loading: bool,
}

/// How loud a button is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceStyle {
    /// The one thing to do: the accent.
    Primary,
    /// A real choice beside it.
    Outline,
    /// Quiet.
    Ghost,
}

/// The agent's Questions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Questions {
    /// Waiting for the user, as one line with the diamond; the card itself
    /// is the app's, drawn in an [`super::Entry::Slot`].
    Waiting(SharedString),
    /// Answered or declined.
    Answered(Answered),
}

/// Questions the user answered or declined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    /// What the panel's head says: "You answered 3 questions", or for a
    /// declined set what happened to it.
    pub title: SharedString,
    /// Each Question with its answer, in the order they were asked.
    pub asked: Vec<Asked>,
    /// Whether the user declined them: the head alone says so.
    pub declined: bool,
    /// How long the user took; `None` when it isn't known.
    pub took: Option<std::time::Duration>,
}

/// One Question and its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// Its short label, shown as a chip; `None` when it has none.
    pub header: Option<SharedString>,
    /// The Question, whole.
    pub question: SharedString,
    /// What the user picked or wrote, one entry for each pick of a
    /// multi-select; empty for no answer.
    pub picks: Vec<SharedString>,
    /// The note they added.
    pub notes: Option<SharedString>,
}
