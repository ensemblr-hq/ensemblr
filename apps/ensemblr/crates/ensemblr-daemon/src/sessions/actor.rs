//! One task per running Session, as Concierge's Task actor: it takes the
//! daemon's commands and the Harness's events in turn, normalizes each
//! event, writes its entries through the batched writer and publishes
//! everything to the Session's feed. It never awaits a client.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq, TurnFailure};
use ensemblr_harness::{Delta, Event, PartialMessage, Session, StreamEvent};
use ensemblr_protocol::{Failure, SessionState};
use tokio::sync::{mpsc, oneshot};

use super::Running;
use super::harness::HarnessSession;
use super::normalize::{Change, Normalizer};
use crate::hub::sessions::SessionFeed;
use crate::metrics::add;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::TimelineRow;

/// How many commands may wait for an actor.
const COMMANDS: usize = 64;

/// What the daemon asks of a running Session.
#[derive(Debug)]
pub(crate) enum Command {
    /// Send it a message.
    Send {
        text: String,
        done: oneshot::Sender<Result<(), Failure>>,
    },
    /// Stop the turn it runs.
    Interrupt {
        done: oneshot::Sender<Result<(), Failure>>,
    },
}

/// Starts the actor of Session `id` on `session`, registered as running.
/// Answers where its commands go.
pub(crate) fn spawn(
    shared: &Arc<Shared>,
    id: SessionId,
    session: HarnessSession,
    feed: Arc<SessionFeed>,
) -> mpsc::Sender<Command> {
    let (commands, received) = mpsc::channel(COMMANDS);
    let actor = Actor {
        session,
        out: Publisher {
            shared: Arc::clone(shared),
            id,
            feed,
            normalizer: Normalizer::default(),
            changes: Vec::new(),
            seq: 0,
            turn: 0,
            turn_open: false,
            queued: false,
        },
    };
    // Under the lock, so an actor that ends at once finds itself there.
    let mut running = lock(&shared.sessions.running);
    let task = tokio::spawn(actor.run(received));
    running.insert(
        id,
        Running {
            commands: commands.clone(),
            task: task.abort_handle(),
        },
    );
    add(&shared.metrics.sessions, 1);
    commands
}

struct Actor {
    session: HarnessSession,
    out: Publisher,
}

/// Everything the actor keeps but its Harness session.
struct Publisher {
    shared: Arc<Shared>,
    id: SessionId,
    feed: Arc<SessionFeed>,
    normalizer: Normalizer,
    /// Reused for each event's changes.
    changes: Vec<Change>,
    /// The last entry's place.
    seq: u64,
    /// The turn entries belong to now.
    turn: u32,
    /// A turn was asked for and hasn't ended.
    turn_open: bool,
    /// A message waits for the next turn.
    queued: bool,
}

impl Actor {
    async fn run(mut self, mut commands: mpsc::Receiver<Command>) {
        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(command) => self.command(command).await,
                    // The daemon let go of the Session.
                    None => return,
                },
                // Cancel safe: an event leaves the session only when it is
                // returned.
                event = self.session.next_event() => match event {
                    Some(event) => self.out.event(event).await,
                    None => break,
                },
            }
        }
        let Self { session, mut out } = self;
        let exit = match session.stop().await {
            Ok(exit) => {
                tracing::warn!(session = %out.id, code = ?exit.code, stderr = %exit.stderr, "a Harness exited");
                exit.code
            }
            Err(error) => {
                tracing::warn!(session = %out.id, %error, "a Harness exited, and stopping it failed");
                None
            }
        };
        out.exited(exit).await;
    }

    async fn command(&mut self, command: Command) {
        match command {
            Command::Send { text, done } => {
                let sent = self.send(text).await;
                let _gone = done.send(sent);
            }
            Command::Interrupt { done } => {
                let stopped = if self.out.turn_open {
                    self.out.normalizer.interrupting();
                    self.session.interrupt().await.map_err(|error| {
                        tracing::warn!(session = %self.out.id, %error, "couldn't interrupt a Session");
                        Failure::SessionNotRunning {
                            session: self.out.id,
                        }
                    })
                } else {
                    Ok(())
                };
                let _gone = done.send(stopped);
            }
        }
    }

    /// Records `text` as the prompt, then sends it.
    async fn send(&mut self, text: String) -> Result<(), Failure> {
        let turn = self.out.prompted();
        let kind = EntryKind::UserPrompt {
            text: text.clone(),
            steered: false,
        };
        self.out.record(turn, kind, None, None).await;
        self.session
            .send_user_message(&text)
            .await
            .map_err(|error| {
                tracing::warn!(session = %self.out.id, %error, "couldn't send a Session a message");
                Failure::SessionNotRunning {
                    session: self.out.id,
                }
            })
    }
}

impl Publisher {
    async fn event(&mut self, event: Event) {
        let metrics = &self.shared.metrics;
        add(&metrics.events_in, 1);
        if is_delta(&event) {
            add(&metrics.deltas_in, 1);
        }
        let ends_turn = matches!(event, Event::Result(_));
        let mut changes = std::mem::take(&mut self.changes);
        self.normalizer.normalize(event, &mut changes);
        for change in changes.drain(..) {
            self.apply(change).await;
        }
        self.changes = changes;
        if ends_turn {
            self.turn_ended();
        }
    }

    async fn apply(&mut self, change: Change) {
        let hub = &self.shared.live.hub;
        match change {
            Change::Begin { block, kind } => self.feed.begin(hub, block, kind),
            Change::Append { block, text } => self.feed.append(hub, block, &text),
            Change::State(state) => self.feed.set_state(hub, state),
            Change::Entry {
                kind,
                parent_call,
                completes,
            } => self.record(self.turn, kind, parent_call, completes).await,
            // Phase 6 step 0: Builder B records `SessionResumable` and the
            // branch point, and puts the usage and what the Harness offers
            // into the summary and the detail.
            Change::Kept { .. } | Change::Usage { .. } | Change::Offered { .. } => {}
        }
    }

    /// The turn a prompt sent now belongs to: a new one, or the next when
    /// one runs, which the Harness starts once it ends.
    const fn prompted(&mut self) -> u32 {
        if self.turn_open {
            self.queued = true;
            self.turn + 1
        } else {
            self.turn += 1;
            self.turn_open = true;
            self.turn
        }
    }

    fn turn_ended(&mut self) {
        if std::mem::take(&mut self.queued) {
            self.turn += 1;
        } else {
            self.turn_open = false;
        }
        self.feed.end_turn();
    }

    /// Adds an entry: encoded once, queued for the store, published.
    async fn record(
        &mut self,
        turn: u32,
        kind: EntryKind,
        parent_call: Option<String>,
        completes: Option<u32>,
    ) {
        self.seq += 1;
        let entry = TimelineEntry {
            seq: TimelineSeq(self.seq),
            turn,
            at: chrono::Utc::now().timestamp_millis(),
            parent_call,
            kind,
        };
        let bytes = match TimelineRow::new(self.id, &entry) {
            Ok(row) => {
                let bytes = row.bytes();
                self.shared.sessions.writer.push(row).await;
                bytes
            }
            Err(error) => {
                tracing::error!(session = %self.id, %error, "couldn't encode a timeline entry");
                0
            }
        };
        self.feed
            .entry(&self.shared.live.hub, entry, completes, bytes);
    }

    /// The Harness exited, with `exit` if it said.
    async fn exited(&mut self, exit: Option<i32>) {
        let failure = TurnFailure::Crash { exit };
        let kind = EntryKind::Failure { failure };
        self.record(self.turn, kind, None, None).await;
        self.feed.end_turn();
        self.feed
            .set_state(&self.shared.live.hub, SessionState::Failed { failure });
        if lock(&self.shared.sessions.running)
            .remove(&self.id)
            .is_some()
        {
            self.shared
                .metrics
                .sessions
                .fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// Whether `event` is a text, thinking or tool-input delta.
const fn is_delta(event: &Event) -> bool {
    matches!(
        event,
        Event::Partial(PartialMessage {
            event: StreamEvent::ContentBlockDelta {
                delta: Delta::Text { .. } | Delta::Thinking { .. } | Delta::InputJson { .. },
                ..
            },
            ..
        })
    )
}
