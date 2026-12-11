//! The handlers of the palette, the setup checks, the diagnostics bundle,
//! `config.json`, Open in and new Projects (phase 15, Builder B):
//! `ShowPalette`, `RecheckSetup`, `CopyDiagnosticsBundle`,
//! `OpenConfigFile`, `OpenInPrimary`, `OpenInMenu`, `OpenInTarget`,
//! `CopyWorkspacePath`, `OpenGithubProject`, `OpenGitlabProject` and `QuickStartProject`. Each
//! is attached only where `availability` calls it live.

use ensemblr_client::settings::AppFacts;
use ensemblr_client::{Client, ClientError};
use ensemblr_core::WorkspaceId;
use ensemblr_ui::title_bar::Chrome;
use gpui::{App, ClipboardItem, Div, Entity, Window};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{Sizable as _, WindowExt as _};

use super::{
    CopyDiagnosticsBundle, CopyWorkspacePath, OpenConfigFile, OpenGithubProject, OpenGitlabProject,
    OpenInMenu, OpenInPrimary, OpenInTarget, QuickStartProject, RecheckSetup, SettingsCommand,
    ShowPalette, id,
};
use crate::command::handlers::on;
use crate::command::{Ctx, ShowMainWindow};
use crate::runtime::Io;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::strings::{failures, setup as words};
use crate::ui::{open_in, palette, projects};

/// `root` with B's Window- and Workspace-scope handlers.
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
    let primary = app.clone();
    let root = on(
        root,
        id(SettingsCommand::OpenInPrimary),
        ctx,
        move |_: &OpenInPrimary, window, cx| {
            if let Some(workspace) = target {
                run(
                    SettingsCommand::OpenInPrimary,
                    &primary,
                    workspace,
                    window,
                    cx,
                );
            }
        },
    );
    let menu = app.clone();
    let root = on(
        root,
        id(SettingsCommand::OpenInMenu),
        ctx,
        move |_: &OpenInMenu, window, cx| {
            if let Some(workspace) = target {
                run(SettingsCommand::OpenInMenu, &menu, workspace, window, cx);
            }
        },
    );
    // Every target of the menu shares one action and one handler.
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
    let copy = app.clone();
    on(
        root,
        id(SettingsCommand::CopyWorkspacePath),
        ctx,
        move |_: &CopyWorkspacePath, window, cx| {
            if let Some(workspace) = target {
                run(
                    SettingsCommand::CopyWorkspacePath,
                    &copy,
                    workspace,
                    window,
                    cx,
                );
            }
        },
    )
}

/// Registers B's App-scope handlers, each run in `cx.defer`, and binds the
/// Open in menu's number keys.
pub(super) fn app_actions(app: &Entity<AppState>, cx: &mut App) {
    let github = app.clone();
    cx.on_action(move |_: &OpenGithubProject, cx| {
        let app = github.clone();
        cx.defer(move |cx| {
            in_window(cx, move |window, cx| {
                projects::open_github(&app, window, cx);
            });
        });
    });
    let gitlab = app.clone();
    cx.on_action(move |_: &OpenGitlabProject, cx| {
        let app = gitlab.clone();
        cx.defer(move |cx| {
            in_window(cx, move |window, cx| {
                projects::open_gitlab(&app, window, cx);
            });
        });
    });
    let quick = app.clone();
    cx.on_action(move |_: &QuickStartProject, cx| {
        let app = quick.clone();
        cx.defer(move |cx| {
            in_window(cx, move |window, cx| {
                projects::quick_start(&app, window, cx);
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

/// The client and the runtime, while connected.
fn connected(app: &Entity<AppState>, cx: &App) -> Option<(Client, Io)> {
    let app = app.read(cx);
    Some((app.client()?.clone(), app.io()?.clone()))
}

/// What the app says of itself in the bundle: no names, no paths.
fn facts(window: &Window, cx: &App) -> AppFacts {
    let display = if cfg!(target_os = "macos") {
        Some("macos")
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        Some("wayland")
    } else if std::env::var_os("DISPLAY").is_some() {
        Some("x11")
    } else {
        None
    };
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
        display: display.map(str::to_owned),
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

/// Builds and saves the bundle, copies it, and says where it went.
fn copy_bundle(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let Some((client, io)) = connected(app, cx) else {
        return;
    };
    let facts = facts(window, cx);
    // Another Machine's daemon saves the bundle on its own disk, where this
    // one's file manager can't show it: the text is kept here instead.
    let remote = client.socket().is_none();
    let built = io.run(async move { client.diagnostics_bundle(facts).await });
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let answer = built.await.unwrap_or(Err(ClientError::Disconnected));
        let _closed = handle.update(cx, |_, window, cx| match answer {
            Ok(bundle) => {
                let saved = if remote {
                    keep_here(&bundle.text).unwrap_or(bundle.saved)
                } else {
                    bundle.saved
                };
                cx.write_to_clipboard(ClipboardItem::new_string(bundle.text));
                let said = words::bundle_copied(&saved);
                window.push_notification(
                    Notification::info(said).action(move |_, _, _| {
                        let saved = saved.clone();
                        Button::new("show-bundle")
                            .ghost()
                            .xsmall()
                            .label(words::SHOW_IN_FOLDER)
                            .on_click(move |_, _, cx| cx.reveal_path(&saved))
                    }),
                    cx,
                );
            }
            Err(error) => window.push_notification(Notification::error(failures::of(&error)), cx),
        });
    })
    .detach();
}

/// Writes the bundle's `text` to a new file only this user can read, in the
/// temporary folder of this Machine; where it went.
fn keep_here(text: &str) -> Option<std::path::PathBuf> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let path = std::env::temp_dir().join(format!("ensemblr-diagnostics-{nanos}.txt"));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .ok()?;
    file.write_all(text.as_bytes()).ok()?;
    Some(path)
}

/// Opens `config.json` in the system's editor: the daemon says where it is.
fn open_config(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let Some((client, io)) = connected(app, cx) else {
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

#[cfg(test)]
mod keep_tests {
    #[test]
    fn a_bundle_from_another_machine_is_kept_here_for_its_user_alone() {
        use std::os::unix::fs::PermissionsExt as _;
        let path = super::keep_here("bundle text").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "bundle text");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        std::fs::remove_file(path).unwrap();
    }
}
