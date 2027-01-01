//! What the Quick panel shows: whether it has been asked anything, and
//! Claude's answer to the last question, folded from the Chat's timeline.
//! Plain data; `state::quick` keeps it current.

use crate::model::rows::is_users;
use concierge_client::Author;

use crate::model::timeline::{FailedTurn, Item, NoticeText, Timeline};

/// Where the Quick panel is with its question.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Nothing asked yet: the panel is just its box.
    #[default]
    Idle,
    /// A question is on its way: the Chat being created, or Claude yet to
    /// write anything.
    Asking,
    /// Claude is answering, or has answered.
    Answering,
}

impl Phase {
    /// The Chat reported `answer` for the question being asked.
    pub(crate) const fn answered(self, answer: &Answer) -> Self {
        match self {
            Self::Asking if answer.has_content() => Self::Answering,
            phase => phase,
        }
    }

    /// Where the panel goes when a question didn't go out. Without a Chat it
    /// shrinks back to its box; with one, the earlier answer stays.
    pub(crate) const fn after_failure(has_chat: bool) -> Self {
        if has_chat {
            Self::Answering
        } else {
            Self::Idle
        }
    }

    /// Whether the panel has grown to show an answer.
    pub(crate) const fn is_expanded(self) -> bool {
        !matches!(self, Self::Idle)
    }
}

/// Claude's answer to one question, as compact as the panel shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Answer {
    /// What Claude wrote, finished messages and the one still streaming.
    pub(crate) text: String,
    /// Claude is still writing.
    pub(crate) streaming: bool,
    /// How many tools Claude used for it.
    pub(crate) tools: usize,
    /// The last thing that happened to the turn, worded when the panel draws
    /// it, in the language on screen then.
    pub(crate) notice: Option<NoticeText>,
    /// Why the turn failed, when it did, and when, in milliseconds since the
    /// Unix epoch.
    pub(crate) failure: Option<(FailedTurn, u64)>,
    /// Claude waits for the user to allow something. The panel can't ask;
    /// the Main window can.
    pub(crate) needs_permission: bool,
    /// Claude asked Questions the panel shows for the user to answer.
    pub(crate) asks: bool,
}

impl Answer {
    /// The answer to the `question`th question of `timeline`, counting from
    /// one. Empty until that question is in the history.
    pub(crate) fn to_question(timeline: &Timeline, question: usize) -> Self {
        let waiting = Self {
            needs_permission: !timeline.prompts().is_empty(),
            asks: !timeline.questions().is_empty(),
            ..Self::default()
        };
        let Some(start) = question_index(timeline.items(), question) else {
            return waiting;
        };
        let mut answer = waiting;
        let mut parts: Vec<&str> = Vec::new();
        // The turn ends where the next question starts, such as one asked
        // in the Main window.
        let next = question_index(timeline.items(), question + 1);
        let end = next.unwrap_or(timeline.items().len());
        // What a Subagent writes and the tools it calls are its own; the
        // panel shows Claude's answer.
        let claudes = (start + 1..end)
            .filter(|&index| timeline.owner(index).is_none())
            .filter_map(|index| Some((index, timeline.items().get(index)?)));
        for (index, item) in claudes {
            match item {
                // A local slash command's output answers the question too.
                Item::Message {
                    author: Author::Claude,
                    text,
                    ..
                }
                | Item::CommandOutput { text, .. } => parts.push(text),
                Item::Tool(_) => answer.tools += 1,
                Item::Notice { text, .. } => answer.notice = Some(text.clone()),
                Item::Failure(failed) => {
                    answer.failure = Some((failed.clone(), timeline.stamp(index)));
                }
                Item::Message { .. }
                | Item::Output { .. }
                | Item::Questions(_)
                | Item::Permission(_) => {}
            }
        }
        if let Some(partial) = timeline.partial().filter(|_| next.is_none()) {
            parts.push(partial);
            answer.streaming = true;
        }
        answer.text = parts.join("\n\n");
        answer
    }

    /// Whether there is anything to show yet.
    pub(crate) const fn has_content(&self) -> bool {
        !self.text.is_empty()
            || self.tools > 0
            || self.notice.is_some()
            || self.failure.is_some()
            || self.needs_permission
            || self.asks
    }
}

/// Where the `question`th message from the user is, counting from one.
fn question_index(items: &[Item], question: usize) -> Option<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| is_users(item))
        .nth(question.checked_sub(1)?)
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use concierge_client::{
        Author, Entry, EntryKind, PermissionPrompt, TaskInfo, TaskState, TaskStatus, Update,
    };

    use super::{Answer, Phase};
    use crate::model::timeline::Timeline;
    use crate::model::timeline::tests::{entry, message};

    /// The timeline tests' Task state with `partial` as its streaming answer
    /// and `prompts` waiting, while Claude works.
    fn state(partial: Option<&str>, prompts: Vec<PermissionPrompt>) -> TaskState {
        let base = crate::model::timeline::tests::state(partial, prompts);
        TaskState {
            task: TaskInfo {
                status: TaskStatus::Working,
                ..base.task
            },
            ..base
        }
    }

    fn timeline(history: Vec<Entry>, partial: Option<&str>) -> Timeline {
        Timeline::new(history, &state(partial, Vec::new()))
    }

    #[test]
    fn an_answer_stops_where_the_next_question_starts() {
        let history = vec![
            message(1, Author::User, "Plan my week"),
            message(2, Author::Claude, "Monday: gym."),
            message(3, Author::User, "And the weekend?"),
            message(4, Author::Claude, "Saturday: rest."),
        ];

        let first = Answer::to_question(&timeline(history, Some("Sunday")), 1);

        assert_eq!(first.text, "Monday: gym.");
        assert!(!first.streaming);
    }

    #[test]
    fn the_panel_grows_only_once_claude_has_something_to_show() {
        let asking = Phase::Asking;
        assert!(asking.is_expanded());
        assert!(!Phase::Idle.is_expanded());

        assert_eq!(asking.answered(&Answer::default()), Phase::Asking);

        let streaming = Answer::to_question(&timeline(Vec::new(), Some("Hel")), 1);
        let started = Answer {
            text: "Hel".to_owned(),
            streaming: true,
            ..Answer::default()
        };
        assert_eq!(asking.answered(&started), Phase::Answering);
        // Text streaming before the question is in the history isn't an
        // answer to it.
        assert!(!streaming.has_content());
    }

    #[test]
    fn a_question_that_never_went_out_shrinks_the_panel_back_unless_a_chat_is_open() {
        assert_eq!(Phase::after_failure(false), Phase::Idle);
        assert_eq!(Phase::after_failure(true), Phase::Answering);
    }

    #[test]
    fn the_answer_is_what_claude_wrote_after_the_question_then_what_is_streaming() {
        let history = vec![
            message(1, Author::User, "What's on my calendar?"),
            message(2, Author::Claude, "Let me look."),
            entry(
                3,
                EntryKind::ToolCall {
                    call: "c1".to_owned(),
                    tool: "Read".to_owned(),
                    input: "{}".to_owned(),
                },
            ),
        ];

        let answer = Answer::to_question(&timeline(history, Some("Two meetings")), 1);

        assert_eq!(answer.text, "Let me look.\n\nTwo meetings");
        assert!(answer.streaming);
        assert_eq!(answer.tools, 1);
        assert!(answer.has_content());
    }

    #[test]
    fn a_follow_up_shows_only_its_own_answer() {
        let mut shown = timeline(
            vec![
                message(1, Author::User, "First"),
                message(2, Author::Claude, "One"),
            ],
            None,
        );

        assert_eq!(Answer::to_question(&shown, 2), Answer::default());

        shown.apply(Update::Entry {
            entry: message(3, Author::User, "Second"),
        });
        shown.apply(Update::Entry {
            entry: message(4, Author::Claude, "Two"),
        });
        assert_eq!(Answer::to_question(&shown, 2).text, "Two");
    }

    #[test]
    fn a_permission_request_is_part_of_the_answer_and_a_failed_turn_says_why() {
        let prompt = PermissionPrompt {
            request: "r1".to_owned(),
            tool: "Write".to_owned(),
            display_name: None,
            description: None,
            input: "{}".to_owned(),
            reason: None,
            blocked_path: None,
            why: concierge_core::AskReason::ApprovalMode,
            trigger: None,
            allow_for_task: None,
            agent: None,
        };
        let mut shown = Timeline::new(
            vec![message(1, Author::User, "Save it")],
            &state(None, vec![prompt]),
        );

        let waiting = Answer::to_question(&shown, 1);
        assert!(waiting.needs_permission);
        assert!(waiting.has_content());

        shown.apply(Update::TurnFinished {
            outcome: concierge_client::TurnOutcome::Failed {
                message: "claude exited".to_owned(),
            },
        });
        let failed = Answer::to_question(&shown, 1);
        assert_eq!(
            failed.failure.map(|(failed, _)| failed.message).as_deref(),
            Some("claude exited")
        );
        assert_eq!(failed.notice, None);
    }
}
