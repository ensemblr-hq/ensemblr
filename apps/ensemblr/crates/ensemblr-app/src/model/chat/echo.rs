//! Prompts sent and not yet recorded: each shows in its tab's timeline the
//! moment Send is pressed, as the user wrote it, text and chips, "Sending…"
//! under it, until the daemon records it (Concierge ADR 0052's pattern).
//! They live in `AppState` ([`ChatTabs::echoes`]), keyed by tab, so a
//! draft tab's first prompt shows before its Session exists, moves with
//! the tab when the Session adopts it, and a timeline made later (the tab
//! opened again) still shows it.
//!
//! The daemon records a prompt once the Harness took it, which can take
//! seconds: the turn's checkpoint, the Harness starting. The app names
//! each prompt it sends ([`PromptId`], on `SendMessage` and `NewSession`),
//! the daemon keeps the id on the recorded `UserPrompt`, through the queue
//! too, and the recorded prompt takes its echo's place by that id, in the
//! same fold: whatever the daemon stored as its text, and however often
//! the same words were sent. A prompt recorded without an id (the CLI, an
//! agent, an older app) shows as the daemon recorded it and retires
//! nothing.
//!
//! One sent while a turn runs stays out of the timeline until the daemon
//! says what it did: it may steer it in or queue it, and a queued one never
//! shows before the queue's strip does. A queued one shows as sending once
//! the queue it was seen in let it go. One the daemon refuses, or can't be
//! sent, stays failed with why, Retry and Edit, unless the refusal says the
//! queue holds it or another edit took it from there: a message has one owner,
//! and then it isn't this one (ADR 0294).

use ensemblr_client::{AgentFailure, ClientError, Failure};
use ensemblr_core::message::{Message, PromptId};

use super::{ChatTabs, TabKey};
use crate::strings::failures;

/// A prompt sent and not yet recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Echo {
    /// The app's id for its row and its recoveries.
    pub(crate) id: u64,
    /// The id it was sent under, which its recorded prompt carries back.
    pub(crate) prompt_id: PromptId,
    /// What was sent.
    pub(crate) message: Message,
    /// Where it is.
    pub(crate) state: EchoState,
}

/// Where an echo is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EchoState {
    /// On its way: the daemon hasn't recorded it.
    Sending,
    /// Sent while a turn runs: the daemon hasn't said yet whether it
    /// steers it in or queues it, so it shows nowhere.
    Deciding,
    /// The daemon queued it behind the running turn.
    Queued,
    /// It wasn't sent, for this reason.
    Failed(String),
    /// The daemon refused it for this reason, and the queue's row or whoever
    /// took that row to edit has it: this shows nowhere and goes once the
    /// reason is said.
    Held(String),
}

impl EchoState {
    /// Where a message the daemon didn't take stands, by the `error` it got:
    /// elsewhere when the refusal says who has it, else failed.
    pub(crate) fn unsent(error: &ClientError) -> Self {
        let why = failures::of(error);
        match error {
            ClientError::Daemon(Failure::Agent(
                AgentFailure::PlanToolDisconnected { held: true, .. }
                | AgentFailure::QueuedMessageTaken { .. },
            )) => Self::Held(why),
            _ => Self::Failed(why),
        }
    }
}

/// A new prompt's id: a UUID v7, as the daemon's ids are.
pub(crate) fn new_prompt_id() -> PromptId {
    PromptId::from_uuid(uuid::Uuid::now_v7())
}

impl Echo {
    /// Whether its row shows: one the daemon is deciding on never; a
    /// queued one only once it left the queue it was seen in (`queued`
    /// holds the prompt ids in it now, `listed` every one seen in it) and
    /// while the turn it waited for runs on (`at_work`).
    pub(crate) fn shows(&self, queued: &[PromptId], listed: &[PromptId], at_work: bool) -> bool {
        match self.state {
            EchoState::Sending | EchoState::Failed(_) => true,
            EchoState::Deciding | EchoState::Held(_) => false,
            EchoState::Queued => {
                at_work && listed.contains(&self.prompt_id) && !queued.contains(&self.prompt_id)
            }
        }
    }
}

/// The echoes the prompts recorded under `recorded` retire, by their ids.
pub(crate) fn retired(echoes: &[Echo], recorded: impl IntoIterator<Item = PromptId>) -> Vec<u64> {
    let recorded: Vec<PromptId> = recorded.into_iter().collect();
    echoes
        .iter()
        .filter(|echo| recorded.contains(&echo.prompt_id))
        .map(|echo| echo.id)
        .collect()
}

impl ChatTabs {
    /// Shows `message`, sent from `key`'s tab as `prompt_id`, until the
    /// daemon records it, starting in `state`; its id.
    pub(crate) fn echo(
        &mut self,
        key: TabKey,
        message: Message,
        (prompt_id, state): (PromptId, EchoState),
    ) -> u64 {
        self.next_echo += 1;
        let id = self.next_echo;
        self.echoes.entry(key).or_default().push(Echo {
            id,
            prompt_id,
            message,
            state,
        });
        id
    }

    /// The echo `key`'s tab sent as `prompt_id`, by its id.
    pub(crate) fn echo_sent_as(&self, key: TabKey, prompt_id: PromptId) -> Option<u64> {
        self.echoes_of(key)
            .iter()
            .find(|echo| echo.prompt_id == prompt_id)
            .map(|echo| echo.id)
    }

    /// `key`'s tab's echoes, oldest first.
    pub(crate) fn echoes_of(&self, key: TabKey) -> &[Echo] {
        self.echoes.get(&key).map_or(&[], Vec::as_slice)
    }

    /// Echo `id`, whichever tab holds it now.
    pub(crate) fn echo_mut(&mut self, id: u64) -> Option<&mut Echo> {
        self.echoes
            .values_mut()
            .flat_map(|echoes| echoes.iter_mut())
            .find(|echo| echo.id == id)
    }

    /// Leaves `message` with `key`'s tab for its composer to take back,
    /// saying `why`. What was left before stays, in front.
    pub(crate) fn give_back(&mut self, key: TabKey, message: Message, why: String) {
        let message = match self.given_back.remove(&key) {
            Some((earlier, _)) => crate::model::chat::composer::appended(earlier, message),
            None => message,
        };
        self.given_back.insert(key, (message, why));
    }

    /// Puts echo `id` in `state`; whether it changed.
    pub(crate) fn set_echo(&mut self, id: u64, state: EchoState) -> bool {
        match self.echo_mut(id) {
            Some(echo) if echo.state != state => {
                echo.state = state;
                true
            }
            _ => false,
        }
    }

    /// Takes echo `id` out: Edit puts its message back in the composer.
    pub(crate) fn take_echo(&mut self, id: u64) -> Option<Echo> {
        let mut taken = None;
        for echoes in self.echoes.values_mut() {
            if let Some(at) = echoes.iter().position(|echo| echo.id == id) {
                taken = Some(echoes.remove(at));
                break;
            }
        }
        self.echoes.retain(|_, echoes| !echoes.is_empty());
        taken
    }

    /// The daemon recorded echoes `ids`: they go. Whether any went.
    pub(crate) fn retire(&mut self, ids: &[u64]) -> bool {
        let before: usize = self.echoes.values().map(Vec::len).sum();
        for echoes in self.echoes.values_mut() {
            echoes.retain(|echo| !ids.contains(&echo.id));
        }
        self.echoes.retain(|_, echoes| !echoes.is_empty());
        before != self.echoes.values().map(Vec::len).sum::<usize>()
    }

    /// The queued message sent as `prompt_id` left the queue unsent
    /// (removed, or taken back to edit): its echo goes.
    pub(crate) fn unqueue(&mut self, prompt_id: PromptId) {
        for echoes in self.echoes.values_mut() {
            echoes.retain(|echo| echo.prompt_id != prompt_id);
        }
        self.echoes.retain(|_, echoes| !echoes.is_empty());
    }

    /// `from`'s echoes are `to`'s now: a draft tab became its Session's.
    pub(crate) fn move_echoes(&mut self, from: TabKey, to: TabKey) {
        if let Some(moved) = self.echoes.remove(&from) {
            self.echoes.entry(to).or_default().extend(moved);
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::message::{Message, PromptId};

    use super::{EchoState, retired};
    use crate::model::chat::{ChatTabs, TabKey};

    fn prompt_id(n: u128) -> PromptId {
        PromptId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn a_recorded_prompt_retires_the_echo_sent_under_its_id_only() {
        let mut tabs = ChatTabs::default();
        let key = TabKey::Draft(1);
        let first = tabs.echo(key, Message::text("fix it"), sending(1));
        let second = tabs.echo(key, Message::text("fix it"), sending(2));
        let echoes = tabs.echoes_of(key).to_vec();
        // The same words twice: the second recorded first retires the
        // second, not the oldest.
        assert_eq!(retired(&echoes, [prompt_id(2)]), [second]);
        assert_eq!(
            retired(&echoes, [prompt_id(1), prompt_id(2)]),
            [first, second]
        );
        // A prompt recorded with no id, or another's, retires nothing.
        assert_eq!(retired(&echoes, [prompt_id(9)]), Vec::<u64>::new());
        assert!(tabs.retire(&[second]));
        assert_eq!(tabs.echoes_of(key)[0].id, first);
    }

    #[test]
    fn a_failed_echo_stays_until_it_is_retried_or_taken_back() {
        let mut tabs = ChatTabs::default();
        let key = TabKey::Draft(1);
        let id = tabs.echo(key, Message::text("fix it"), sending(1));
        assert!(tabs.set_echo(id, EchoState::Failed("Not connected".into())));
        assert!(!tabs.set_echo(id, EchoState::Failed("Not connected".into())));
        let taken = tabs.take_echo(id).map(|echo| echo.message.text);
        assert_eq!(taken.as_deref(), Some("fix it"));
        assert!(tabs.echoes.is_empty());
    }

    fn sending(n: u128) -> (PromptId, EchoState) {
        (prompt_id(n), EchoState::Sending)
    }

    #[test]
    fn a_queued_echo_shows_only_once_it_left_the_queue_while_the_turn_runs() {
        let mut tabs = ChatTabs::default();
        let key = TabKey::Draft(1);
        let id = tabs.echo(
            key,
            Message::text("then this"),
            (prompt_id(3), EchoState::Deciding),
        );
        let shows = |tabs: &ChatTabs, queued: &[PromptId], listed: &[PromptId], at_work| {
            tabs.echoes_of(key)[0].shows(queued, listed, at_work)
        };
        let me = [prompt_id(3)];
        assert!(!shows(&tabs, &[], &[], true), "the daemon decides: nowhere");
        tabs.set_echo(id, EchoState::Queued);
        assert!(!shows(&tabs, &[], &[], true), "queued, the strip not yet");
        assert!(!shows(&tabs, &me, &me, true), "the strip shows it");
        assert!(shows(&tabs, &[], &me, true), "left the queue: sending");
        assert!(!shows(&tabs, &[], &me, false), "the turn ended without it");
        assert_eq!(tabs.echo_sent_as(key, prompt_id(3)), Some(id));
        tabs.unqueue(prompt_id(3));
        assert_eq!(tabs.echoes_of(key), []);
    }

    #[test]
    fn a_draft_tabs_echoes_move_to_its_session() {
        let mut tabs = ChatTabs::default();
        let session = TabKey::Session(ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(
            5,
        )));
        tabs.echo(TabKey::Draft(1), Message::text("hello"), sending(4));
        tabs.move_echoes(TabKey::Draft(1), session);
        assert_eq!(tabs.echoes_of(TabKey::Draft(1)), []);
        assert_eq!(tabs.echoes_of(session)[0].message.text, "hello");
    }
}
