//! Starting the app: the single instance, the runtime, GPUI, the tray icon,
//! the global hotkey, the Main window and the Quick panel.
//!
//! The app is resident (ADR 0003): it keeps running with no window open and
//! comes back from the tray or menu-bar icon, the hotkey, a second launch or,
//! on macOS, a click on its Dock icon. There is one per session (ADR 0020,
//! 0063): a second `concierge-app` hands what it was launched for to the
//! running one, over D-Bus on Linux and a Unix socket on macOS, and exits.
//! Started with `--hidden`, as it is at login on Linux, or as a login item
//! on macOS (ADR 0067), it opens no window until asked. Closing the last
//! window leaves the app running as long as something can bring a window
//! back: the tray icon, the global hotkey or a second launch, which reaches
//! the running one. Only when nothing can does closing it quit. The tray or
//! menu-bar icon's Quit ends the app, and so does the Quit button Settings
//! shows where there is no icon. On Linux,
//! Quit's shortcut, Ctrl+Q until the user picks another, ends it too. On
//! macOS, ⌘Q closes the windows and the app stays in the menu bar, with a
//! Dock icon only while the Main window is open (ADR 0063).
//!
//! What another app shares arrives the same way, as a launch or through the
//! running one, and opens the Share picker, or goes straight to a Task's
//! Composer when the launch named one (ADR 0039). On macOS the Share
//! extension, Finder and web pages have the system open files and links in
//! the app instead, which starts it if need be (ADR 0292).

#[cfg(any(target_os = "macos", test))]
mod menu_bar;
mod resident;

use std::env;
use std::io::{self, IsTerminal as _, Read, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use concierge_core::Share;
use ensemblr_ui::timeline::rail::{NextPrompt, PreviousPrompt, Step};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, Global, QuitMode,
    TitlebarOptions, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowId,
    WindowOptions, px, size,
};
use gpui_component::{Theme, TitleBar};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::clipboard;
use crate::command::{Received, ShareRequest, ShareTarget, Source, UiCommand};
use crate::control::{self, Claim};
use crate::hotkey::{self, HotkeyEvent, HotkeyRequest};
#[cfg(target_os = "linux")]
use crate::install;
use crate::latency;
use crate::launch::{self, Launch};
use crate::layout::LayoutFile;
use crate::model::selection::{SettingsSection, Switch};
use crate::model::status::{Hotkey, Tray};
use crate::opened::{self, Opened};
use crate::runtime::{self, Io};
use crate::service::Supervisor;
use crate::shortcuts::ShortcutsFile;
use crate::state::app::{AppState, ShareReturned};
use crate::state::share::Picked;
use crate::state::{automation, dictation, motion, shortcuts};
use crate::tray::{self, TrayEvent};
use crate::ui::main_window::{
    self, MainWindow, NewChat, NextTask, OpenSettings, PreviousTask, Quit, SearchTasks,
    ToggleOutputs, ToggleSidebar,
};
use crate::ui::overlay;
use crate::ui::quick_panel::{PopOut, QuickPanel};
use crate::ui::share_picker::SharePicker;
use crate::ui::{assets, theme};
use crate::ui::{automation_view, computer_use, project_view};

/// The app id: the Wayland app id, the macOS bundle id (ADR 0216), and the
/// D-Bus name the running UI owns on Linux.
pub(crate) const APP_ID: &str = "dev.ensemblr.concierge";

/// The app's own state, reachable from anywhere in GPUI.
struct Concierge {
    app: Entity<AppState>,
    main_window: Option<AnyWindowHandle>,
    /// The Main window's view, which its shortcuts act on.
    main_view: Option<WeakEntity<MainWindow>>,
    quick_panel: Option<AnyWindowHandle>,
    /// The Share picker, while it is open.
    share_picker: Option<(AnyWindowHandle, WeakEntity<SharePicker>)>,
}

impl Global for Concierge {}

/// The most `concierge share` may write on stdin, in bytes: well past
/// what a Share keeps.
const MAX_STDIN_SHARE: u64 = 4 * 1024 * 1024;

/// What the running UI opens as it starts.
#[derive(Debug, Clone)]
struct Startup {
    main_window: bool,
    /// `--quick-panel`, stamped when the process started.
    quick_panel: Option<Received>,
    /// What the launch shares, or `--share-selection`.
    share: Option<Received>,
    /// Why the AppImage couldn't install itself, worded by
    /// [`install_notice`] for the Main window.
    /// Always `None` on macOS.
    install_problem: Option<String>,
}

/// Runs the UI until the user quits, or hands this launch to the UI already
/// running. It reads the launch from the process's arguments and returns the
/// process's exit code: failure when the launch is refused, the I/O runtime
/// can't start, or the running app didn't take the request.
///
/// A refused launch prints its reason last and plain, since `concierge share`
/// shows the last line. On macOS every start launches into the menu bar
/// without a Dock icon, and the Main window turns it on when it opens. So a
/// start that opens no window never shows one: `--hidden`, `--quick-panel`,
/// and a login item, which macOS starts with no arguments, so the app learns
/// what it is only once it runs (ADR 0067). Only macOS asks a running app to
/// show itself again, on a click on its Dock icon or on opening it from
/// Finder. The bus name is given up before the runtime it runs on stops, and
/// tasks still waiting on the daemon are dropped, not waited for.
pub(crate) fn run() -> ExitCode {
    let started = Instant::now();
    ensemblr_host::logging::to_stderr("CONCIERGE_LOG");
    let launch = match read_launch() {
        Ok(launch) => launch,
        Err(refusal) => {
            eprintln!("concierge-app: {refusal}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(print) = launch.print {
        return print_text(&mut io::stdout().lock(), print.text());
    }
    #[cfg(target_os = "linux")]
    if let Some(request) = launch.request {
        return install::run(request);
    }
    for argument in &launch.unknown {
        tracing::warn!(%argument, "ignoring an argument Concierge doesn't take");
    }
    let runtime = match runtime::start() {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "couldn't start the I/O runtime");
            return ExitCode::FAILURE;
        }
    };
    let (control, commands) = match runtime.block_on(control::claim(launch.forward())) {
        Claim::Owner {
            connection,
            commands,
        } => (Some(connection), Some(commands)),
        Claim::Forwarded => {
            tracing::info!("Concierge is already running; it took this launch's request");
            announce(launch.json, "shared");
            runtime.shutdown_background();
            return ExitCode::SUCCESS;
        }
        Claim::Refused(reason) => {
            tracing::error!(%reason, "Concierge is already running but didn't take the request");
            eprintln!("concierge-app: Concierge is running but didn't take this: {reason}");
            runtime.shutdown_background();
            return ExitCode::FAILURE;
        }
        Claim::Alone(reason) => {
            tracing::warn!(
                %reason,
                "couldn't reach the session bus; another launch will start another Concierge"
            );
            (None, None)
        }
    };
    announce(launch.json, "opened");
    if launch.json {
        let_go_of_stdio();
    }
    let startup = Startup {
        main_window: launch.opens_main_window(),
        quick_panel: launch.quick_panel.then_some(Received {
            command: UiCommand::OpenQuickPanel,
            source: Source::Launch,
            at: started,
        }),
        share: launch_share(&launch).map(|command| Received {
            command,
            source: Source::Launch,
            at: started,
        }),
        #[cfg(target_os = "linux")]
        install_problem: install::on_start(),
        #[cfg(not(target_os = "linux"))]
        install_problem: None,
    };
    let io = Io::new(runtime.handle().clone());
    let application = gpui::application()
        .with_assets(assets::Assets)
        .with_quit_mode(QuitMode::Explicit);
    #[cfg(target_os = "macos")]
    let application = application.with_windowing(gpui::WindowingRequest::Headless);
    application.on_reopen(show_main_window);
    let (open, opened) = opened::channel();
    application.on_open_urls(open);
    application.run(move |cx| start(&io, startup, commands, opened, cx));
    drop(control);
    runtime.shutdown_background();
    ExitCode::SUCCESS
}

/// The notice for an AppImage that couldn't install itself, in the language
/// on screen, so call it once [`crate::language::start`] ran.
///
/// Args:
///     reason: why the install failed.
///
/// Returns: the notice.
pub(crate) fn install_notice(reason: &str) -> String {
    crate::words::tr_with(
        "app-couldnt-set-up-start-at-login",
        &[("reason", reason.into())],
    )
}

/// Starts the app in `cx`: its globals, menus, tray, windows and services.
/// `io` runs the client, `startup` says what to open, `commands` brings what
/// later launches ask for and `opened` what macOS has the app open. macOS says
/// a login item started the app only while it handles the launch, so that is
/// read first. The daemon's agent and the app start at login once the app from
/// the bundle registered them. The menu bar's own keys go before the user's
/// shortcuts, so a shortcut put on one of them keeps it, and the menus, which
/// show the shortcuts, come after. A daemon that doesn't answer is started
/// through its service manager (ADR 0064). Computer use refuses to start while
/// no UI hosts its consent prompts and overlays, so the app hosts them for as
/// long as it runs. A Share that couldn't go where it was sent comes back to
/// the picker.
fn start(
    io: &Io,
    mut startup: Startup,
    commands: Option<UnboundedReceiver<Received>>,
    opened: Opened,
    cx: &mut App,
) {
    #[cfg(target_os = "macos")]
    let at_login = ensemblr_desktop::login::main_app::launched_at_login();
    #[cfg(not(target_os = "macos"))]
    let at_login = false;
    if at_login {
        tracing::info!("started as a login item; no window opens");
    }
    #[cfg(target_os = "macos")]
    crate::login_item::start();
    theme::init(cx);
    crate::language::start(cx);
    theme::use_desktop_ui_font(cx);
    Theme::sync_system_appearance(None, cx);
    ensemblr_ui::clock::tick(cx);
    #[cfg(target_os = "macos")]
    crate::menus::bind_keys(cx);
    crate::ui::keyboard::bind_keys(cx);
    ensemblr_ui::model_picker::bind_keys(cx);
    ensemblr_ui::question::bind_keys(cx);
    start_shortcuts(cx);
    #[cfg(target_os = "macos")]
    menu_bar::start(cx);
    let app = cx.new(|_| AppState::new(io.clone()));
    let (hotkey_requests, requests) = mpsc::unbounded_channel::<HotkeyRequest>();
    let single_instance = commands.is_some();
    app.update(cx, |app, cx| {
        if let Some(file) = LayoutFile::from_env() {
            app.restore_layout(file, cx);
        } else {
            tracing::warn!(
                "neither XDG_STATE_HOME nor HOME is set; the Main window's layout won't be kept"
            );
        }
        app.keep_prompts_in(automation::prompts_directory());
        app.set_single_instance(single_instance, cx);
        app.set_hotkey_requests(hotkey_requests);
        if let Some(reason) = startup.install_problem.take() {
            app.report(install_notice(&reason), cx);
        }
        app.supervise(Supervisor::system(), cx);
        app.connect(cx);
    });
    computer_use::start(&app, cx);
    dictation::start(cx);
    let drafts = app.clone();
    clipboard::start(move |cx| held_files(&drafts, cx), cx);
    motion::start(io, cx);
    cx.set_global(Concierge {
        app,
        main_window: None,
        main_view: None,
        quick_panel: None,
        share_picker: None,
    });
    #[cfg(target_os = "macos")]
    cx.on_app_quit(dock_quit).detach();

    let shares = cx.global::<Concierge>().app.clone();
    cx.subscribe(&shares, |_, returned: &ShareReturned, cx| {
        open_share_picker(&returned.share, false, Some(returned.problem.clone()), cx);
    })
    .detach();

    let (waiting, waiting_seen) = tokio::sync::watch::channel(0);
    let watched = cx.global::<Concierge>().app.clone();
    cx.observe(&watched, move |app, cx| {
        let count = app.read(cx).tasks().waiting_for_user();
        waiting.send_if_modified(|seen| std::mem::replace(seen, count) != count);
    })
    .detach();
    let mut tray_events = tray::start(io, waiting_seen, cx);
    cx.spawn(async move |cx| {
        while let Some(event) = tray_events.recv().await {
            cx.update(|cx| on_tray(event, cx));
        }
    })
    .detach();

    let mut hotkey_events = hotkey::start(io, requests, cx);
    cx.spawn(async move |cx| {
        while let Some(event) = hotkey_events.recv().await {
            cx.update(|cx| on_hotkey(event, cx));
        }
    })
    .detach();

    if let Some(mut commands) = commands {
        cx.spawn(async move |cx| {
            while let Some(received) = commands.recv().await {
                cx.update(|cx| on_command(received, cx));
            }
        })
        .detach();
    }

    cx.on_window_closed(window_closed).detach();

    startup.main_window &= !at_login;
    open_first(startup, opened, cx);
}

/// The files that wait for their message: what `app`'s drafts and waiting
/// Shares hold, and the open Share picker.
fn held_files(app: &Entity<AppState>, cx: &App) -> Vec<PathBuf> {
    let sharing = cx
        .try_global::<Concierge>()
        .and_then(|concierge| concierge.share_picker.as_ref())
        .and_then(|(_, picker)| picker.upgrade())
        .map(|picker| picker.read(cx).files(cx));
    let drafts = app.read(cx).draft_files();
    drafts
        .into_iter()
        .chain(sharing.unwrap_or_default())
        .collect()
}

/// Opens what `startup` asks for, and what macOS had the app open while it
/// was starting; `opened` goes on bringing more, and the files each brings may
/// take the place of old ones. An app that was started to take a Share shows
/// the Share picker alone, without the Main window.
fn open_first(startup: Startup, mut opened: Opened, cx: &mut App) {
    let waiting = opened.waiting();
    if startup.main_window && waiting.is_empty() {
        show_main_window(cx);
    }
    let asked = startup.quick_panel.into_iter().chain(startup.share);
    for received in asked.chain(waiting) {
        on_command(received, cx);
    }
    cx.spawn(async move |cx| {
        while let Some(received) = opened.next().await {
            cx.update(|cx| {
                on_command(received, cx);
                clipboard::clear_old(cx);
            });
        }
    })
    .detach();
}

/// Forgets the window that closed, and quits when it was the last one and
/// nothing can bring a window back.
fn window_closed(cx: &mut App, closed: WindowId) {
    let concierge = cx.global_mut::<Concierge>();
    if concierge
        .main_window
        .is_some_and(|main| main.window_id() == closed)
    {
        concierge.main_window = None;
        concierge.main_view = None;
    }
    if concierge
        .quick_panel
        .is_some_and(|panel| panel.window_id() == closed)
    {
        concierge.quick_panel = None;
    }
    if concierge
        .share_picker
        .as_ref()
        .is_some_and(|(picker, _)| picker.window_id() == closed)
    {
        concierge.share_picker = None;
    }
    #[cfg(target_os = "macos")]
    resident::follow_dock(cx);
    let app = cx.global::<Concierge>().app.clone();
    if cx.windows().is_empty() && !app.read(cx).can_return() {
        quit_after_edits(cx);
    }
}

/// Runs the unsaved edits check before explicit Quit.
pub(crate) fn quit_explicit(cx: &mut App) {
    let app = cx.global::<Concierge>().app.clone();
    app.update(cx, |app, cx| app.leave(Switch::Quit, cx));
    if app.read(cx).is_asking_to_discard() {
        show_main_window(cx);
    }
}

/// Defers a ready update once the app can quit.
pub(crate) fn quit_after_edits(cx: &mut App) {
    let controls = cx.global::<Concierge>().app.read(cx).updates().cloned();
    crate::state::app::updates::LocalUpdates::quit(controls.as_ref(), |cx| cx.quit(), cx);
}

/// Runs the unsaved Automation check for a restart from any update surface.
pub(crate) fn guard_update_restart(version: String, window: AnyWindowHandle, cx: &mut App) {
    let app = cx.global::<Concierge>().app.clone();
    app.update(cx, |app, cx| {
        app.leave(Switch::Restart(version, window), cx)
    });
    if app.read(cx).is_asking_to_discard() {
        cx.defer(show_main_window);
    }
}

/// Defers on native macOS Quit, within GPUI's shutdown deadline.
#[cfg(target_os = "macos")]
fn dock_quit(cx: &mut App) -> impl Future<Output = ()> + use<> {
    let controls = cx.global::<Concierge>().app.read(cx).updates().cloned();
    let deferred = crate::state::app::updates::LocalUpdates::defer_for_quit(controls.as_ref(), cx);
    async move {
        if let Some(deferred) = deferred {
            deferred.await;
        }
    }
}

/// Handles each tray event in `cx`. On macOS it keeps the Dock icon in step with tray availability.
fn on_tray(event: TrayEvent, cx: &mut App) {
    let app = cx.global::<Concierge>().app.clone();
    match event {
        TrayEvent::Shown => app.update(cx, |app, cx| app.set_tray(Tray::Shown, cx)),
        TrayEvent::Unavailable(reason) => {
            app.update(cx, |app, cx| app.set_tray(Tray::Unavailable { reason }, cx));
            keep_reachable(cx);
        }
        TrayEvent::Command(command) => on_command(Received::now(command, Source::Tray), cx),
        TrayEvent::CheckForUpdates => check_for_updates(cx),
        TrayEvent::Quit => quit_explicit(cx),
    }
    #[cfg(target_os = "macos")]
    resident::follow_dock(cx);
}

fn on_hotkey(event: HotkeyEvent, cx: &mut App) {
    let app = cx.global::<Concierge>().app.clone();
    let hotkey = match event {
        HotkeyEvent::Pressed(received) => return on_command(received, cx),
        HotkeyEvent::ConfigureFailed(reason) => {
            app.update(cx, |app, cx| app.hotkey_settings_failed(reason, cx));
            return;
        }
        HotkeyEvent::Bound {
            triggers,
            configurable,
            fresh,
        } => {
            let hotkey = Hotkey::Bound {
                triggers,
                configurable,
            };
            app.update(cx, |app, cx| app.hotkey_bound(hotkey, fresh, cx));
            keep_reachable(cx);
            return;
        }
        HotkeyEvent::Off => Hotkey::Off,
        HotkeyEvent::Unavailable(reason) => Hotkey::Unavailable { reason },
    };
    app.update(cx, |app, cx| app.set_hotkey(hotkey, cx));
    keep_reachable(cx);
}

/// Opens the Main window when no window is open and nothing else could bring
/// one back, such as a hidden app on a desktop with no tray, no shortcut portal
/// and no D-Bus: it would be running with no way to reach it. Where a second
/// launch can reach the app, a hidden start stays hidden.
fn keep_reachable(cx: &mut App) {
    let can_return = cx.global::<Concierge>().app.read(cx).can_return();
    if !can_return && cx.windows().is_empty() {
        show_main_window(cx);
    }
}

/// Does what the tray, the hotkey, a second launch or a click on one of the
/// daemon's notifications asked for.
fn on_command(received: Received, cx: &mut App) {
    let Received {
        command,
        source,
        at,
    } = received;
    match command {
        UiCommand::OpenMain => show_main_window(cx),
        UiCommand::NewChat => {
            show_main_window(cx);
            let app = cx.global::<Concierge>().app.clone();
            app.update(cx, AppState::new_chat);
        }
        UiCommand::OpenSettings => show_settings(None, cx),
        UiCommand::OpenQuickPanel => {
            if !activate_quick_panel(cx) {
                open_quick_panel(source, at, cx);
            }
        }
        UiCommand::ToggleQuickPanel => toggle_quick_panel(source, at, cx),
        UiCommand::Share(request) => share(*request, cx),
        UiCommand::ShareSelection => open_share_picker(&Share::new(), true, None, cx),
        UiCommand::OpenTask(task) => {
            let app = cx.global::<Concierge>().app.clone();
            app.update(cx, |app, cx| app.select(Some(task), cx));
            show_main_window(cx);
        }
    }
}

/// Puts what another app shared where it was asked to go: a Task's
/// Composer in the Main window when the launch named one, or the Share
/// picker.
fn share(request: ShareRequest, cx: &mut App) {
    let ShareRequest { share, target } = request;
    let app = cx.global::<Concierge>().app.clone();
    match target {
        ShareTarget::Picker => return open_share_picker(&share, false, None, cx),
        ShareTarget::Task(task) => {
            app.update(cx, |app, cx| app.share_to_task(task, share, cx));
        }
        ShareTarget::NewChat => {
            app.update(cx, |app, cx| app.share_to_new_task(None, share, cx));
        }
    }
    show_main_window(cx);
}

/// Opens the Share picker with `share`, reading the text selected on screen
/// too when `for_selection`. A picker already open takes `share` in, reads
/// the selection again when asked, and comes forward.
fn open_share_picker(share: &Share, for_selection: bool, problem: Option<String>, cx: &mut App) {
    if let Some((window, view)) = cx.global::<Concierge>().share_picker.clone() {
        let added = window.update(cx, |_, window, cx| {
            let added = view.update(cx, |picker, cx| {
                picker.add(share.clone(), cx);
                if for_selection {
                    picker.read_selection_again(window, cx);
                }
                if let Some(problem) = problem.clone() {
                    picker.refuse(problem, cx);
                }
            });
            window.activate_window();
            added.is_ok()
        });
        if matches!(added, Ok(true)) {
            return;
        }
    }
    let app = cx.global::<Concierge>().app.clone();
    let opened = overlay::open(&SharePicker::overlay(cx), cx, |window, cx| {
        let app = app.clone();
        let share = share.clone();
        cx.new(|cx| SharePicker::new(app, share, for_selection, window, cx))
    });
    match opened {
        Ok((window, view, surface)) => {
            tracing::debug!(?surface, "opened the Share picker");
            if let Some(problem) = problem {
                view.update(cx, |picker, cx| picker.refuse(problem, cx));
            }
            cx.subscribe(&view, |_, _: &Picked, cx| picked(cx)).detach();
            cx.global_mut::<Concierge>().share_picker = Some((window, view.downgrade()));
        }
        Err(error) => tracing::error!(%error, "couldn't open the Share picker"),
    }
}

/// The Share went to a Task: shows it in the Main window, then closes the
/// picker, so a window stays open throughout. `cx` opens and closes them.
fn picked(cx: &mut App) {
    show_main_window(cx);
    resident::close_share_picker(cx);
}

/// Opens the Quick panel and logs how long after the command that came from
/// `source` at `at` GPUI started its first frame. The frame is drawn and
/// presented after that.
fn open_quick_panel(source: Source, at: Instant, cx: &mut App) {
    let app = cx.global::<Concierge>().app.clone();
    let opened = overlay::open(&QuickPanel::overlay(cx), cx, |window, cx| {
        window.on_next_frame(move |_, _| {
            latency::quick_panel_visible(source, at);
        });
        let app = app.clone();
        cx.new(|cx| QuickPanel::new(app, window, cx))
    });
    match opened {
        Ok((window, view, surface)) => {
            tracing::debug!(?surface, "opened the Quick panel");
            cx.subscribe(&view, |_, _: &PopOut, cx| pop_out(cx))
                .detach();
            cx.global_mut::<Concierge>().quick_panel = Some(window);
        }
        Err(error) => tracing::error!(%error, "couldn't open the Quick panel"),
    }
}

/// The hotkey: opens the Quick panel, or closes it. A panel that is open
/// but not focused, such as a plain window on GNOME that another window
/// covers, comes forward instead, because the user can't see it to close it.
fn toggle_quick_panel(source: Source, at: Instant, cx: &mut App) {
    let active = cx.global::<Concierge>().quick_panel.and_then(|panel| {
        panel
            .update(cx, |_, window, _| window.is_window_active())
            .ok()
    });
    match active {
        Some(true) => {
            close_quick_panel(cx);
        }
        Some(false) => {
            activate_quick_panel(cx);
        }
        None => open_quick_panel(source, at, cx),
    }
}

/// Brings the Quick panel forward. False when it isn't open.
fn activate_quick_panel(cx: &mut App) -> bool {
    cx.global::<Concierge>().quick_panel.is_some_and(|panel| {
        panel
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    })
}

/// Closes the Quick panel. False when it wasn't open.
fn close_quick_panel(cx: &mut App) -> bool {
    cx.global_mut::<Concierge>()
        .quick_panel
        .take()
        .is_some_and(|panel| {
            panel
                .update(cx, |_, window, _| window.remove_window())
                .is_ok()
        })
}

/// The Quick panel's Chat is selected; shows it in the Main window, then
/// closes the panel, so a window stays open throughout.
fn pop_out(cx: &mut App) {
    show_main_window(cx);
    close_quick_panel(cx);
}

/// Brings the Main window forward, opening it if it isn't open.
fn show_main_window(cx: &mut App) {
    // On macOS a window comes forward only in the active app, and the tray,
    // the hotkey or a second launch reach Concierge while another app is
    // active. The pop-up panels stay out of this: they must not take the
    // app in front away from the user. The Dock icon comes back first, or
    // the menu bar may not come with the activation.
    #[cfg(target_os = "macos")]
    {
        cx.set_activation_policy(gpui::ActivationPolicy::Regular);
        cx.activate(true);
    }
    if let Some(window) = cx.global::<Concierge>().main_window
        && window
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let app = cx.global::<Concierge>().app.clone();
    match gpui::open_window(main_window_options(cx), cx, |window, cx| {
        cx.new(|cx| MainWindow::new(app, window, cx))
    }) {
        Ok((window, view)) => {
            let concierge = cx.global_mut::<Concierge>();
            concierge.main_window = Some(window);
            concierge.main_view = Some(view.downgrade());
        }
        Err(error) => {
            tracing::error!(%error, "couldn't open the Main window");
            #[cfg(target_os = "macos")]
            resident::follow_dock(cx);
        }
    }
}

/// The Main window's least size; the snapshots render at it too.
pub(crate) const MIN_SIZE: (f32, f32) = (760., 520.);

/// The Main window's size, its smallest, and its title.
fn main_window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1180.), px(780.)),
            cx,
        ))),
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        app_id: Some(APP_ID.to_owned()),
        ..platform_window_options()
    }
}

/// The window draws its own title bar and rounded frame, so it looks the
/// same on every desktop, GNOME included, which draws none for us. The frame
/// asks for blur behind its rounded shape itself: GPUI's `Blurred` would
/// blur the whole, square surface on a `KWin` that still offers
/// `org_kde_kwin_blur`.
#[cfg(target_os = "linux")]
fn platform_window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Concierge".into()),
            ..TitleBar::title_bar_options()
        }),
        window_decorations: Some(gpui::WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    }
}

/// AppKit draws the frame, its rounded corners and its shadow, and the
/// traffic lights, which sit in the app's own title bar (ADR 0063). The
/// window is transparent, and `background_blur` asks the window server to
/// blur what shows through the translucent chrome, as a Linux compositor
/// does. The app's title bar moves the window and answers a double click
/// itself, as on Linux.
#[cfg(target_os = "macos")]
fn platform_window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Concierge".into()),
            appears_transparent: true,
            traffic_light_position: Some(main_window::TRAFFIC_LIGHTS),
        }),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    }
}

/// Binds the in-app shortcuts as the user left them, and acts on each.
fn start_shortcuts(cx: &mut App) {
    let file = ShortcutsFile::from_env();
    if file.is_none() {
        tracing::warn!("neither XDG_CONFIG_HOME nor HOME is set; keyboard shortcuts won't be kept");
    }
    shortcuts::start(file, main_window::key_binding, cx);
    automation_view::bind_keys(cx);
    project_view::bind_keys(cx);
    act_on_shortcuts(cx);
}

/// What each in-app shortcut does, and on macOS the menu bar's items that
/// carry the same actions. Quit works from every window; the rest act on
/// the Main window, each once GPUI's dispatch is over.
fn act_on_shortcuts(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| resident::quit(cx));
    cx.on_action(|_: &NewChat, cx| in_main_window(cx, |main, _, cx| main.new_chat(cx)));
    cx.on_action(|_: &OpenSettings, cx| {
        // The menu bar's Settings… reaches the app with no window open, or
        // with the Quick panel in front; it opens Settings in the Main window
        // whatever is open, as a Mac app's does.
        if cfg!(target_os = "macos") && !main_window_active(cx) {
            show_settings(None, cx);
        } else {
            in_main_window(cx, MainWindow::open_settings);
        }
    });
    cx.on_action(|_: &SearchTasks, cx| in_main_window(cx, MainWindow::focus_search));
    cx.on_action(|_: &PreviousTask, cx| {
        in_main_window(cx, |main, _, cx| main.select_adjacent(false, cx));
    });
    cx.on_action(|_: &NextTask, cx| {
        in_main_window(cx, |main, _, cx| main.select_adjacent(true, cx));
    });
    cx.on_action(|_: &PreviousPrompt, cx| {
        in_main_window(cx, |main, window, cx| {
            main.jump_prompt(Step::Previous, window, cx);
        });
    });
    cx.on_action(|_: &NextPrompt, cx| {
        in_main_window(cx, |main, window, cx| {
            main.jump_prompt(Step::Next, window, cx);
        });
    });
    cx.on_action(|_: &ToggleSidebar, cx| {
        in_main_window(cx, |main, _, cx| main.toggle_sidebar(cx));
    });
    cx.on_action(|_: &ToggleOutputs, cx| {
        in_main_window(cx, |main, _, cx| main.toggle_outputs(cx));
    });
}

/// Brings the Main window forward with Settings open, on `section` when one
/// is given.
fn show_settings(section: Option<SettingsSection>, cx: &mut App) {
    show_main_window(cx);
    let app = cx.global::<Concierge>().app.clone();
    app.update(cx, |app, cx| match section {
        Some(section) => app.show_settings_section(section, cx),
        None => app.open_settings(cx),
    });
}

/// Check for Updates, from the menu bar or the tray: brings the Main window
/// forward, where the result shows as a toast, and asks the daemon for a
/// check. When none can start (automatic updates off, a copy that doesn't
/// update itself, no daemon, a check or download under way), it opens
/// Settings' General instead, whose Updates row says why.
fn check_for_updates(cx: &mut App) {
    show_main_window(cx);
    let controls = cx.global::<Concierge>().app.read(cx).updates().cloned();
    match controls.filter(|controls| controls.read(cx).model().can_check()) {
        Some(controls) => controls.update(cx, crate::state::app::updates::LocalUpdates::check),
        None => show_settings(Some(SettingsSection::General), cx),
    }
}

/// The Main window is the window the user is in.
fn main_window_active(cx: &App) -> bool {
    let main = cx.global::<Concierge>().main_window;
    main.is_some() && cx.active_window() == main
}

/// Runs `act` on the Main window while it is the window the user is in, so
/// its shortcuts do nothing over the Quick panel.
///
/// It runs once the key's dispatch is over: GPUI holds the window while it
/// dispatches, and `act` may need it, as focusing the search box does.
fn in_main_window(
    cx: &mut App,
    act: impl FnOnce(&mut MainWindow, &mut Window, &mut Context<'_, MainWindow>) + 'static,
) {
    let concierge = cx.global::<Concierge>();
    let (Some(window), Some(view)) = (concierge.main_window, concierge.main_view.clone()) else {
        return;
    };
    if cx.active_window() != Some(window) {
        return;
    }
    cx.defer(move |cx| {
        // Either is gone only when the window closed.
        let _gone = window.update(cx, |_, window, cx| {
            view.update(cx, |main, cx| act(main, window, cx))
        });
    });
}

/// The command line, with the Share `concierge share` wrote on stdin when
/// it passed `--json`. An error says why the launch can't go ahead.
fn read_launch() -> Result<Launch, String> {
    // Without a working directory a relative path stays relative, and a
    // Share takes no relative path.
    let cwd = env::current_dir().unwrap_or_default();
    let launch = Launch::parse(env::args_os().skip(1), &cwd);
    let launch = if launch.json {
        let request = read_stdin_share()?;
        launch.with_stdin_share(request)
    } else {
        launch
    };
    match launch.refusal() {
        Some(refusal) => Err(refusal),
        None => Ok(launch),
    }
}

/// The Share on stdin, as `concierge share` writes it.
fn read_stdin_share() -> Result<ShareRequest, String> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Err("--json reads the Share from stdin, which is a terminal".to_owned());
    }
    launch::json_share(&read_share_json(stdin.lock())?)
}

/// The JSON `reader` holds, up to [`MAX_STDIN_SHARE`] bytes.
fn read_share_json(reader: impl Read) -> Result<serde_json::Value, String> {
    let mut bytes = Vec::new();
    // One byte over the cap tells a Share that is too large from one that
    // isn't JSON.
    reader
        .take(MAX_STDIN_SHARE + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("couldn't read the Share on stdin: {error}"))?;
    if !u64::try_from(bytes.len()).is_ok_and(|read| read <= MAX_STDIN_SHARE) {
        return Err(format!(
            "the Share on stdin is larger than {} MiB",
            MAX_STDIN_SHARE / (1024 * 1024)
        ));
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("the Share on stdin isn't JSON: {error}"))
}

/// What a launch that shares, or asks for the selection, has the app do
/// at start.
fn launch_share(launch: &Launch) -> Option<UiCommand> {
    match &launch.share {
        Some(request) => Some(UiCommand::Share(Box::new(request.clone()))),
        None => launch.share_selection.then_some(UiCommand::ShareSelection),
    }
}

/// Points stdout and stderr at `/dev/null`: an app `concierge share`
/// started outlives the pipes it was given, and a write to one of those
/// would fail, or kill a program the app starts that inherits it.
fn let_go_of_stdio() {
    let null = match std::fs::OpenOptions::new().write(true).open("/dev/null") {
        Ok(null) => null,
        Err(error) => {
            tracing::warn!(%error, "couldn't open /dev/null for the app's output");
            return;
        }
    };
    if let Err(error) =
        rustix::stdio::dup2_stdout(&null).and_then(|()| rustix::stdio::dup2_stderr(&null))
    {
        tracing::warn!(%error, "couldn't let go of `concierge share`'s pipes");
    }
}

/// Tells `concierge share` what became of its Share, for `--json`: one
/// line on stdout.
fn announce(json: bool, what: &str) {
    if !json {
        return;
    }
    let mut stdout = io::stdout().lock();
    if let Err(error) = writeln!(stdout, "{what}").and_then(|()| stdout.flush()) {
        tracing::warn!(%error, "couldn't tell `concierge share` what became of its Share");
    }
}

/// Writes `--help`'s or `--version`'s text to `out`.
fn print_text(out: &mut impl io::Write, text: &str) -> ExitCode {
    match writeln!(out, "{text}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "couldn't print to stdout");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Read};

    use super::{MAX_STDIN_SHARE, install_notice, read_share_json};

    #[test]
    fn a_failed_install_is_told_in_the_language_on_screen() {
        ensemblr_lang::set(ensemblr_lang::Language::German);
        let notice = install_notice("Read-only file system (os error 30)");
        ensemblr_lang::set(ensemblr_lang::Language::English);

        assert!(
            notice.starts_with("Concierge konnte sich nicht"),
            "{notice}"
        );
        assert!(notice.contains("--install"), "{notice}");
        assert!(
            notice.contains("Read-only file system (os error 30)"),
            "{notice}"
        );
    }

    #[test]
    fn a_share_on_stdin_over_the_cap_is_called_too_large() {
        let over = io::repeat(b' ').take(MAX_STDIN_SHARE + 1);
        assert_eq!(
            read_share_json(over),
            Err("the Share on stdin is larger than 4 MiB".to_owned())
        );
    }

    #[test]
    fn a_share_on_stdin_at_the_cap_is_parsed() {
        let padding = usize::try_from(MAX_STDIN_SHARE).unwrap() - 2;
        let at_cap = format!("{{}}{}", " ".repeat(padding));
        assert_eq!(
            read_share_json(at_cap.as_bytes()),
            Ok(serde_json::json!({}))
        );
    }
}
