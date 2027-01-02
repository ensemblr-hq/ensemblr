//! One terminal's GPUI entity (phase 9, Builder C): its subscription while
//! it is on screen and the screen folded from its frames, dropped when it
//! leaves; the ops it forwards to the daemon through the client.
//!
//! Two tasks run on the I/O runtime: the frames' pump, started once the
//! view knows how many cells it has room for, and one lane for every op,
//! so keys, pastes and the selection reach the daemon in the order they
//! were made. Frames that arrive while the app is busy are applied
//! together, with one redraw (ADR 0108).

use ensemblr_client::{Client, ClientError, Failure, TerminalEvent, TerminalFailure, TerminalOp};
use ensemblr_core::terminal::{
    CellPx, Frame, GridSize, Input, MouseInput, MouseKind, Palette, Secret, SelectOp, TerminalId,
};
use gpui::{AnyWindowHandle, Context, Task};
use tokio::sync::{mpsc, oneshot, watch};

use crate::model::terminal::Screen;
#[cfg(any(test, feature = "ui-snapshots"))]
use crate::model::terminal::fixtures::Output;
use crate::runtime::Io;
use crate::state::retry::{RETRY_FIRST, retried, route_failed};
use crate::strings::failures;

/// What the terminal is shown at: its grid, a cell, the colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fit {
    pub(crate) size: GridSize,
    /// One cell, in whole pixels.
    pub(crate) cell: CellPx,
    /// The colours it is drawn in.
    pub(crate) palette: Palette,
}

/// The terminal frames this app has received, for the bench's hidden
/// window (phase 9): with every terminal hidden it must not move.
#[cfg(feature = "bench")]
static FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many terminal frames this app has received.
#[cfg(feature = "bench")]
pub(crate) fn frames_received() -> u64 {
    FRAMES.load(std::sync::atomic::Ordering::Relaxed)
}

/// What the runtime's tasks hand the entity.
#[derive(Debug)]
enum Feed {
    /// A frame, in order.
    Frame(Box<Frame>),
    /// The subscription ended for good: the terminal is gone.
    Ended(ClientError),
    /// The daemon refused an op.
    Refused(ClientError),
}

/// An op for the lane.
enum Op {
    /// Act; a refusal is said.
    Act(TerminalOp),
    /// Act; a refusal isn't worth a word (focus reports).
    Quiet(TerminalOp),
    /// Copy the selection.
    Copy(oneshot::Sender<Option<String>>),
    /// Answer the password prompt.
    Answer(Secret, oneshot::Sender<Option<bool>>),
}

/// A task on the runtime, stopped when dropped.
struct Pump(tokio::task::JoinHandle<()>);

impl Drop for Pump {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The client, the runtime and where to say a refusal.
struct Link {
    client: Client,
    io: Io,
    window: AnyWindowHandle,
    /// Where the runtime's tasks send.
    sender: mpsc::UnboundedSender<Feed>,
    /// The ops' lane.
    ops: mpsc::UnboundedSender<Op>,
    /// The size the pump resubscribes at after a dropped connection.
    fit: Option<watch::Sender<Fit>>,
    /// The frames' pump, while subscribed.
    pump: Option<Pump>,
    _lane: Pump,
    /// Applies what the tasks send.
    _receive: Task<()>,
}

/// One terminal, on screen.
pub(crate) struct TerminalModel {
    terminal: TerminalId,
    takes_input: bool,
    /// Its program has ended, as the daemon's dock says: it takes no more
    /// typing and draws no cursor.
    ended: bool,
    screen: Option<Screen>,
    fit: Option<Fit>,
    link: Option<Link>,
    /// What a snapshot or a test shows instead of the daemon's frames.
    #[cfg(any(test, feature = "ui-snapshots"))]
    output: Option<Output>,
    /// What it would have sent, offline.
    #[cfg(any(test, feature = "ui-snapshots"))]
    sent: std::cell::RefCell<Vec<TerminalOp>>,
}

impl std::fmt::Debug for TerminalModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalModel")
            .field("terminal", &self.terminal)
            .field("fit", &self.fit)
            .field("subscribed", &self.is_subscribed())
            .finish_non_exhaustive()
    }
}

impl TerminalModel {
    /// `terminal`, through `client` on `io`, its refusals said in
    /// `window`. It subscribes once [`Self::fit`] says at what size.
    pub(crate) fn new(
        terminal: TerminalId,
        takes_input: bool,
        client: Client,
        io: Io,
        window: AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let (sender, mut feed) = mpsc::unbounded_channel();
        let (ops, lane) = mpsc::unbounded_channel();
        let lane = Pump(
            io.handle()
                .spawn(run_ops(client.clone(), terminal, lane, sender.clone())),
        );
        let receive = cx.spawn(async move |this, cx| {
            while let Some(first) = feed.recv().await {
                let mut batch = vec![first];
                while let Ok(more) = feed.try_recv() {
                    batch.push(more);
                }
                if this
                    .update(cx, |model, cx| model.receive(batch, cx))
                    .is_err()
                {
                    return;
                }
            }
        });
        Self {
            terminal,
            takes_input,
            ended: false,
            screen: None,
            fit: None,
            link: Some(Link {
                client,
                io,
                window,
                sender,
                ops,
                fit: None,
                pump: None,
                _lane: lane,
                _receive: receive,
            }),
            #[cfg(any(test, feature = "ui-snapshots"))]
            output: None,
            #[cfg(any(test, feature = "ui-snapshots"))]
            sent: std::cell::RefCell::default(),
        }
    }

    /// `terminal` showing `output`, with no daemon: for snapshots and
    /// view tests.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn offline(terminal: TerminalId, takes_input: bool, output: Output) -> Self {
        Self {
            terminal,
            takes_input,
            ended: false,
            screen: None,
            fit: None,
            link: None,
            output: Some(output),
            sent: std::cell::RefCell::default(),
        }
    }

    /// The ops it would have sent, offline, in order.
    #[cfg(test)]
    pub(crate) fn sent(&self) -> Vec<TerminalOp> {
        self.sent.borrow().clone()
    }

    /// Which terminal.
    pub(crate) const fn terminal(&self) -> TerminalId {
        self.terminal
    }

    /// The user types into it: a Shell's, until its program ends.
    pub(crate) const fn takes_input(&self) -> bool {
        self.takes_input && !self.ended
    }

    /// Keeps whether its program has ended; whether that changed.
    pub(crate) fn set_ended(&mut self, ended: bool) -> bool {
        std::mem::replace(&mut self.ended, ended) != ended
    }

    /// Its screen, once the first frame came.
    pub(crate) const fn screen(&self) -> Option<&Screen> {
        self.screen.as_ref()
    }

    /// It follows the daemon's frames.
    pub(crate) fn is_subscribed(&self) -> bool {
        self.link.as_ref().is_some_and(|link| link.pump.is_some())
    }

    /// It runs on an Environment on another Machine: a `file://` link its
    /// program prints names a file on that disk, not this one's.
    pub(crate) fn is_remote(&self) -> bool {
        self.link
            .as_ref()
            .is_some_and(|link| link.client.socket().is_none())
    }

    /// What the terminal was last fitted to, if anything.
    pub(crate) const fn fitted(&self) -> Option<Fit> {
        self.fit
    }

    /// Shows it at `fit`: subscribes the first time, then asks the daemon
    /// to resize; new colours subscribe again, as the daemon takes them
    /// only then. Called from the view's prepaint, so at most once a frame.
    pub(crate) fn fit(&mut self, fit: Fit) {
        if self.fit == Some(fit) {
            return;
        }
        let before = self.fit.replace(fit);
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(output) = &self.output {
            self.screen = Some(Screen::new(output.frame(fit.size)));
            return;
        }
        let terminal = self.terminal;
        let Some(link) = &mut self.link else {
            return;
        };
        let same_colours = before.is_some_and(|before| before.palette == fit.palette);
        if let (Some(_), Some(sender), true) = (&link.pump, &link.fit, same_colours) {
            sender.send_replace(fit);
            let resize = TerminalOp::Resize {
                size: fit.size,
                cell: fit.cell,
            };
            let _closed = link.ops.send(Op::Act(resize));
            return;
        }
        let (sender, receiver) = watch::channel(fit);
        link.fit = Some(sender);
        link.pump = Some(Pump(link.io.handle().spawn(follow_frames(
            link.client.clone(),
            terminal,
            receiver,
            link.sender.clone(),
        ))));
    }

    /// Stops following: the subscription ends at the daemon and the screen
    /// goes, as a hidden terminal holds no rendered rows.
    pub(crate) fn stop(&mut self) {
        self.ended_following();
        self.screen = None;
        self.fit = None;
    }

    /// The daemon ended or refused the subscription: it stops, but keeps
    /// its fit, so the next paint doesn't subscribe again at once; a new
    /// size or palette, or showing it again, does.
    fn ended_following(&mut self) {
        if let Some(link) = &mut self.link {
            link.pump = None;
            link.fit = None;
        }
    }

    /// Sends `op`, after every op before it.
    pub(crate) fn act(&self, op: TerminalOp) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if self.link.is_none() {
            self.sent.borrow_mut().push(op);
            return;
        }
        if let Some(link) = &self.link {
            let _closed = link.ops.send(Op::Act(op));
        }
    }

    /// Types, pastes, clicks: a Shell's only.
    pub(crate) fn input(&self, input: Input) {
        if self.takes_input() {
            self.act(TerminalOp::Input { input });
        }
    }

    /// Reports the focus, when the program asked for it.
    pub(crate) fn focus(&self, focused: bool) {
        let asked = self
            .screen
            .as_ref()
            .is_some_and(|screen| screen.modes().focus_in_out);
        if let (true, true, Some(link)) = (self.takes_input(), asked, &self.link) {
            let input = Input::Focus(focused);
            let _closed = link.ops.send(Op::Quiet(TerminalOp::Input { input }));
        }
    }

    /// Whether the last frame showed a selection.
    pub(crate) fn has_selection(&self) -> bool {
        self.screen.as_ref().is_some_and(Screen::has_selection)
    }

    /// The selected text, once the ops before it have run.
    pub(crate) fn copy(&self) -> impl Future<Output = Option<String>> + use<> {
        let (answer, answered) = oneshot::channel();
        if let Some(link) = &self.link {
            let _closed = link.ops.send(Op::Copy(answer));
        }
        async move { answered.await.ok().flatten() }
    }

    /// Answers the script's password prompt: whether it took the answer;
    /// `None` when the daemon couldn't be asked.
    pub(crate) fn answer(&self, value: Secret) -> impl Future<Output = Option<bool>> + use<> {
        let (answer, answered) = oneshot::channel();
        if let Some(link) = &self.link {
            let _closed = link.ops.send(Op::Answer(value, answer));
        }
        async move { answered.await.ok().flatten() }
    }

    /// Takes in `batch`, what the daemon's lanes sent, and notifies `cx`. A
    /// follow its route ended is kept: it opens again by itself.
    fn receive(&mut self, batch: Vec<Feed>, cx: &mut Context<'_, Self>) {
        for feed in batch {
            match feed {
                Feed::Frame(frame) => {
                    #[cfg(feature = "bench")]
                    FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    match &mut self.screen {
                        Some(screen) => screen.apply(*frame),
                        None => self.screen = Some(Screen::new(*frame)),
                    }
                }
                Feed::Ended(error) => {
                    tracing::debug!(%error, terminal = %self.terminal, "the terminal's frames ended");
                    if !route_failed(&error) {
                        self.ended_following();
                    }
                }
                Feed::Refused(error) => self.say(&error, cx),
            }
        }
        cx.notify();
    }

    /// Says in the window, in a toast, why the daemon refused; that its
    /// program has ended isn't worth one: its pane says so (W.7).
    fn say(&self, error: &ClientError, cx: &mut Context<'_, Self>) {
        tracing::warn!(%error, terminal = %self.terminal, "the daemon refused a terminal op");
        if matches!(
            error,
            ClientError::Daemon(Failure::Terminal(TerminalFailure::Exited))
        ) {
            return;
        }
        let Some(link) = &self.link else {
            return;
        };
        crate::state::toast::error(link.window, failures::of(error), cx);
    }
}

/// Follows `terminal`'s frames from `client` into `sender`, at the latest of
/// `fit`, until nobody listens, it is stopped or the daemon refused. Frames
/// their route ended open again once `client` connects anew or the fit
/// changes.
async fn follow_frames(
    client: Client,
    terminal: TerminalId,
    mut fit: watch::Receiver<Fit>,
    sender: mpsc::UnboundedSender<Feed>,
) {
    let mut connections = client.connections();
    loop {
        connections.mark_unchanged();
        let Some(error) = frames(&client, terminal, &mut fit, &sender).await else {
            return;
        };
        let lost = route_failed(&error);
        if sender.send(Feed::Ended(error)).is_err() || !lost {
            return;
        }
        tokio::select! {
            () = sender.closed() => return,
            Ok(()) = connections.changed() => {}
            Ok(()) = fit.changed() => {}
        }
    }
}

/// Runs one subscription to `terminal`'s frames, subscribing again at the
/// latest fit after a dropped connection. A fit that changes while a reopen is
/// still retrying cancels it (the subscription's `next` is cancel safe) and
/// starts over at the new fit. Returns the error that ended it, or `None` once
/// nobody listens.
async fn frames(
    client: &Client,
    terminal: TerminalId,
    fit: &mut watch::Receiver<Fit>,
    sender: &mpsc::UnboundedSender<Feed>,
) -> Option<ClientError> {
    let subscribed = tokio::select! {
        () = sender.closed() => return None,
        subscribed = retried(|| {
            let first = *fit.borrow();
            client.subscribe_terminal(terminal, first.size, first.cell, Some(first.palette))
        }, RETRY_FIRST, |error| {
            tracing::debug!(%error, "the terminal frames will try again");
        }) => subscribed,
    };
    let mut subscription = match subscribed {
        Ok(subscription) => subscription,
        Err(error) => return Some(error),
    };
    if sender
        .send(Feed::Frame(Box::new(subscription.first().clone())))
        .is_err()
    {
        return None;
    }
    loop {
        let event = tokio::select! {
            () = sender.closed() => return None,
            Ok(()) = fit.changed() => {
                let now = *fit.borrow_and_update();
                subscription.remember(now.size, now.cell, Some(now.palette));
                continue;
            }
            event = subscription.next() => event,
        };
        let feed = match event {
            Ok(TerminalEvent::Frame(frame) | TerminalEvent::Resubscribed(frame)) => {
                Feed::Frame(frame)
            }
            Ok(TerminalEvent::Disconnected) => continue,
            Err(error) => return Some(error),
        };
        if sender.send(feed).is_err() {
            return None;
        }
    }
}

/// Runs `terminal`'s ops one after the other until the entity drops its
/// end.
async fn run_ops(
    client: Client,
    terminal: TerminalId,
    mut ops: mpsc::UnboundedReceiver<Op>,
    sender: mpsc::UnboundedSender<Feed>,
) {
    let mut held = None;
    while let Some(op) = match held.take() {
        Some(op) => Some(op),
        None => ops.recv().await,
    } {
        let (op, after) = coalesce(op, &mut ops);
        held = after;
        match op {
            Op::Act(op) => {
                if let Err(error) = client.terminal_op(terminal, op).await {
                    let _gone = sender.send(Feed::Refused(error));
                }
            }
            Op::Quiet(op) => {
                let _ignored = client.terminal_op(terminal, op).await;
            }
            Op::Copy(answer) => {
                let copied = client.copy_terminal(terminal).await;
                let text = match copied {
                    Ok(text) => text,
                    Err(error) => {
                        let _gone = sender.send(Feed::Refused(error));
                        None
                    }
                };
                let _ = answer.send(text);
            }
            Op::Answer(value, answer) => {
                let answered = client.answer_terminal_prompt(terminal, value).await;
                let _ = answer.send(answered.ok());
            }
        }
    }
}

/// `after` folded into `latest` when both are steps of one run: motion and
/// resizes keep only the newest (where the pointer is, and how big the grid
/// is, are absolute), wheel notches over one cell, one way, with the same
/// modifiers add up, as far as the emulator plays them out. Otherwise both
/// come back, in order: a mouse-aware program hears each notch where it was.
fn absorb(latest: Op, after: Op) -> Result<Op, (Op, Op)> {
    match (latest, after) {
        (
            Op::Act(TerminalOp::Input {
                input:
                    Input::Mouse(MouseInput {
                        kind: MouseKind::Move,
                        ..
                    }),
            }),
            after @ Op::Act(TerminalOp::Input {
                input:
                    Input::Mouse(MouseInput {
                        kind: MouseKind::Move,
                        ..
                    }),
            }),
        )
        | (
            Op::Act(TerminalOp::Select {
                select: SelectOp::Update { .. },
            }),
            after @ Op::Act(TerminalOp::Select {
                select: SelectOp::Update { .. },
            }),
        )
        | (Op::Act(TerminalOp::Resize { .. }), after @ Op::Act(TerminalOp::Resize { .. })) => {
            Ok(after)
        }
        (
            Op::Act(TerminalOp::Wheel {
                lines: before,
                line: at_line,
                col: at_col,
                mods,
            }),
            Op::Act(TerminalOp::Wheel {
                lines,
                line,
                col,
                mods: next,
            }),
        ) if mods == next
            && (at_line, at_col) == (line, col)
            && before.signum() == lines.signum()
            && before.unsigned_abs().saturating_add(lines.unsigned_abs())
                <= u32::from(GridSize::MAX_ROWS) =>
        {
            Ok(Op::Act(TerminalOp::Wheel {
                lines: before + lines,
                line,
                col,
                mods,
            }))
        }
        (latest, after) => Err((latest, after)),
    }
}

/// `op`, or the run of motion, resizes or wheel notches queued right behind
/// it folded into one op (see [`absorb`]), and the op that ended that run,
/// which goes next: only where the pointer is now, how big the grid is and
/// how far the wheel turned matter, and one round trip a step would fall
/// seconds behind on a remote Environment's link.
fn coalesce(op: Op, ops: &mut mpsc::UnboundedReceiver<Op>) -> (Op, Option<Op>) {
    let mut latest = op;
    while let Ok(after) = ops.try_recv() {
        match absorb(latest, after) {
            Ok(merged) => latest = merged,
            Err((sent, next)) => return (sent, Some(next)),
        }
    }
    (latest, None)
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::mpsc as std_mpsc;
    use std::time::Duration;

    use ensemblr_client::Client;
    use ensemblr_core::terminal::{
        CellPx, Frame, GridSize, Modes, Palette, ScrollView, TerminalId,
    };
    use serde_json::{Value, json};
    use tokio::sync::{mpsc, watch};

    use super::{Fit, follow_frames};
    use crate::state::fake_daemon;

    /// Returns a terminal fit with `cols` columns and the test palette.
    fn fit(cols: u16) -> Fit {
        Fit {
            size: GridSize { cols, rows: 24 },
            cell: CellPx {
                width: 8,
                height: 17,
            },
            palette: Palette {
                dark: true,
                fg: [255; 3],
                bg: [0; 3],
                cursor: [255; 3],
                ansi: [[0; 3]; 16],
            },
        }
    }

    /// Accepts a client on `listener` and answers its Subscribe with a blank
    /// screen; returns the connection and the size the client asked for.
    fn serve_subscribe(listener: &UnixListener) -> Option<(UnixStream, Value)> {
        let frame = Frame {
            size: GridSize { cols: 1, rows: 1 },
            full: true,
            rows: Vec::new(),
            cursor: None,
            selection: None,
            scroll: ScrollView::default(),
            modes: Modes::default(),
        };
        let outcome = json!({"ok": {
            "type": "terminal",
            "answer": "subscribed",
            "frame": serde_json::to_value(frame).ok()?,
        }});
        let (stream, request) = fake_daemon::serve_subscribe(listener, &outcome)?;
        Some((stream, request["request"]["size"].clone()))
    }

    /// Checks that a first open dropped once returns a frame at the latest fit without input.
    #[tokio::test]
    async fn a_dropped_first_terminal_open_recovers_at_the_latest_size() {
        use crate::state::fake_daemon::{FakeDaemon, PATIENCE, gate};
        use std::sync::atomic::{AtomicUsize, Ordering};

        let (release, hold) = gate();
        let (entered, waiting) = std_mpsc::channel();
        let tries = AtomicUsize::new(0);
        let fake = FakeDaemon::concurrent(move |_| {
            if tries.fetch_add(1, Ordering::SeqCst) == 0 {
                entered.send(()).unwrap();
                hold();
            }
            json!({"ok": {"type": "terminal", "answer": "subscribed", "frame": Frame {
                size: fit(120).size, full: true, rows: Vec::new(), cursor: None,
                selection: None, scroll: ScrollView::default(), modes: Modes::default(),
            }}})
        });
        let client = Client::connect(fake.socket(), "terminal retry")
            .await
            .unwrap();
        let (sizes, fit) = watch::channel(fit(80));
        let (sender, mut frames) = mpsc::unbounded_channel();
        let terminal = TerminalId::from_uuid(uuid::Uuid::from_u128(88));
        let task = tokio::spawn(follow_frames(client, terminal, fit, sender));
        tokio::task::spawn_blocking(move || waiting.recv_timeout(PATIENCE).unwrap())
            .await
            .unwrap();
        fake.drop_connections();
        sizes.send(super::tests::fit(120)).unwrap();
        release.send(()).unwrap();
        let frame = tokio::time::timeout(PATIENCE, frames.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(frame, super::Feed::Frame(_)),
            "a frame, not a final failure"
        );
        let requests = fake.requests("terminal");
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1]["size"]["cols"], 120);
        drop(frames);
        tokio::time::timeout(PATIENCE, task).await.unwrap().unwrap();
    }

    /// Checks that closing a terminal receiver cancels a held first open before any reply.
    #[tokio::test]
    async fn closing_the_terminal_cancels_its_pending_first_open() {
        use crate::state::fake_daemon::{FakeDaemon, PATIENCE, gate};

        let (release, hold) = gate();
        let (entered, waiting) = std_mpsc::channel();
        let fake = FakeDaemon::concurrent(move |_| {
            entered.send(()).unwrap();
            hold();
            fake_daemon::done()
        });
        let client = Client::connect(fake.socket(), "cancel terminal open")
            .await
            .unwrap();
        let (_sizes, fit) = watch::channel(fit(80));
        let (sender, frames) = mpsc::unbounded_channel();
        let terminal = TerminalId::from_uuid(uuid::Uuid::from_u128(89));
        let task = tokio::spawn(follow_frames(client, terminal, fit, sender));
        tokio::task::spawn_blocking(move || waiting.recv_timeout(PATIENCE).unwrap())
            .await
            .unwrap();
        drop(frames);
        tokio::time::timeout(PATIENCE, task).await.unwrap().unwrap();
        assert_eq!(fake.requests("terminal").len(), 1);
        release.send(()).unwrap();
    }

    #[test]
    fn queued_motion_sends_only_its_latest_step_and_keeps_what_follows() {
        use ensemblr_client::TerminalOp;
        use ensemblr_core::terminal::{Input, Key, Mods, MouseInput, MouseKind};

        use super::{Op, coalesce};

        let moved = |col| {
            Op::Act(TerminalOp::Input {
                input: Input::Mouse(MouseInput {
                    kind: MouseKind::Move,
                    button: None,
                    line: 1,
                    col,
                    mods: Mods::default(),
                }),
            })
        };
        let col = |op: &Op| match op {
            Op::Act(TerminalOp::Input {
                input: Input::Mouse(mouse),
            }) => Some(mouse.col),
            _ => None,
        };
        let (sender, mut ops) = mpsc::unbounded_channel();
        for op in [moved(2), moved(3)] {
            assert!(sender.send(op).is_ok());
        }
        let key = Op::Act(TerminalOp::Input {
            input: Input::Key {
                key: Key::Enter,
                mods: Mods::default(),
            },
        });
        assert!(sender.send(key).is_ok());
        assert!(sender.send(moved(9)).is_ok());

        let (sent, after) = coalesce(moved(1), &mut ops);
        assert_eq!(col(&sent), Some(3), "the latest queued step goes");
        let after = after.expect("the key ends the run");
        assert!(col(&after).is_none(), "the key goes next, in order");
        let (last, none) = coalesce(ops.try_recv().expect("one more"), &mut ops);
        assert_eq!(col(&last), Some(9));
        assert!(none.is_none());
    }

    #[test]
    fn queued_resizes_send_the_latest_and_wheel_notches_add_up() {
        use ensemblr_client::TerminalOp;
        use ensemblr_core::terminal::{Input, Key, Mods};

        use super::{Op, coalesce};

        let resized = |cols| {
            let fit = fit(cols);
            Op::Act(TerminalOp::Resize {
                size: fit.size,
                cell: fit.cell,
            })
        };
        let wheel = |lines, col| {
            Op::Act(TerminalOp::Wheel {
                lines,
                line: 1,
                col,
                mods: Mods::default(),
            })
        };
        let key = || {
            Op::Act(TerminalOp::Input {
                input: Input::Key {
                    key: Key::Enter,
                    mods: Mods::default(),
                },
            })
        };
        let (sender, mut ops) = mpsc::unbounded_channel();
        let queued = [
            resized(90),
            resized(100),
            key(),
            wheel(2, 5),
            wheel(3, 5),
            wheel(-1, 5),
            wheel(1, 7),
        ];
        for op in queued {
            assert!(sender.send(op).is_ok());
        }

        let (sent, after) = coalesce(resized(80), &mut ops);
        assert!(
            matches!(&sent, Op::Act(TerminalOp::Resize { size, .. }) if size.cols == 100),
            "the latest resize goes"
        );
        assert!(
            matches!(after, Some(Op::Act(TerminalOp::Input { .. }))),
            "the key between the runs stays in order"
        );
        let (sent, after) = coalesce(wheel(1, 5), &mut ops);
        assert!(
            matches!(
                &sent,
                Op::Act(TerminalOp::Wheel {
                    lines: 6,
                    col: 5,
                    ..
                })
            ),
            "notches one way over one cell add up"
        );
        assert!(
            matches!(after, Some(Op::Act(TerminalOp::Wheel { lines: -1, .. }))),
            "a notch the other way goes on its own"
        );
        let (sent, after) = coalesce(wheel(-1, 5), &mut ops);
        assert!(matches!(
            &sent,
            Op::Act(TerminalOp::Wheel { lines: -1, .. })
        ));
        assert!(
            matches!(after, Some(Op::Act(TerminalOp::Wheel { col: 7, .. }))),
            "a notch over another cell goes on its own"
        );
    }

    #[gpui::test]
    fn a_refused_subscription_keeps_its_fit_so_the_next_paint_does_not_retry(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::AppContext as _;

        use super::{Feed, TerminalModel};
        use crate::model::dock::testing::terminal_id;
        use crate::model::terminal::fixtures;

        let model =
            cx.new(|_| TerminalModel::offline(terminal_id(3), true, fixtures::fresh_shell()));
        model.update(cx, |model, cx| {
            model.fit(fit(80));
            model.receive(
                vec![Feed::Ended(ensemblr_client::ClientError::Disconnected)],
                cx,
            );
            assert_eq!(model.fitted(), Some(fit(80)));
        });
    }

    #[tokio::test]
    async fn a_resize_while_reconnecting_resubscribes_at_the_new_size() {
        let path = std::env::temp_dir().join(format!(
            "ensemblr-app-follow-frames-{}.sock",
            std::process::id()
        ));
        let _stale = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).expect("the test socket can be bound");
        let (sizes, mut seen) = mpsc::unbounded_channel::<Value>();
        let (commands, daemon_commands) = std_mpsc::channel::<()>();
        let daemon_path = path.clone();
        let daemon = std::thread::spawn(move || {
            let first = serve_subscribe(&listener).expect("the first subscribe is served");
            let _gone = sizes.send(first.1.clone());
            // Hang up for good: no connection, no listener, no socket file.
            daemon_commands.recv().ok();
            drop(first);
            drop(listener);
            let _removed = std::fs::remove_file(&daemon_path);
            let _gone = sizes.send(Value::Null);
            // Come back at the same path.
            daemon_commands.recv().ok();
            let listener = UnixListener::bind(&daemon_path).expect("the socket can be rebound");
            let second = serve_subscribe(&listener).expect("the second subscribe is served");
            let _gone = sizes.send(second.1.clone());
            daemon_commands.recv().ok();
        });

        let run = async {
            let client = Client::connect(&path, "test")
                .await
                .expect("the client connects");
            let terminal = TerminalId::from_uuid(uuid::Uuid::from_u128(1));
            let (fit_sender, fit_receiver) = watch::channel(fit(80));
            let (feeds, _kept_open) = mpsc::unbounded_channel();
            let follower = tokio::spawn(follow_frames(client, terminal, fit_receiver, feeds));

            let first = seen.recv().await.expect("the first size arrives");
            assert_eq!(first, serde_json::to_value(fit(80).size).expect("a size"));

            commands.send(()).expect("the daemon thread listens");
            seen.recv().await.expect("the daemon hangs up");
            // Long enough for the client's first redial to fail and sleep.
            tokio::time::sleep(Duration::from_millis(400)).await;
            fit_sender.send(fit(100)).expect("the follower listens");
            commands.send(()).expect("the daemon thread listens");

            let second = seen.recv().await.expect("the second size arrives");
            follower.abort();
            second
        };
        let second = tokio::time::timeout(Duration::from_secs(20), run)
            .await
            .expect("the follower subscribes again in time");
        drop(commands);
        daemon.join().expect("the daemon thread ends");
        let _removed = std::fs::remove_file(&path);

        assert_eq!(second, serde_json::to_value(fit(100).size).expect("a size"));
    }

    #[gpui::test]
    fn frames_turned_away_at_the_route_are_followed_again_once_the_client_connects_again(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{AppContext as _, VisualContext as _};

        use super::TerminalModel;
        use crate::model::dock::testing::terminal_id;
        use crate::runtime::Io;
        use crate::state::fake_daemon::{FakeDaemon, Unadmitted, wait_until};

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let fake = FakeDaemon::concurrent(|_| json!({"err": {"code": "internal"}}));
        FakeDaemon::allow(cx);
        let route = Unadmitted::new(fake.socket());
        let client = runtime
            .block_on(Client::dial(route.clone(), "terminal lost"))
            .unwrap();
        let window = cx.add_empty_window().window_handle();
        let io = Io::new(runtime.handle().clone());
        let model = cx
            .new(|cx| TerminalModel::new(terminal_id(3), true, client.clone(), io, window, cx));
        route.turn_away_once();
        fake.drop_connections();
        model.update(cx, |model, _| model.fit(fit(80)));
        wait_until(cx, |_| route.turned_away());
        let before = fake.frames().len();

        let _answer = runtime.block_on(client.status());

        wait_until(cx, |cx| {
            fake.frames().len() > before + 1
                && model.read_with(cx, |model, _| !model.is_subscribed())
        });
    }
}
