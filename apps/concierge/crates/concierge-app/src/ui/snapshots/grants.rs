//! The snapshots of Computer use's consent prompt and overlay, and of the Access level and Grant menus.

use crate::model::grants::{
    GrantStatuses, access_change_note, access_items, bar_by_harness, grant_change_note,
    grant_items, hold_back_grants, hold_back_levels,
};
use crate::state::app::ListFeed;
use crate::state::computer_use::{ComputerUseHost, HostFeed};
use crate::ui::access::{SUBMENU_WIDTH, access_menu, grant_menu, preview};
use crate::ui::computer_use::{
    ComputerUseOverlay, ConsentPrompt, OVERLAY_HEIGHT, OVERLAY_WIDTH, PROMPT_HEIGHT, PROMPT_WIDTH,
};
use concierge_client::{
    ComputerUseState, ConsentRequest, GrantAvailability, GrantStatus, OverlayInfo, TaskListEvent,
};
use concierge_core::{AccessLevel, Grant, Harness};
use gpui::{
    AppContext as _, Context, Entity, HeadlessAppContext, IntoElement, Pixels, Render, Window, px,
    size,
};
use gpui_component::menu::PopupMenu;
use gpui_component::{Theme, ThemeMode};
use std::fs;
use std::path::Path;

use super::{headless_app, open_root, task_id, tasks};

/// A Task title long enough to wrap in the consent prompt.
const LONG_TITLE: &str = "Sort the March invoices, match each to its receipt, and draft the \
    letter to the accountant about the ones that are missing";

/// What a Computer use window shows.
#[derive(Clone, Copy)]
enum ComputerUse {
    /// The consent prompt for "Plan the Lisbon trip".
    Consent,
    /// The prompt for a Task with a long title, after Computer use failed to
    /// start with an error longer than the display.
    ConsentTooLong,
    /// The overlay while that Task uses the computer.
    Overlay,
}

/// Writes the consent prompt of `host`'s question `c1` to `path`, as tall as
/// the app makes it. A headless window doesn't lay out again when the prompt
/// resizes it, so the prompt first fits itself in a window of the size the app
/// opens, then opens again at the height it chose.
pub(super) fn save_consent(
    cx: &mut HeadlessAppContext,
    host: &Entity<ComputerUseHost>,
    path: &Path,
) {
    let mut open = |height: Pixels| {
        let asked = host.clone();
        let opened = open_root(cx, size(px(PROMPT_WIDTH), height), move |_, cx| {
            cx.new(|cx| ConsentPrompt::new(asked, task_id(2), "c1".to_owned(), cx))
        });
        cx.run_until_parked();
        opened
    };
    let (first, _) = open(px(PROMPT_HEIGHT));
    let height = cx.update(|cx| first.read(cx).fitted_height());
    let asked = host.clone();
    let (_, window) = open_root(cx, size(px(PROMPT_WIDTH), height), move |_, cx| {
        cx.new(|cx| ConsentPrompt::new(asked, task_id(2), "c1".to_owned(), cx))
    });
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    super::save(&image, path);
}

/// Writes `scene`'s Computer use window in `mode`'s theme to `path`.
fn render_computer_use(scene: ComputerUse, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let host = cx.update(|cx| cx.new(|cx| ComputerUseHost::new(app.clone(), cx)));
    cx.update(|cx| {
        host.update(cx, |host, cx| {
            host.receive(
                HostFeed::Registered(ComputerUseState {
                    consents: vec![ConsentRequest {
                        task: task_id(2),
                        request: "c1".to_owned(),
                    }],
                    overlays: vec![OverlayInfo {
                        task: task_id(2),
                        kill_switch: Some(
                            if cfg!(target_os = "macos") {
                                "Control-Option-Shift-Escape"
                            } else {
                                "Ctrl+Alt+Shift+Esc"
                            }
                            .to_owned(),
                        ),
                    }],
                }),
                cx,
            );
        });
    });
    if matches!(scene, ComputerUse::ConsentTooLong) {
        cx.update(|cx| {
            let mut listed = tasks();
            for task in &mut listed {
                task.title = Some(LONG_TITLE.to_owned());
            }
            app.update(cx, |app, cx| {
                app.receive(ListFeed::Event(TaskListEvent::Resubscribed(listed)), cx);
            });
            let reason = "The compositor refused the screen capture session. ".repeat(60);
            host.update(cx, |host, cx| host.show_failure(task_id(2), &reason, cx));
        });
    }
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let window: gpui::AnyWindowHandle = match scene {
        ComputerUse::Consent | ComputerUse::ConsentTooLong => {
            save_consent(&mut cx, &host, path);
            return;
        }
        ComputerUse::Overlay => {
            open_root(
                &mut cx,
                size(px(OVERLAY_WIDTH), px(OVERLAY_HEIGHT)),
                |_, cx| cx.new(|cx| ComputerUseOverlay::new(host.clone(), task_id(2), cx)),
            )
            .1
        }
    };
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    super::save(&image, path);
}

/// The Access level and Grant menus as they drop down for a Task at Home
/// access holding Browser control: Computer use is greyed out with why.
struct Pickers {
    access: Entity<PopupMenu>,
    grants: Entity<PopupMenu>,
}

impl Render for Pickers {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        preview(self.access.clone(), self.grants.clone(), cx)
    }
}

/// How tall the menus' window is for the language on screen: the guide's
/// pictures are English, and longer words need more lines.
fn pickers_height() -> f32 {
    match ensemblr_lang::current() {
        ensemblr_lang::Language::English => 420.,
        _ => 500.,
    }
}

/// Screenshots both menus into `path`, in the theme `mode` picks.
/// `during_session`: as they show while Claude uses the computer. A
/// `harness` other than Claude Code shows them for a Task that holds no
/// Grant, before the daemon has said which ones work here.
fn render_pickers(mode: ThemeMode, during_session: bool, harness: Harness, path: &Path) {
    let (mut cx, _app, _runtime) = headless_app();
    let (held, statuses) = match harness {
        Harness::ClaudeCode => (
            vec![Grant::BrowserControl],
            GrantStatuses::new(
                Grant::ALL
                    .into_iter()
                    .map(|grant| GrantStatus {
                        grant,
                        availability: GrantAvailability::Available,
                    })
                    .collect(),
            ),
        ),
        Harness::Codex | Harness::Pi | Harness::Muse => (Vec::new(), GrantStatuses::default()),
    };
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let window = cx
        .open_window(size(px(780.), px(pickers_height())), |window, cx| {
            let access = PopupMenu::build(window, cx, |menu, window, cx| {
                let items = access_items(AccessLevel::HomeAccess, &held);
                access_menu(
                    menu,
                    SUBMENU_WIDTH,
                    if during_session {
                        hold_back_levels(items)
                    } else {
                        items
                    },
                    Some(access_change_note(harness).into()),
                    false,
                    |_, _| {},
                    window,
                    cx,
                )
            });
            let grants = PopupMenu::build(window, cx, |menu, window, cx| {
                let items = grant_items(AccessLevel::HomeAccess, &held, &statuses, harness);
                grant_menu(
                    menu,
                    SUBMENU_WIDTH,
                    bar_by_harness(
                        if during_session {
                            hold_back_grants(items)
                        } else {
                            items
                        },
                        harness,
                    ),
                    Some(grant_change_note(harness).into()),
                    |_| false,
                    |_, _, _| {},
                    window,
                    cx,
                )
            });
            let view = cx.new(|_| Pickers { access, grants });
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    super::save(&image, path);
}

/// Renders into the snapshot directory, light and dark: the Access level and
/// Grant pickers on Claude Code, during a Computer use session and on Codex,
/// then the Computer use question, the question with an error too long for it
/// and the overlay.
///
/// # Panics
///
/// When the directory can't be made or a scene can't be drawn.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_grants_and_computer_use() {
    let directory = super::directory();
    fs::create_dir_all(&directory).unwrap();
    for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        for (during_session, harness, name) in [
            (false, Harness::ClaudeCode, "grant-pickers"),
            (true, Harness::ClaudeCode, "grant-pickers-session"),
            (false, Harness::Codex, "grant-pickers-codex"),
        ] {
            let path = directory.join(format!("{name}-{suffix}.png"));
            render_pickers(mode, during_session, harness, &path);
        }
        for (scene, name) in [
            (ComputerUse::Consent, "computer-use-consent"),
            (ComputerUse::ConsentTooLong, "computer-use-consent-too-long"),
            (ComputerUse::Overlay, "computer-use-overlay"),
        ] {
            render_computer_use(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
