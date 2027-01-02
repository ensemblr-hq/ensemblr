use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc as std_mpsc;
use std::time::Duration;

use ensemblr_client::Client;
use ensemblr_core::terminal::{CellPx, Frame, GridSize, Modes, Palette, ScrollView, TerminalId};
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
        Op::Quiet(TerminalOp::Resize {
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
        matches!(&sent, Op::Quiet(TerminalOp::Resize { size, .. }) if size.cols == 100),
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

    let model = cx.new(|_| TerminalModel::offline(terminal_id(3), true, fixtures::fresh_shell()));
    model.update(cx, |model, cx| {
        model.fit(fit(80));
        model.receive(
            vec![Feed::Ended(ensemblr_client::ClientError::Disconnected)],
            cx,
        );
        assert_eq!(model.fitted(), Some(fit(80)));
    });
}

/// A resize made while the follower is reconnecting resubscribes at the new
/// size. The daemon hangs up for good, removing its socket, so the client's
/// first redial fails and sleeps; then the daemon comes back at the same path,
/// and the follower must subscribe again with the size it was last given.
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
        daemon_commands.recv().ok();
        drop(first);
        drop(listener);
        let _removed = std::fs::remove_file(&daemon_path);
        let _gone = sizes.send(Value::Null);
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
    let model =
        cx.new(|cx| TerminalModel::new(terminal_id(3), true, client.clone(), io, window, cx));
    route.turn_away_once();
    fake.drop_connections();
    model.update(cx, |model, _| model.fit(fit(80)));
    wait_until(cx, |_| route.turned_away());
    let before = fake.frames().len();

    let _answer = runtime.block_on(client.status());

    wait_until(cx, |cx| {
        fake.frames().len() > before + 1 && model.read_with(cx, |model, _| !model.is_subscribed())
    });
}

#[gpui::test]
fn a_resize_while_the_route_turns_the_app_away_says_nothing(cx: &mut gpui::TestAppContext) {
    use ensemblr_core::terminal::Secret;
    use gpui::base::Root;
    use gpui::{AppContext as _, VisualContext as _};
    use gpui_component::WindowExt as _;

    use super::TerminalModel;
    use crate::model::dock::testing::terminal_id;
    use crate::runtime::Io;
    use crate::state::fake_daemon::{FakeDaemon, Unadmitted, wait_until};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let fake = FakeDaemon::concurrent(|_| json!({"err": {"code": "internal"}}));
    FakeDaemon::allow(cx);
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let route = Unadmitted::new(fake.socket());
    let client = runtime
        .block_on(Client::dial(route.clone(), "terminal resized"))
        .unwrap();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        Root::new(body, window, cx)
    });
    let window = cx.window_handle();
    let io = Io::new(runtime.handle().clone());
    let model =
        cx.new(|cx| TerminalModel::new(terminal_id(3), true, client.clone(), io, window, cx));
    route.shut();
    fake.drop_connections();
    model.update(cx, |model, _| model.fit(fit(80)));
    wait_until(cx, |_| route.turned_away());

    model.update(cx, |model, _| model.fit(fit(100)));
    let ran = model.update(cx, |model, _| model.answer(Secret::new(String::new())));
    runtime.block_on(ran);
    cx.run_until_parked();

    let shown = cx.update(|window, cx| window.notifications(cx).len());
    assert_eq!(shown, 0);
}
