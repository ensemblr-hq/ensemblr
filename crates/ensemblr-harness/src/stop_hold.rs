//! A user's Stop holds until the next message (ADR 0247). The agent can
//! still hold work when its turn ends: a Steer written mid-tool, a
//! Subagent's report, a background shell that finished. It starts a run for
//! it by itself, and the owner of the Session stops that run too.

use crate::event::Event;

/// What the agent is told when a Stop refuses one of its calls.
pub const STOPPED: &str = "The user stopped this turn. Do nothing until their next message.";

/// What the owner of a Session does with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopStep {
    /// Handle it as usual.
    Pass,
    /// Interrupt, then handle it as usual: the stopped turn started only now.
    Reassert,
    /// Interrupt, and drop it: it starts a run nobody asked for.
    Interrupt,
    /// Drop it: it belongs to a run nobody asked for.
    Drop,
}

/// Where one Session stands after a Stop. The owner of the Session keeps
/// one for as long as its Harness process runs.
#[derive(Debug, Default)]
pub struct StopHold(Phase);

/// The states of a [`StopHold`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// No Stop holds.
    #[default]
    Open,
    /// The stopped turn hasn't ended. `repeat` interrupts it again once it
    /// starts; `released` says a message came after the Stop.
    Stopping {
        /// The Stop came before the run started.
        repeat: bool,
        /// The user sent a message since.
        released: bool,
    },
    /// The stopped turn ended and no run is under way.
    Held,
    /// A run nobody asked for was interrupted and hasn't ended.
    Interrupting,
    /// Such a run hasn't ended, and a message has been written after it.
    Draining,
}

/// What an event says about the agent's runs.
enum Seen {
    /// A run starts.
    Start,
    /// The agent itself works: not a Subagent, not the background.
    Work,
    /// A run ends.
    End,
    /// A run is failing or retrying.
    Trouble,
    /// Anything else.
    Other,
}

impl StopHold {
    /// The user pressed Stop. `running` says a turn is under way, and
    /// `repeat_at_start` that it hasn't started yet on a Harness that
    /// forgets an interrupt sent before the start.
    pub fn arm(&mut self, running: bool, repeat_at_start: bool) {
        self.0 = if running {
            Phase::Stopping {
                repeat: repeat_at_start,
                released: false,
            }
        } else {
            Phase::Held
        };
    }

    /// The user's next input reaches the agent, or waits to: what it starts
    /// runs.
    pub fn release(&mut self) {
        self.0 = match self.0 {
            Phase::Stopping { repeat, .. } => Phase::Stopping {
                repeat,
                released: true,
            },
            Phase::Interrupting | Phase::Draining => Phase::Draining,
            Phase::Open | Phase::Held => Phase::Open,
        };
    }

    /// The process was replaced, or can't be interrupted: nothing holds.
    pub fn reset(&mut self) {
        self.0 = Phase::Open;
    }

    /// Whether no message came since the Stop, so nothing may start by
    /// itself.
    #[must_use]
    pub const fn holds(&self) -> bool {
        matches!(
            self.0,
            Phase::Stopping {
                released: false,
                ..
            } | Phase::Held
                | Phase::Interrupting
        )
    }

    /// Whether the stopped turn hasn't ended, so a message written now
    /// would join it.
    #[must_use]
    pub const fn winding_down(&self) -> bool {
        matches!(self.0, Phase::Stopping { .. })
    }

    /// Whether a call or a question of the Subagent `agent`, or of the agent
    /// itself for `None`, is refused. A Subagent's never is.
    #[must_use]
    pub fn refuses(&self, agent: Option<&str>) -> bool {
        agent.is_none() && self.0 != Phase::Open
    }

    /// Takes in `event` and says what to do with it.
    pub fn observe(&mut self, event: &Event) -> StopStep {
        let (next, step) = match (self.0, seen(event)) {
            (
                Phase::Stopping {
                    repeat: true,
                    released,
                },
                Seen::Start,
            ) => (
                Phase::Stopping {
                    repeat: false,
                    released,
                },
                StopStep::Reassert,
            ),
            (Phase::Stopping { released, .. }, Seen::End) => {
                let next = if released { Phase::Open } else { Phase::Held };
                (next, StopStep::Pass)
            }
            (Phase::Open | Phase::Stopping { .. }, _) | (_, Seen::Other) => {
                (self.0, StopStep::Pass)
            }
            (Phase::Held, Seen::Start | Seen::Work) | (Phase::Interrupting, Seen::Start) => {
                (Phase::Interrupting, StopStep::Interrupt)
            }
            (Phase::Interrupting, Seen::End) => (Phase::Held, StopStep::Drop),
            (Phase::Draining, Seen::Start) => (Phase::Open, StopStep::Pass),
            (Phase::Draining, Seen::End) => (Phase::Open, StopStep::Drop),
            (Phase::Held, Seen::End | Seen::Trouble)
            | (Phase::Interrupting | Phase::Draining, Seen::Work | Seen::Trouble) => {
                (self.0, StopStep::Drop)
            }
        };
        self.0 = next;
        step
    }
}

/// What `event` says about the agent's runs.
fn seen(event: &Event) -> Seen {
    let own = match event {
        Event::Init(_) => return Seen::Start,
        Event::Result(_) => return Seen::End,
        Event::Failure(_) | Event::Retry(_) => return Seen::Trouble,
        Event::Partial(partial) => partial.parent_tool_use_id.is_none(),
        Event::Assistant(message) => message.parent_tool_use_id.is_none(),
        Event::User(message) => message.parent_tool_use_id.is_none(),
        Event::PermissionRequest(request) | Event::ToolGate(request) => request.agent_id.is_none(),
        Event::Question(_) => true,
        _ => false,
    };
    if own { Seen::Work } else { Seen::Other }
}

#[cfg(test)]
mod tests {
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};

    use super::{StopHold, StopStep};
    use crate::event::Event;

    /// What Claude Code's line `value` holds.
    fn line<T: DeserializeOwned>(value: Value) -> T {
        serde_json::from_value(value).unwrap()
    }

    /// The start of a run.
    fn start() -> Event {
        Event::Init(line(json!({"session_id": "s"})))
    }

    /// The end of a run.
    fn end() -> Event {
        Event::Result(line(json!({"subtype": "success", "session_id": "s"})))
    }

    /// An answer of the agent's, or of the Subagent of `parent`.
    fn answer(parent: Option<&str>) -> Event {
        Event::Assistant(line(
            json!({"parent_tool_use_id": parent, "session_id": "s",
            "message": {"id": "m", "content": [{"type": "text", "text": "hi"}]}}),
        ))
    }

    #[test]
    fn a_run_after_the_stopped_turn_is_interrupted_once_and_dropped() {
        let mut hold = StopHold::default();
        hold.arm(true, false);

        assert_eq!(hold.observe(&end()), StopStep::Pass);
        assert_eq!(hold.observe(&start()), StopStep::Interrupt);
        assert_eq!(hold.observe(&answer(None)), StopStep::Drop);
        assert_eq!(hold.observe(&answer(Some("call"))), StopStep::Pass);
        assert_eq!(hold.observe(&end()), StopStep::Drop);
        // Every further one too, with or without its start.
        assert_eq!(hold.observe(&answer(None)), StopStep::Interrupt);
        assert!(hold.holds() && hold.refuses(None) && !hold.refuses(Some("a1")));
    }

    #[test]
    fn a_stop_before_the_run_started_is_repeated_when_it_does() {
        let mut hold = StopHold::default();
        hold.arm(true, true);

        assert_eq!(hold.observe(&start()), StopStep::Reassert);
        assert_eq!(hold.observe(&start()), StopStep::Pass);
        assert_eq!(hold.observe(&end()), StopStep::Pass);
        assert!(hold.holds());
    }

    #[test]
    fn a_message_after_the_stop_releases_it() {
        let mut hold = StopHold::default();
        hold.arm(true, false);
        hold.release();
        assert!(hold.winding_down() && !hold.holds());
        assert_eq!(hold.observe(&end()), StopStep::Pass);
        assert!(!hold.refuses(None));
        assert_eq!(hold.observe(&start()), StopStep::Pass);

        hold.arm(false, false);
        hold.release();
        assert_eq!(hold.observe(&start()), StopStep::Pass);
    }

    #[test]
    fn a_message_written_while_an_unasked_run_ends_outlives_its_result() {
        let mut hold = StopHold::default();
        hold.arm(false, false);
        assert_eq!(hold.observe(&start()), StopStep::Interrupt);
        hold.release();

        assert_eq!(hold.observe(&end()), StopStep::Drop);
        assert_eq!(hold.observe(&start()), StopStep::Pass);
        assert_eq!(hold.observe(&end()), StopStep::Pass);
    }
}
