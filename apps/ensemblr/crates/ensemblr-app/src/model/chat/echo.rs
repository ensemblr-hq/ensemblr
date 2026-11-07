//! Prompts sent and not yet recorded: each shows in its tab's timeline the
//! moment Send is pressed, as the user wrote it, text and chips, "Sending…"
//! under it, until the daemon records it (Concierge ADR 0052's pattern).
//! They live in `AppState` ([`ChatTabs::echoes`]), keyed by tab, so a
//! draft tab's first prompt shows before its Session exists, moves with
//! the tab when the Session adopts it, and a timeline made later (the tab
//! opened again) still shows it.
//!
//! The daemon records a prompt once the Harness took it, which can take
//! seconds: the turn's checkpoint, the Harness starting. An echo retires
//! when a recorded prompt with its text lands no earlier than its Send:
//! the daemon runs on this Machine and stamps entries with the same clock,
//! so an older prompt with the same words never takes its place, and no
//! frame shows both.
//!
//! One the daemon queues stays out of the timeline while the queue's strip
//! shows it, and shows again as sending once it left the queue. One it
//! refuses, or can't be sent, stays failed with why, Retry and Edit.

use ensemblr_core::message::Message;

use super::{ChatTabs, TabKey};

/// How much earlier than its Send a recorded prompt may be stamped and
/// still be the echo's: the app and the daemon read one clock, a moment
/// apart.
pub(crate) const SLACK_MS: i64 = 1_000;

/// Now, in Unix milliseconds, by the system's clock, which the daemon on
/// this Machine stamps entries with.
pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// A prompt sent and not yet recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Echo {
    /// The app's id for it, for its row and its recoveries.
    pub(crate) id: u64,
    /// What was sent.
    pub(crate) message: Message,
    /// When Send was pressed, in Unix milliseconds.
    pub(crate) sent_at: i64,
    /// Where it is.
    pub(crate) state: EchoState,
}

/// Where an echo is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EchoState {
    /// On its way: the daemon hasn't recorded it.
    Sending,
    /// The daemon queued it behind the running turn.
    Queued,
    /// It wasn't sent, for this reason.
    Failed(String),
}

impl Echo {
    /// Whether the prompt the daemon recorded as `text` at `at` (Unix
    /// milliseconds) is this one.
    pub(crate) fn recorded_as(&self, text: &str, at: i64) -> bool {
        !matches!(self.state, EchoState::Failed(_))
            && self.message.text == text
            && at.saturating_add(SLACK_MS) >= self.sent_at
    }

    /// Whether its row shows: a queued one only once it left the queue
    /// (`queued` holds the texts still in it) and while the turn it waited
    /// for runs on (`at_work`).
    pub(crate) fn shows(&self, queued: &[&str], at_work: bool) -> bool {
        match self.state {
            EchoState::Sending | EchoState::Failed(_) => true,
            EchoState::Queued => at_work && !queued.contains(&self.message.text.as_str()),
        }
    }
}

/// The echoes `recorded` retires, each recorded prompt `(text, at)` the
/// oldest echo it is.
pub(crate) fn retired<'a>(
    echoes: &[Echo],
    recorded: impl IntoIterator<Item = (&'a str, i64)>,
) -> Vec<u64> {
    let mut gone = Vec::new();
    for (text, at) in recorded {
        let found = echoes
            .iter()
            .filter(|echo| !gone.contains(&echo.id))
            .find(|echo| echo.recorded_as(text, at));
        if let Some(echo) = found {
            gone.push(echo.id);
        }
    }
    gone
}

impl ChatTabs {
    /// Shows `message`, sent from `key`'s tab at `sent_at`, until the
    /// daemon records it; its id.
    pub(crate) fn echo(&mut self, key: TabKey, message: Message, sent_at: i64) -> u64 {
        self.next_echo += 1;
        let id = self.next_echo;
        self.echoes.entry(key).or_default().push(Echo {
            id,
            message,
            sent_at,
            state: EchoState::Sending,
        });
        id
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

    /// Puts echo `id` in `state`; whether it was there.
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

    /// `key`'s queued message `text` left the queue without being sent
    /// (removed, or taken back to edit): its echo goes.
    pub(crate) fn unqueue(&mut self, key: TabKey, text: &str) {
        if let Some(echoes) = self.echoes.get_mut(&key)
            && let Some(at) = echoes
                .iter()
                .position(|echo| echo.state == EchoState::Queued && echo.message.text == text)
        {
            echoes.remove(at);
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
    use ensemblr_core::message::Message;

    use super::{EchoState, retired};
    use crate::model::chat::{ChatTabs, TabKey};

    const SENT: i64 = 1_000_000;

    #[test]
    fn a_recorded_prompt_retires_its_echo_and_never_an_older_one_with_the_same_words() {
        let mut tabs = ChatTabs::default();
        let key = TabKey::Draft(1);
        let first = tabs.echo(key, Message::text("fix it"), SENT);
        let second = tabs.echo(key, Message::text("fix it"), SENT + 10);
        let echoes = tabs.echoes_of(key).to_vec();
        // History before the Send is never the echo.
        assert!(retired(&echoes, [("fix it", SENT - 5_000)]).is_empty());
        // One recorded prompt retires one echo, the oldest.
        assert_eq!(retired(&echoes, [("fix it", SENT + 20)]), [first]);
        assert_eq!(
            retired(&echoes, [("fix it", SENT + 20), ("fix it", SENT + 30)]),
            [first, second]
        );
        assert!(retired(&echoes, [("other words", SENT + 20)]).is_empty());
        assert!(tabs.retire(&[first]));
        assert_eq!(tabs.echoes_of(key).len(), 1);
    }

    #[test]
    fn a_failed_echo_stays_until_it_is_retried_or_taken_back() {
        let mut tabs = ChatTabs::default();
        let key = TabKey::Draft(1);
        let id = tabs.echo(key, Message::text("fix it"), SENT);
        assert!(tabs.set_echo(id, EchoState::Failed("Not connected".into())));
        let echoes = tabs.echoes_of(key).to_vec();
        assert!(retired(&echoes, [("fix it", SENT + 20)]).is_empty());
        let taken = tabs.take_echo(id).map(|echo| echo.message.text);
        assert_eq!(taken.as_deref(), Some("fix it"));
        assert!(tabs.echoes.is_empty());
    }

    #[test]
    fn a_queued_echo_shows_once_it_left_the_queue_while_the_turn_runs() {
        let mut tabs = ChatTabs::default();
        let key = TabKey::Draft(1);
        let id = tabs.echo(key, Message::text("then this"), SENT);
        tabs.set_echo(id, EchoState::Queued);
        let echo = &tabs.echoes_of(key)[0];
        assert!(!echo.shows(&["then this"], true), "the strip shows it");
        assert!(echo.shows(&[], true), "left the queue: sending");
        assert!(!echo.shows(&[], false), "the turn ended without it");
        tabs.unqueue(key, "then this");
        assert!(tabs.echoes_of(key).is_empty());
    }

    #[test]
    fn a_draft_tabs_echoes_move_to_its_session() {
        let mut tabs = ChatTabs::default();
        let session = TabKey::Session(ensemblr_core::SessionId::from_uuid(
            uuid::Uuid::from_u128(5),
        ));
        tabs.echo(TabKey::Draft(1), Message::text("hello"), SENT);
        tabs.move_echoes(TabKey::Draft(1), session);
        assert!(tabs.echoes_of(TabKey::Draft(1)).is_empty());
        assert_eq!(tabs.echoes_of(session)[0].message.text, "hello");
    }
}
