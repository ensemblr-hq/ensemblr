//! The start (phase 7, Builder C): logging, the single instance beside the
//! daemon's socket, the I/O runtime, GPUI with an explicit quit, the theme
//! in Ensemblr's look, the menu bar and the keys from the command table,
//! the tray, notifications, the App-scope handlers and the Main window.
//! Closing the window leaves the app in the tray; quitting leaves the
//! daemon and its agents running (ADR 0105).
//!
//! - `tray`: the icon, its glyph, and the menu `model::tray` lays out.
//! - `notify`: desktop notifications, with `linux` and `macos` halves.
//! - `quit`: closing the window, Quit, and Stop all agents and quit.
//! - `bench` (feature `bench`): `--bench`, which plays the bench's
//!   scenario and reports frame times (phase 7 §3).

#[cfg(feature = "bench")]
mod bench;
pub(crate) mod login;
mod notify;
pub(crate) mod quit;
pub(crate) mod tray;
pub(crate) mod window;

use std::collections::BTreeMap;
use std::io;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::WorkspaceId;
use ensemblr_core::activity::NeedsYou;
use ensemblr_core::paths::Places;
use ensemblr_core::product::Product;
use ensemblr_desktop::login::{LoginItems, OpenAtLogin};
use ensemblr_desktop::single_instance::{self, Claim};
use ensemblr_desktop::tray::TrayState;
use ensemblr_ui::theme::{self, Look};
use gpui::base::Root;
use gpui::{AnyWindowHandle, App, AppContext as _, Entity, Global, QuitMode, WindowHandle};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::{mpsc, watch};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{Layer as _, fmt};

use crate::command::{
    self, About, HideApp, HideOthers, OpenAtLogin as ToggleOpenAtLogin, Quit, ShowAll,
    ShowMainWindow, StopAllAndQuit,
};
use crate::model::Connection;
use crate::model::tray::Shown;
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::strings;
use notify::Notifier;

/// What a second launch asks the running app for: its Main window.
const ACTIVATE_MAIN: &str = r#"{"activate":"main"}"#;

/// How long a second launch waits for the running app to answer.
const FORWARD_PATIENCE: Duration = Duration::from_secs(5);

/// What the app was started with.
#[derive(Debug, Default)]
struct Launch {
    /// `--hidden`: no window, as at login.
    hidden: bool,
    /// `--bench <scenario> --bench-report <file>`.
    #[cfg(feature = "bench")]
    bench: Option<bench::Args>,
    /// `--ui-snapshots`: render the fixture-only scene matrix and exit.
    #[cfg(feature = "ui-snapshots")]
    ui_snapshots: bool,
}

impl Launch {
    /// The launch `arguments` ask for.
    #[cfg_attr(
        not(feature = "bench"),
        expect(
            clippy::while_let_on_iterator,
            reason = "the bench's flags take the argument after them"
        )
    )]
    fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut launch = Self::default();
        #[cfg(feature = "bench")]
        let mut bench = bench::Args::default();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--hidden" => launch.hidden = true,
                #[cfg(feature = "ui-snapshots")]
                "--ui-snapshots" => launch.ui_snapshots = true,
                #[cfg(not(feature = "ui-snapshots"))]
                "--ui-snapshots" => {
                    return Err(
                        "this build has no UI snapshot runner: build it with --features ui-snapshots"
                            .to_owned(),
                    );
                }
                #[cfg(feature = "bench")]
                "--bench" | "--bench-report" => {
                    let value = arguments
                        .next()
                        .ok_or_else(|| format!("{argument} takes a file"))?;
                    bench.set(&argument, value.into());
                }
                #[cfg(not(feature = "bench"))]
                "--bench" | "--bench-report" => {
                    return Err(
                        "this build has no bench: build it with --features bench".to_owned()
                    );
                }
                other => tracing::warn!(
                    argument = other,
                    "ignoring an argument Ensemblr doesn't take"
                ),
            }
        }
        #[cfg(feature = "bench")]
        {
            launch.bench = bench.finish()?;
        }
        #[cfg(all(feature = "bench", feature = "ui-snapshots"))]
        if launch.ui_snapshots && launch.bench.is_some() {
            return Err("--ui-snapshots and --bench cannot run together".to_owned());
        }
        Ok(launch)
    }
}

/// The app's own state, reachable from anywhere in GPUI.
struct Ensemblr {
    io: Io,
    app: Entity<AppState>,
    layout: Entity<Layout>,
    main: Option<WindowHandle<Root>>,
    /// Whether the tray is up: `None` while it is still registering.
    tray_shown: Option<bool>,
    /// What the tray shows; `None` when there is no tray (the bench).
    tray_state: Option<watch::Sender<TrayState>>,
    /// The menus the tray may be showing, which a pick's id names.
    tray: Shown,
    /// What the tray was last built from: the store's revision, the
    /// connection and whether the window is open.
    tray_key: Option<(u64, Connection, bool)>,
    notifier: Option<Notifier>,
    /// What needed the user when the summaries last changed; `None` until
    /// they first arrive, so a start doesn't announce what already waited.
    needing: Option<BTreeMap<WorkspaceId, NeedsYou>>,
    login: Option<Arc<dyn LoginItems>>,
    open_at_login: OpenAtLogin,
    /// The app is quitting: the windows closing now say nothing.
    quitting: bool,
}

impl Global for Ensemblr {}

/// Runs the app until the user quits, or hands this launch to the app
/// already running.
pub(crate) fn run() -> ExitCode {
    init_logging(Product::built());
    let launch = match Launch::parse(std::env::args().skip(1)) {
        Ok(launch) => launch,
        Err(refusal) => {
            eprintln!("ensemblr-app: {refusal}");
            return ExitCode::from(2);
        }
    };
    #[cfg(feature = "ui-snapshots")]
    if launch.ui_snapshots {
        crate::ui::snapshots::run();
        return ExitCode::SUCCESS;
    }
    let places = match ensemblr_client::places::places() {
        Ok(places) => places,
        Err(error) => {
            tracing::error!(%error, "couldn't tell where the daemon keeps its files");
            return ExitCode::FAILURE;
        }
    };
    let runtime = match runtime::start() {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "couldn't start the I/O runtime");
            return ExitCode::FAILURE;
        }
    };
    let (activate, activations) = mpsc::unbounded_channel();
    let claim = runtime.block_on(single_instance::claim(
        &places.app_instance_dir(),
        Some(ACTIVATE_MAIN),
        FORWARD_PATIENCE,
        move |line| activation(&line, &activate),
    ));
    let listening = match claim {
        Claim::Owner(listening) => Some(listening),
        Claim::Forwarded => {
            tracing::info!("Ensemblr is already running; it shows its window");
            runtime.shutdown_background();
            return ExitCode::SUCCESS;
        }
        Claim::Refused(reason) => {
            tracing::error!(%reason, "Ensemblr is already running but didn't answer");
            eprintln!("ensemblr-app: Ensemblr is running but didn't take this: {reason}");
            runtime.shutdown_background();
            return ExitCode::FAILURE;
        }
        Claim::Alone(reason) => {
            tracing::warn!(%reason, "no single instance; another launch starts another app");
            None
        }
    };
    let io = Io::new(runtime.handle().clone());
    let application = gpui::application()
        .with_assets(ensemblr_ui::assets::Assets)
        .with_quit_mode(QuitMode::Explicit);
    // A click on the Dock icon, or opening the app again from Finder.
    application.on_reopen(|cx| {
        show_main(cx);
    });
    application.run(move |cx| start(&io, &places, &launch, activations, cx));
    // Gives up the socket and the lock before the runtime stops.
    drop(listening);
    // Requests still waiting on the daemon are dropped, not waited for.
    runtime.shutdown_background();
    ExitCode::SUCCESS
}

/// What the running app does with a second launch's `line`.
fn activation(line: &str, activate: &mpsc::UnboundedSender<()>) -> Result<(), String> {
    let request: serde_json::Value =
        serde_json::from_str(line).map_err(|error| format!("the request isn't JSON ({error})"))?;
    match request.get("activate").and_then(serde_json::Value::as_str) {
        Some("main") => activate
            .send(())
            .map_err(|_closed| "Ensemblr is quitting.".to_owned()),
        _ => Err(
            "the request asks for nothing Ensemblr does: give {\"activate\":\"main\"}".to_owned(),
        ),
    }
}

fn init_logging(product: Product) {
    let filter = std::env::var(log_variable(product))
        .ok()
        .and_then(|targets| targets.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO));
    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(io::stderr).with_filter(filter))
        .init();
}

const fn log_variable(product: Product) -> &'static str {
    product.channel.spec().environment.log
}

fn start(
    io: &Io,
    places: &Places,
    launch: &Launch,
    mut activations: UnboundedReceiver<()>,
    cx: &mut App,
) {
    #[cfg(target_os = "macos")]
    let hidden = launch.hidden || ensemblr_desktop::login::main_app::launched_at_login();
    #[cfg(not(target_os = "macos"))]
    let hidden = launch.hidden;
    cx.set_app_identity(window::APP_ID, strings::tray::APP_NAME);
    theme::init_with(Look::Ensemblr, cx);
    ensemblr_ui::clock::tick(cx);
    command::keys::bind(cx);
    command::menus::set_menu_bar(false, cx);
    let app = cx.new(|cx| AppState::connect(io, places.clone(), cx));
    #[cfg(feature = "bench")]
    let bench = launch.bench.as_ref();
    #[cfg(not(feature = "bench"))]
    let bench: Option<()> = None;
    let layout = if bench.is_some() {
        // The bench keeps nothing between runs.
        cx.new(|_| Layout::in_memory())
    } else {
        cx.new(|_| Layout::load(places.app_layout()))
    };
    command::handlers::app_actions(&app, cx);
    app_actions(cx);
    crate::state::prefs::Prefs::start(&app, io, cx);
    crate::state::dictation::start(&app, io, cx);
    crate::ui::control::start(&app, &layout, cx);
    cx.set_global(Ensemblr {
        io: io.clone(),
        app: app.clone(),
        layout,
        main: None,
        tray_shown: None,
        tray_state: None,
        tray: Shown::default(),
        tray_key: None,
        notifier: None,
        needing: None,
        login: login::items(),
        open_at_login: OpenAtLogin::NOTHING,
        quitting: false,
    });
    cx.observe(&app, |_, cx| on_app_changed(cx)).detach();
    cx.on_window_closed(|cx, closed| {
        let ensemblr = cx.global_mut::<Ensemblr>();
        if ensemblr.main.is_some_and(|main| main.window_id() == closed) {
            ensemblr.main = None;
            quit::window_closed(cx);
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        while activations.recv().await.is_some() {
            cx.update(|cx| {
                show_main(cx);
            });
        }
    })
    .detach();
    #[cfg(feature = "bench")]
    if let Some(args) = bench {
        bench::start(args, cx);
        return;
    }
    tray::start(io, cx);
    notify::start(io, cx);
    login::read(cx);
    if hidden {
        tracing::info!("started hidden; the tray opens the window");
    } else {
        show_main(cx);
    }
}

/// Registers the App-scope handlers the start owns, each run in
/// `cx.defer`: GPUI holds the key window while a menu action dispatches.
fn app_actions(cx: &mut App) {
    cx.on_action(|_: &ShowMainWindow, cx| {
        cx.defer(|cx| {
            show_main(cx);
        });
    });
    cx.on_action(|_: &ToggleOpenAtLogin, cx| cx.defer(login::toggle));
    cx.on_action(|_: &About, cx| cx.defer(about));
    cx.on_action(|_: &HideApp, cx| cx.defer(|cx| cx.hide()));
    cx.on_action(|_: &HideOthers, cx| cx.defer(|cx| cx.hide_other_apps()));
    cx.on_action(|_: &ShowAll, cx| cx.defer(|cx| cx.unhide_other_apps()));
    cx.on_action(|_: &Quit, cx| cx.defer(quit::quit));
    cx.on_action(|_: &StopAllAndQuit, cx| cx.defer(quit::ask_to_stop_all));
}

/// The Main window, while it is open.
pub(crate) fn main_window(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<Ensemblr>()
        .and_then(|ensemblr| ensemblr.main)
        .map(Into::into)
}

/// Shows the Main window, opening it if it is closed, and answers it;
/// `None` when the platform refused it.
fn show_main(cx: &mut App) -> Option<WindowHandle<Root>> {
    // On macOS a window comes forward only in the active app.
    #[cfg(target_os = "macos")]
    cx.activate(true);
    if let Some(main) = cx.global::<Ensemblr>().main
        && main
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return Some(main);
    }
    let ensemblr = cx.global::<Ensemblr>();
    let (app, layout) = (ensemblr.app.clone(), ensemblr.layout.clone());
    let main = window::open_main(app, layout, cx)?;
    cx.global_mut::<Ensemblr>().main = Some(main);
    tray::refresh(cx);
    Some(main)
}

/// What follows a change in the app's state: the tray, and the
/// notification that a Workspace needs the user.
fn on_app_changed(cx: &mut App) {
    tray::refresh(cx);
    notify::announce(cx);
}

/// How many Sessions run a turn or wait for the user.
fn running_sessions(cx: &App) -> u32 {
    cx.global::<Ensemblr>()
        .app
        .read(cx)
        .store()
        .running_sessions()
}

/// Says what Ensemblr is, in the Main window.
fn about(cx: &mut App) {
    let Some(main) = show_main(cx) else {
        return;
    };
    say_about(main, cx);
}

/// Opens About's dialog in `main`, through its untyped handle: the typed
/// one holds the window's `Root`, which the dialog reads, and panics.
fn say_about(main: WindowHandle<Root>, cx: &mut App) {
    let (title, version) = strings::tray::about();
    let shown = AnyWindowHandle::from(main).update(cx, |_, window, cx| {
        ensemblr_ui::dialog::open_alert(
            ensemblr_ui::dialog::Size::Small,
            window,
            cx,
            move |alert, _, _| alert.title(title).description(version.clone()),
        );
    });
    if let Err(error) = shown {
        tracing::warn!(%error, "couldn't show About");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ensemblr_core::product::{Channel, UpdatePolicy};

    fn launch(arguments: &[&str]) -> Result<Launch, String> {
        Launch::parse(arguments.iter().map(ToString::to_string))
    }

    #[test]
    fn hidden_opens_no_window_and_nothing_else_changes_the_start() {
        assert!(launch(&["--hidden"]).unwrap().hidden);
        assert!(!launch(&["--frobnicate"]).unwrap().hidden);
    }

    #[cfg(feature = "ui-snapshots")]
    #[test]
    fn ui_snapshots_selects_the_fixture_only_runner() {
        assert!(launch(&["--ui-snapshots"]).unwrap().ui_snapshots);
    }

    #[cfg(not(feature = "ui-snapshots"))]
    #[test]
    fn ui_snapshots_requires_the_runner_feature() {
        assert_eq!(
            launch(&["--ui-snapshots"]).unwrap_err(),
            "this build has no UI snapshot runner: build it with --features ui-snapshots"
        );
    }

    #[cfg(all(feature = "bench", feature = "ui-snapshots"))]
    #[test]
    fn ui_snapshots_and_the_live_bench_are_distinct_launches() {
        assert!(
            launch(&[
                "--ui-snapshots",
                "--bench",
                "scenario.json",
                "--bench-report",
                "report.json",
            ])
            .is_err()
        );
    }

    struct Blank;

    impl gpui::Render for Blank {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<'_, Self>,
        ) -> impl gpui::IntoElement {
            gpui::Empty
        }
    }

    #[gpui::test]
    fn about_opens_its_dialog_in_the_main_window(cx: &mut gpui::TestAppContext) {
        cx.update(theme::init);
        let main = cx.add_window(|window, cx| Root::new(cx.new(|_| Blank), window, cx));

        cx.update(|cx| say_about(main, cx));
        cx.run_until_parked();

        let open = cx.update(|cx| {
            AnyWindowHandle::from(main).update(cx, |_, window, cx| {
                gpui_component::WindowExt::has_active_dialog(window, cx)
            })
        });
        assert_eq!(open.ok(), Some(true), "About shows its dialog");
    }

    #[test]
    fn a_second_launch_may_only_ask_for_the_main_window() {
        let (activate, mut activations) = mpsc::unbounded_channel();

        assert_eq!(activation(ACTIVATE_MAIN, &activate), Ok(()));
        assert_eq!(activations.try_recv(), Ok(()));
        assert!(activation(r#"{"activate":"quick-panel"}"#, &activate).is_err());
        assert!(activation("not json", &activate).is_err());
        assert!(activations.try_recv().is_err());
    }

    #[test]
    fn each_channel_reads_only_its_log_filter() {
        let cases = [
            (Channel::Release, "ENSEMBLR_LOG"),
            (Channel::Canary, "ENSEMBLR_CANARY_LOG"),
            (Channel::Dev, "ENSEMBLR_NEXT_LOG"),
        ];
        for (channel, expected) in cases {
            assert_eq!(
                log_variable(Product {
                    channel,
                    update_policy: UpdatePolicy::Developer,
                }),
                expected
            );
        }
    }
}
