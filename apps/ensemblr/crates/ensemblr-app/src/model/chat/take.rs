//! Queued messages taken back to edit whose answer is still out: one take
//! per click on Edit, asked again under the same id after every reconnect,
//! until the daemon says who has the message (ADR 0294). It is the only one
//! to say so; nothing here reads the queue or the timeline.

use ensemblr_client::{ClientError, Failure, Taken};
use ensemblr_core::message::{Message, PromptId, TakeId};
use ensemblr_core::{SessionId, WorkspaceId};

use super::{ChatTabs, TabKey};
use crate::strings::chat::composer::QUEUED_GONE;
use crate::strings::failures;

/// One click on Edit, until its answer settles it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Take {
    /// The app's id for it, the same each time it asks.
    pub(crate) id: TakeId,
    /// The Session's Workspace, whose daemon is asked.
    pub(crate) workspace: WorkspaceId,
    /// The Session.
    pub(crate) session: SessionId,
    /// The id the message was queued under.
    pub(crate) prompt_id: PromptId,
    /// The message as its row showed it.
    pub(crate) copy: Message,
    /// How often it was asked. Only the latest ask's answer counts.
    pub(crate) asks: u32,
}

impl Take {
    /// What `answer` leaves for the composer: a message, blank when somebody
    /// else has it, and what the strip says. `None` for a lost answer, which
    /// leaves the take waiting for the next reconnect.
    ///
    /// A refusal means this ask took nothing, so the row keeps the message.
    /// Asked again, only [`Failure::TurnRunning`] and
    /// [`Failure::SessionClosed`] say the row is there: after any other refusal
    /// an earlier ask may have taken it, and the app's copy goes back.
    fn settled(&self, answer: &Result<Taken, ClientError>) -> Option<(Message, String)> {
        Some(match answer {
            Ok(Taken::You { message }) => (message.clone(), String::new()),
            Ok(Taken::Session | Taken::Another) => (Message::default(), QUEUED_GONE.to_string()),
            Ok(Taken::Unknown) => (self.copy.clone(), String::new()),
            Err(error @ ClientError::Daemon(failure)) => {
                let kept = self.asks == 1
                    || matches!(
                        failure,
                        Failure::TurnRunning | Failure::SessionClosed { .. }
                    );
                let message = if kept {
                    Message::default()
                } else {
                    self.copy.clone()
                };
                (message, failures::of(error))
            }
            Err(_) => return None,
        })
    }
}

impl ChatTabs {
    /// Whether a take of `prompt_id` waits for its answer.
    pub(crate) fn is_taking(&self, prompt_id: PromptId) -> bool {
        self.takes.iter().any(|take| take.prompt_id == prompt_id)
    }

    /// Whether `tab` waits for a message taken back to edit.
    pub(crate) fn awaits_take(&self, tab: TabKey) -> bool {
        self.takes
            .iter()
            .any(|take| TabKey::Session(take.session) == tab)
    }

    /// Take `id`, asked once more; `None` once it is settled.
    pub(crate) fn asking(&mut self, id: TakeId) -> Option<Take> {
        let take = self.takes.iter_mut().find(|take| take.id == id)?;
        take.asks += 1;
        Some(take.clone())
    }

    /// Settles `asked` by its `answer`, leaving its tab's composer the message
    /// and the words for it. An answer to an ask that isn't the latest changes
    /// nothing; a lost one only says why.
    pub(crate) fn answered(&mut self, asked: &Take, answer: &Result<Taken, ClientError>) {
        let Some(at) = self.takes.iter().position(|take| take == asked) else {
            return;
        };
        let (message, why) = match (asked.settled(answer), answer) {
            (Some(settled), _) => {
                self.takes.remove(at);
                settled
            }
            (None, Err(error)) => (Message::default(), failures::of(error)),
            (None, Ok(_)) => return,
        };
        self.keep_unstored(TabKey::Session(asked.session), message, why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A take of "mine" in Session 5, asked `asks` times, and the tabs that
    /// wait for it.
    fn taking(asks: u32) -> (ChatTabs, Take) {
        let take = Take {
            id: TakeId::from_uuid(uuid::Uuid::from_u128(1)),
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            session: SessionId::from_uuid(uuid::Uuid::from_u128(5)),
            prompt_id: PromptId::from_uuid(uuid::Uuid::from_u128(3)),
            copy: Message::text("mine"),
            asks,
        };
        let tabs = ChatTabs {
            takes: vec![take.clone()],
            ..ChatTabs::default()
        };
        (tabs, take)
    }

    /// The text `answer` to ask number `asks` leaves the composer, and whether
    /// the take still waits.
    fn left(asks: u32, answer: &Result<Taken, ClientError>) -> (String, bool) {
        let (mut tabs, take) = taking(asks);
        tabs.answered(&take, answer);
        let tab = TabKey::Session(take.session);
        let (message, _) = tabs.unstored.remove(&tab).unwrap();
        (message.text, tabs.awaits_take(tab))
    }

    #[test]
    fn each_answer_leaves_the_message_with_one_owner() {
        let refused = |failure| Err(ClientError::Daemon(failure));
        let whole = Message::text("whole");
        let closed = Failure::SessionClosed {
            session: taking(1).1.session,
        };
        for (asks, answer, text, waits) in [
            (1, Ok(Taken::You { message: whole }), "whole", false),
            (1, Ok(Taken::Session), "", false),
            (2, Ok(Taken::Another), "", false),
            (2, Ok(Taken::Unknown), "mine", false),
            (1, refused(Failure::TurnRunning), "", false),
            (2, refused(Failure::TurnRunning), "", false),
            (1, refused(closed.clone()), "", false),
            (2, refused(closed), "", false),
            (2, refused(Failure::Internal), "mine", false),
            (1, Err(ClientError::Disconnected), "", true),
        ] {
            let said = format!("{answer:?} to ask {asks}");
            assert_eq!(left(asks, &answer), (text.to_owned(), waits), "{said}");
        }
    }

    #[test]
    fn a_late_answer_to_an_earlier_ask_changes_nothing() {
        let (mut tabs, first) = taking(1);
        let second = tabs.asking(first.id).unwrap();
        tabs.answered(&first, &Err(ClientError::Daemon(Failure::TurnRunning)));
        assert_eq!(tabs.takes, [second]);
        assert!(tabs.unstored.is_empty());
    }
}
