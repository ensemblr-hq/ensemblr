//! What a Harness's translator hands on, and the turn bookkeeping every
//! translator shares.
//!
//! A translator does no I/O: it takes what its Harness said and returns
//! [`Output`]s, the events for whoever drives the session and the lines to
//! write back. [`deliver`] hands them on.

use std::collections::VecDeque;
use std::mem;

use serde_json::Value;

use crate::SessionError;
use crate::event::Event;

/// What a translated message comes to.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "an output lives only until the session hands it on, and most are events"
)]
pub enum Output {
    /// An event for whoever drives the session.
    Event(Event),
    /// A line to write to the Harness.
    Send(Value),
}

/// What `fill` adds to a new list of outputs.
pub fn collect(fill: impl FnOnce(&mut Vec<Output>)) -> Vec<Output> {
    let mut out = Vec::new();
    fill(&mut out);
    out
}

/// What `fill` adds to a new list of outputs, or its error.
///
/// # Errors
///
/// Whatever `fill` returns.
pub fn try_collect(
    fill: impl FnOnce(&mut Vec<Output>) -> Result<(), SessionError>,
) -> Result<Vec<Output>, SessionError> {
    let mut out = Vec::new();
    fill(&mut out)?;
    Ok(out)
}

/// Splits what a translator made: the events, and the result of trying to
/// write every line with `write`. The last error is the one returned.
pub fn deliver(
    outputs: Vec<Output>,
    mut write: impl FnMut(&Value) -> Result<(), SessionError>,
) -> (Vec<Event>, Result<(), SessionError>) {
    let mut events = Vec::new();
    let mut sent = Ok(());
    for output in outputs {
        match output {
            Output::Event(event) => events.push(event),
            Output::Send(message) => {
                if let Err(error) = write(&message) {
                    sent = Err(error);
                }
            }
        }
    }
    (events, sent)
}

/// A session that hands on what its translator made: events wait in a
/// queue for [`Session::next_event`](crate::Session::next_event), and lines
/// go to the Harness.
pub trait Outbox {
    /// The events not yet read.
    fn ready(&mut self) -> &mut VecDeque<Event>;

    /// Queues `message` for the Harness's stdin.
    ///
    /// # Errors
    ///
    /// [`SessionError::Exited`] when the Harness's output has ended.
    fn send_value(&self, message: &Value) -> Result<(), SessionError>;

    /// Hands on `outputs`: events to the queue, lines to the Harness.
    /// Every line is tried; the last error is the one returned.
    ///
    /// # Errors
    ///
    /// What [`Outbox::send_value`] returned for the last line it couldn't
    /// write.
    fn deliver(&mut self, outputs: Vec<Output>) -> Result<(), SessionError> {
        let (events, sent) = deliver(outputs, |message| self.send_value(message));
        self.ready().extend(events);
        sent
    }
}

/// The ids of the requests one side of a protocol sends, counting up from 1.
#[derive(Debug, Clone, Copy)]
pub struct RequestIds {
    next: u64,
}

impl RequestIds {
    /// Ids starting at 1.
    #[must_use]
    pub const fn new() -> Self {
        Self { next: 1 }
    }

    /// A fresh id.
    pub const fn issue(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        id
    }
}

impl Default for RequestIds {
    fn default() -> Self {
        Self::new()
    }
}

/// A translator that runs one turn at a time. Messages the user sends while
/// a turn runs wait, and start the next turn together, one per line.
pub trait Turns {
    /// Whether no turn runs.
    fn is_idle(&self) -> bool;

    /// The messages that wait for the turn that runs.
    fn waiting(&mut self) -> &mut Vec<String>;

    /// Starts a turn on `text`.
    fn start_turn(&mut self, text: String, out: &mut Vec<Output>);

    /// The user sent `text`: it starts a turn, or waits for the one that
    /// runs.
    fn user_message(&mut self, text: &str) -> Vec<Output> {
        collect(|out| {
            if self.is_idle() {
                self.start_turn(text.to_owned(), out);
            } else {
                self.waiting().push(text.to_owned());
            }
        })
    }

    /// Starts a turn on every message that waited, one per line.
    fn start_waiting(&mut self, out: &mut Vec<Output>) {
        if !self.waiting().is_empty() {
            let text = mem::take(self.waiting()).join("\n");
            self.start_turn(text, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Output, RequestIds, Turns, deliver};
    use crate::SessionError;

    #[derive(Default)]
    struct Lined {
        running: bool,
        waiting: Vec<String>,
    }

    impl Turns for Lined {
        fn is_idle(&self) -> bool {
            !self.running
        }

        fn waiting(&mut self) -> &mut Vec<String> {
            &mut self.waiting
        }

        fn start_turn(&mut self, text: String, out: &mut Vec<Output>) {
            self.running = true;
            out.push(Output::Send(json!(text)));
        }
    }

    #[test]
    fn a_message_during_a_turn_waits_and_the_waiting_start_together() {
        let mut lined = Lined::default();

        assert_eq!(lined.user_message("one"), vec![Output::Send(json!("one"))]);
        assert_eq!(lined.user_message("two"), []);
        assert_eq!(lined.user_message("three"), []);

        let mut out = Vec::new();
        lined.start_waiting(&mut out);
        assert_eq!(out, vec![Output::Send(json!("two\nthree"))]);
        let mut none = Vec::new();
        lined.start_waiting(&mut none);
        assert_eq!(none, []);
    }

    #[test]
    fn request_ids_count_up_from_one() {
        let mut ids = RequestIds::new();

        assert_eq!((ids.issue(), ids.issue(), ids.issue()), (1, 2, 3));
    }

    #[test]
    fn delivery_tries_every_line_and_reports_the_last_failure() {
        let mut written: Vec<Value> = Vec::new();

        let (events, sent) = deliver(
            vec![
                Output::Send(json!(1)),
                Output::Send(json!(2)),
                Output::Send(json!(3)),
            ],
            |message| {
                written.push(message.clone());
                if *message == json!(2) {
                    Err(SessionError::Exited)
                } else {
                    Ok(())
                }
            },
        );

        assert!(matches!(sent, Err(SessionError::Exited)));
        assert_eq!(written, vec![json!(1), json!(2), json!(3)]);
        assert_eq!(events, []);
    }
}
