//! Starting the app: the runtime, GPUI, the tray icon and the Main window.
//!
//! The app is resident (ADR 0003): it keeps running with no window open and
//! comes back from the tray. Started with `--hidden`, as it is at login, it
//! opens no window until asked. Without a tray icon there is no way back to
//! a closed window, so then closing the Main window quits.

use std::env;
use std::io;
use std::process::ExitCode;

use gpui::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Global, QuitMode, TitlebarOptions,
    WindowBounds, WindowDecorations, WindowOptions, px, size,
};
use gpui_component::{Theme, TitleBar};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{Layer as _, fmt};

use crate::model::status::Tray;
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::tray::{self, TrayEvent};
use crate::ui::main_window::MainWindow;

/// The Wayland app id, the same as the Mac app's bundle id.
const APP_ID: &str = "com.theswisscheese.concierge";

/// The flag the login autostart passes.
const HIDDEN: &str = "--hidden";

/// The app's own state, reachable from anywhere in GPUI.
struct Concierge {
    app: Entity<AppState>,
    main_window: Option<AnyWindowHandle>,
}

impl Global for Concierge {}

/// Runs the UI until the user quits.
pub(crate) fn run() -> ExitCode {
    init_logging();
    let hidden = env::args().skip(1).any(|argument| argument == HIDDEN);
    let runtime = match runtime::start() {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "couldn't start the I/O runtime");
            return ExitCode::FAILURE;
        }
    };
    let io = Io::new(runtime.handle().clone());
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| start(&io, hidden, cx));
    // Tasks still waiting on the daemon are dropped, not waited for.
    runtime.shutdown_background();
    ExitCode::SUCCESS
}

fn start(io: &Io, hidden: bool, cx: &mut App) {
    gpui_component::init(cx);
    Theme::sync_system_appearance(None, cx);
    let app = cx.new(|_| AppState::new(io.clone()));
    app.update(cx, AppState::connect);
    cx.set_global(Concierge {
        app,
        main_window: None,
    });

    let mut tray_events = io.forward(tray::run);
    cx.spawn(async move |cx| {
        while let Some(event) = tray_events.recv().await {
            cx.update(|cx| on_tray(event, cx));
        }
    })
    .detach();

    cx.on_window_closed(|cx, _| {
        let tray = cx.global::<Concierge>().app.read(cx).tray().clone();
        if tray != Tray::Shown && cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();

    if !hidden {
        show_main_window(cx);
    }
}

fn on_tray(event: TrayEvent, cx: &mut App) {
    let app = cx.global::<Concierge>().app.clone();
    match event {
        TrayEvent::Shown => app.update(cx, |app, cx| app.set_tray(Tray::Shown, cx)),
        TrayEvent::Unavailable(reason) => {
            app.update(cx, |app, cx| app.set_tray(Tray::Unavailable { reason }, cx));
            // Without the tray, a hidden app could never be reached.
            show_main_window(cx);
        }
        TrayEvent::Open => show_main_window(cx),
        TrayEvent::NewChat => {
            show_main_window(cx);
            app.update(cx, AppState::new_chat);
        }
        TrayEvent::Quit => cx.quit(),
    }
}

/// Brings the Main window forward, opening it if it isn't open.
fn show_main_window(cx: &mut App) {
    if let Some(window) = cx.global::<Concierge>().main_window
        && window
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let app = cx.global::<Concierge>().app.clone();
    // The window draws its own title bar, so it looks the same on every
    // desktop, GNOME included, which draws none for us.
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1180.), px(780.)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("Concierge".into()),
            ..TitleBar::title_bar_options()
        }),
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(APP_ID.to_owned()),
        window_min_size: Some(size(px(760.), px(520.))),
        ..TitleBar::window_options()
    };
    match gpui::open_window(options, cx, |window, cx| {
        cx.new(|cx| MainWindow::new(app, window, cx))
    }) {
        Ok((window, _)) => cx.global_mut::<Concierge>().main_window = Some(window),
        Err(error) => tracing::error!(%error, "couldn't open the Main window"),
    }
}

/// Plain lines on stderr, filtered by `CONCIERGE_LOG` like the daemon's.
fn init_logging() {
    let filter = env::var("CONCIERGE_LOG")
        .ok()
        .and_then(|targets| targets.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO));
    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(io::stderr).with_filter(filter))
        .init();
}
