//! The handlers of the palette, the setup checks, the diagnostics bundle,
//! `config.json`, Open in and new Projects (phase 15, Builder B):
//! `ShowPalette`, `RecheckSetup`, `CopyDiagnosticsBundle`,
//! `OpenConfigFile`, `OpenInPrimary`, `OpenInMenu`, `OpenInTarget`,
//! `CopyWorkspacePath`, `OpenHostedProject` and `QuickStartProject`. Each
//! is attached only where `availability` calls it live.

use ensemblr_client::ClientError;
use ensemblr_client::settings::{AppFacts, display_server};
use ensemblr_core::WorkspaceId;
use ensemblr_ui::title_bar::Chrome;
use gpui::{Action, App, ClipboardItem, Div, Entity, Window};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{Sizable as _, WindowExt as _};

use super::{
    CopyDiagnosticsBundle, CopyWorkspacePath, OpenConfigFile, OpenHostedProject, OpenInMenu,
    OpenInPrimary, OpenInTarget, QuickStartProject, RecheckSetup, SettingsCommand, ShowPalette, id,
};
use crate::command::handlers::on;
use crate::command::{Ctx, ShowMainWindow};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::strings::{failures, setup as words};
use crate::ui::{open_in, palette, projects};

/// Returns `root` with B's Window- and Workspace-scope handlers: those live
/// in `ctx`, acting on `app`, the palette over `layout`. Every target of the
/// Open in menu shares one action and one handler.
pub(super) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let (palette_app, palette_layout) = (app.clone(), layout.clone());
    let root = on(
        root,
        id(SettingsCommand::ShowPalette),
        ctx,
        move |_: &ShowPalette, window, cx| palette::open(&palette_app, &palette_layout, window, cx),
    );
    let root = on(
        root,
        id(SettingsCommand::RecheckSetup),
        ctx,
        |_: &RecheckSetup, _, cx| {
            if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
                setup.update(cx, |setup, cx| setup.recheck(None, cx));
            }
        },
    );
    let bundle = app.clone();
    let root = on(
        root,
        id(SettingsCommand::CopyDiagnosticsBundle),
        ctx,
        move |_: &CopyDiagnosticsBundle, window, cx| copy_bundle(&bundle, window, cx),
    );
    let config = app.clone();
    let root = on(
        root,
        id(SettingsCommand::OpenConfigFile),
        ctx,
        move |_: &OpenConfigFile, window, cx| open_config(&config, window, cx),
    );
    let target = ctx.selected;
    let root = on_selected::<OpenInPrimary>(root, ctx, SettingsCommand::OpenInPrimary, app);
    let root = on_selected::<OpenInMenu>(root, ctx, SettingsCommand::OpenInMenu, app);
    let picked = app.clone();
    let root = on(
        root,
        id(SettingsCommand::OpenInTarget(0)),
        ctx,
        move |action: &OpenInTarget, window, cx| {
            if let Some(workspace) = target {
                run(
                    SettingsCommand::OpenInTarget(action.index),
                    &picked,
                    workspace,
                    window,
                    cx,
                );
            }
        },
    );
    on_selected::<CopyWorkspacePath>(root, ctx, SettingsCommand::CopyWorkspacePath, app)
}

/// Returns `root` with `command`, whose action is `A`, run through `app` on
/// the Workspace `ctx` has selected, where it is live there.
fn on_selected<A: Action>(
    root: Div,
    ctx: &Ctx,
    command: SettingsCommand,
    app: &Entity<AppState>,
) -> Div {
    let (app, target) = (app.clone(), ctx.selected);
    on(root, id(command), ctx, move |_: &A, window, cx| {
        if let Some(workspace) = target {
            run(command, &app, workspace, window, cx);
        }
    })
}

/// Registers B's App-scope handlers, each run in `cx.defer`, and binds the
/// Open in menu's number keys.
pub(super) fn app_actions(app: &Entity<AppState>, cx: &mut App) {
    let hosted = app.clone();
    cx.on_action(move |_: &OpenHostedProject, cx| {
        let app = hosted.clone();
        cx.defer(move |cx| {
            in_window(cx, move |window, cx| {
                projects::show_open_project(&app, window, cx);
            });
        });
    });
    let quick = app.clone();
    cx.on_action(move |_: &QuickStartProject, cx| {
        let app = quick.clone();
        cx.defer(move |cx| {
            in_window(cx, move |window, cx| {
                projects::show_quick_start(&app, window, cx);
            });
        });
    });
    open_in::bind_keys(cx);
}

/// Runs `open` in the window in front, bringing the Main window up first
/// when none is.
fn in_window(cx: &mut App, open: impl FnOnce(&mut Window, &mut App) + 'static) {
    if let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) {
        let _closed = window.update(cx, |_, window, cx| open(window, cx));
        return;
    }
    cx.dispatch_action(&ShowMainWindow);
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) {
            let _closed = window.update(cx, |_, window, cx| open(window, cx));
        }
    });
}

/// Runs `command` on `workspace`, from its menu: Open in, Copy Path.
pub(super) fn run(
    command: SettingsCommand,
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(state) = Prefs::get(cx).map(|prefs| prefs.open_in.clone()) else {
        return;
    };
    match command {
        SettingsCommand::OpenInPrimary => {
            open_in::launch(&state, workspace, None, None, window, cx);
        }
        SettingsCommand::OpenInTarget(index) => {
            open_in::launch(
                &state,
                workspace,
                None,
                Some(usize::from(index)),
                window,
                cx,
            );
        }
        SettingsCommand::OpenInMenu => open_in::show_menu(app, &state, workspace, window, cx),
        SettingsCommand::CopyWorkspacePath => open_in::copy_path(app, workspace, window, cx),
        _ => {}
    }
}

/// What the app says of itself in the bundle, from `window` and `cx`: no
/// names, no paths. Returns the facts.
fn facts(window: &Window, cx: &App) -> AppFacts {
    let chrome = match Chrome::of(window) {
        Chrome::Linux {
            decorated: true, ..
        } => "linux-csd",
        Chrome::Linux {
            decorated: false, ..
        } => "linux-ssd",
        Chrome::Mac { .. } => "mac",
    };
    let size = window.viewport_size();
    let scale = window.scale_factor();
    AppFacts {
        version: concat!("ensemblr-app ", env!("CARGO_PKG_VERSION")).to_owned(),
        display: display_server(),
        chrome: chrome.to_owned(),
        scale_percent: u16::try_from(whole(scale * 100.)).unwrap_or(u16::MAX),
        window_width: whole(size.width.as_f32() * scale),
        window_height: whole(size.height.as_f32() * scale),
        reduce_motion: cx.reduce_motion(),
        increase_contrast: ensemblr_ui::theme::contrast(cx)
            == ensemblr_ui::theme::Contrast::Increased,
        palette: match ensemblr_ui::theme::palette(cx) {
            ensemblr_ui::theme::Palette::Default => "default",
            ensemblr_ui::theme::Palette::ProtanDeutan => "protan-deutan",
            ensemblr_ui::theme::Palette::Tritan => "tritan",
        }
        .to_owned(),
    }
}

/// `value` rounded to a whole count; 0 for what isn't one.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a window's size and scale, clamped to u32's range first"
)]
fn whole(value: f32) -> u32 {
    if value.is_finite() {
        value.round().clamp(0., 4_294_967_040.) as u32
    } else {
        0
    }
}

/// Builds `app`'s diagnostics bundle from what `window` says, copies it, and
/// says in `window` where this Machine's daemon saved it. Nothing while not
/// connected; a failure is said instead.
fn copy_bundle(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let Some((client, io)) = crate::state::trackers::connected(app, cx) else {
        return;
    };
    let facts = facts(window, cx);
    let built = io.run(async move { client.diagnostics_bundle(facts).await });
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let answer = built.await.unwrap_or(Err(ClientError::Disconnected));
        let _closed = handle.update(cx, |_, window, cx| match answer {
            Ok(bundle) => {
                let saved = bundle.saved;
                cx.write_to_clipboard(ClipboardItem::new_string(bundle.text));
                window.push_notification(bundle_notification(saved), cx);
            }
            Err(error) => window.push_notification(Notification::error(failures::of(&error)), cx),
        });
    })
    .detach();
}

/// Returns the message that says the diagnostics bundle was copied and
/// `saved` there, with a button that shows the file in its folder.
pub(crate) fn bundle_notification(saved: std::path::PathBuf) -> Notification {
    let said = words::bundle_copied(&saved);
    Notification::info(said).action(move |_, _, _| {
        let saved = saved.clone();
        Button::new("show-bundle")
            .ghost()
            .xsmall()
            .label(words::SHOW_IN_FOLDER)
            .on_click(move |_, _, cx| cx.reveal_path(&saved))
    })
}

/// Opens `config.json` in the system's editor: `app`'s daemon says where it
/// is, and a failure is said in `window`. Nothing while not connected.
fn open_config(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let Some((client, io)) = crate::state::trackers::connected(app, cx) else {
        return;
    };
    let asked = io.run(async move { client.status().await });
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        let _closed = handle.update(cx, |_, window, cx| match answer {
            Ok(status) => cx.open_with_system(&status.places.config_file()),
            Err(error) => window.push_notification(Notification::error(failures::of(&error)), cx),
        });
    })
    .detach();
}
