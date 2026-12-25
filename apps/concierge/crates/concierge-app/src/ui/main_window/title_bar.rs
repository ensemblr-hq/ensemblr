//! The Main window's own title bar: the button that shows or hides the
//! sidebar, where the user is, the window's controls, and the close button
//! that asks first while the editor holds unsaved edits.
//!
//! The app draws it rather than gpui-component's `TitleBar`, whose square,
//! full-height controls run into the frame's rounded corner. It moves the
//! window like that one: a press starts a move once the pointer moves, so a
//! double click can still maximize.
//!
//! On macOS the window's controls are the system's traffic lights, which
//! AppKit draws inside this bar at [`TRAFFIC_LIGHTS`] (ADR 0063). The bar
//! leaves them room, except in full screen, where AppKit hides them, and
//! draws no controls of its own; a double click does what the system
//! setting says: zoom, minimize, or nothing.

// The band's geometry, shared with Ensemblr (ADR 0119).
use ensemblr_ui::icon_size::Row as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
#[cfg(target_os = "macos")]
pub(crate) use ensemblr_ui::title_bar::TRAFFIC_LIGHTS;
use ensemblr_ui::title_bar::TitleBar as SnapshotTitleBar;
use ensemblr_ui::title_bar::{Chrome, HEIGHT};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Decorations, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};

use super::{MainWindow, ToggleSidebar};
use crate::model::selection::Switch;
use crate::model::tasks;
use crate::state::app::AppState;
use crate::ui::keyboard::{Reach as _, Reachable};
use crate::ui::parts::{SIDEBAR_GLYPH, brand_mark, no_text_selection};
use crate::ui::task_view::task_status_mark;
use crate::words::tr;

/// A control's glyph, on `ensemblr_ui::icon_size`'s steps.
#[derive(Clone, Copy)]
enum Glyph {
    /// A mark's.
    Mark,
    /// A row's, the title bar's.
    Row,
}

/// How big a control draws: its side, and its glyph.
type Scale = (f32, Glyph);

/// The window controls'.
const WINDOW_CONTROL: Scale = (28., Glyph::Mark);

/// The sidebar's button's: Ensemblr's title band buttons', so the two
/// apps' bands read alike.
const BAND_BUTTON: Scale = (30., Glyph::Row);

/// The brand's side in the bar: Ensemblr's mark's in its band.
const MARK: f32 = 18.;

/// Whether the snapshot runner is rendering: the only time a window may
/// draw the placeholders. A real window of a build with `ui-snapshots` on
/// never sets it, so it keeps AppKit's lights and the drag and double-click
/// handlers.
#[cfg(feature = "ui-snapshots")]
static SNAPSHOT_RUN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Marks this process as the snapshot runner, so its windows draw the
/// placeholders. Only the runner's entry point calls it.
#[cfg(feature = "ui-snapshots")]
pub(crate) fn begin_snapshot_run() {
    SNAPSHOT_RUN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// What a snapshot of a real Mac window draws in place of AppKit's traffic
/// lights: Ensemblr's dashed placeholders, through the shared band. The
/// real app never compiles this in, and Linux chrome has no lights to
/// stand in for.
///
/// # Parameters
/// - `chrome`: the chrome the window really has.
///
/// # Returns
/// The same Mac chrome with placeholders on while the snapshot runner is
/// rendering, or `None` for Linux chrome and for any window it didn't create.
#[cfg(feature = "ui-snapshots")]
fn mac_snapshot_chrome(chrome: Chrome) -> Option<Chrome> {
    placeholder_chrome(
        chrome,
        SNAPSHOT_RUN.load(std::sync::atomic::Ordering::Relaxed),
    )
}

/// [`mac_snapshot_chrome`] for a given state of the runner.
///
/// # Parameters
/// - `chrome`: the chrome the window really has.
/// - `snapshot_run`: whether the snapshot runner is rendering.
///
/// # Returns
/// The same Mac chrome with placeholders on when `snapshot_run`, or `None`.
#[cfg(feature = "ui-snapshots")]
fn placeholder_chrome(chrome: Chrome, snapshot_run: bool) -> Option<Chrome> {
    match chrome {
        Chrome::Mac { full_screen, .. } if snapshot_run => Some(Chrome::Mac {
            full_screen,
            placeholders: true,
        }),
        _ => None,
    }
}

/// Without `ui-snapshots` no window draws placeholders: AppKit draws the
/// real lights.
///
/// # Parameters
/// - `_chrome`: the chrome the window really has, unused.
///
/// # Returns
/// Always `None`.
#[cfg(not(feature = "ui-snapshots"))]
fn mac_snapshot_chrome(_chrome: Chrome) -> Option<Chrome> {
    None
}

impl MainWindow {
    /// The title bar: the sidebar's button, the brand, then the open
    /// Automation or the open Task's Project and title, then the window's
    /// controls. A snapshot's chrome, or a snapshot run's Mac window, draws
    /// the shared band instead. The bar moves the window on a press once the
    /// pointer moves: a move hands the press's release to the compositor, so
    /// a text selection the press started would never end.
    ///
    /// # Parameters
    /// - `window`: the window, for its chrome and decorations.
    /// - `cx`: the view's context.
    ///
    /// # Returns
    /// The bar.
    pub(super) fn title_bar(&self, window: &Window, cx: &Context<'_, Self>) -> AnyElement {
        if let Some(chrome) = self
            .snapshot_chrome
            .or_else(|| mac_snapshot_chrome(Chrome::of(window)))
        {
            return SnapshotTitleBar::new(chrome)
                .leading(self.sidebar_toggle(cx))
                .center(self.breadcrumb(cx))
                .into_any_element();
        }
        let decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        no_text_selection(h_flex().id("title-bar"))
            .pl(px(Chrome::of(window).leading_reserve()))
            .h(px(HEIGHT))
            .flex_none()
            .gap_2()
            .pr_2()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.moving_window = true),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.moving_window = false),
            )
            .on_mouse_down_out(cx.listener(|this, _, _, _| this.moving_window = false))
            .on_mouse_move(cx.listener(|this, _, window, _| {
                if this.moving_window {
                    this.moving_window = false;
                    window.start_window_move();
                }
            }))
            .on_click(|event, window, _| {
                if event.click_count() == 2 {
                    double_click(window);
                }
            })
            .when(decorated, |bar| {
                bar.on_mouse_down(MouseButton::Right, |event, window, _| {
                    window.show_window_menu(event.position);
                })
            })
            .child(self.sidebar_toggle(cx))
            .child(self.breadcrumb(cx))
            .when(decorated, |bar| bar.child(self.window_controls(window, cx)))
            .into_any_element()
    }

    /// The button that shows the sidebar, or hides it.
    fn sidebar_toggle(&self, cx: &App) -> impl IntoElement {
        let app = self.app.clone();
        let tooltip = if app.read(cx).sidebar_shown() {
            tr("main-window-title-hide-sidebar")
        } else {
            tr("main-window-title-show-sidebar")
        };
        control(
            "toggle-sidebar",
            SIDEBAR_GLYPH,
            false,
            BAND_BUTTON,
            move |_, cx| app.update(cx, AppState::toggle_sidebar),
            cx,
        )
        .tip_with_action(tooltip, &ToggleSidebar)
    }

    /// The brand, then where the user is: the current place reads in the
    /// text's own colour, the way there stays muted.
    ///
    /// # Parameters
    /// - `cx`: the view's context.
    ///
    /// # Returns
    /// The breadcrumb.
    fn breadcrumb(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let title = self
            .task
            .as_ref()
            .and_then(|view| view.read(cx).model().read(cx).info().cloned());
        let project = title
            .as_ref()
            .and_then(|task| task.project)
            .and_then(|id| self.app.read(cx).projects().get(id))
            .map(|project| project.name.clone());
        let automation = self.automation.as_ref().map(|(_, view)| {
            let draft = view
                .read(cx)
                .model()
                .read(cx)
                .draft()
                .name
                .trim()
                .to_owned();
            if draft.is_empty() {
                tr("main-window-new-automation").to_owned()
            } else {
                draft
            }
        });
        let current = |crumb: gpui::Div| {
            crumb
                .text_color(cx.theme().foreground)
                .font_weight(FontWeight::MEDIUM)
        };
        let crumb = |text: String| {
            h_flex()
                .gap_2()
                .min_w_0()
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground.opacity(0.5))
                        .child("/"),
                )
                .child(div().truncate().child(text))
        };
        h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .text_body()
            .child(brand_mark(px(MARK)))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Concierge"),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .gap_2()
                    .text_color(cx.theme().muted_foreground)
                    .children(project.map(crumb))
                    .children(automation.map(|name| current(crumb(name))))
                    .children(title.as_ref().map(|task| {
                        current(crumb(tasks::title(task).to_owned()))
                            .children(task_status_mark(&task.status, cx))
                    })),
            )
    }

    /// Minimize and maximize where the desktop offers them, and close.
    fn window_controls(&self, window: &Window, cx: &App) -> impl IntoElement {
        let offered = window.window_controls();
        let closing = self.app.clone();
        h_flex()
            .flex_none()
            .gap_2()
            .when(offered.minimize, |controls| {
                controls.child(
                    control(
                        "minimize",
                        IconName::WindowMinimize,
                        false,
                        WINDOW_CONTROL,
                        |window, _| window.minimize_window(),
                        cx,
                    )
                    .tip(tr("main-window-title-minimize")),
                )
            })
            .when(offered.maximize, |controls| {
                let (icon, label) = if window.is_maximized() {
                    (IconName::WindowRestore, tr("main-window-title-restore"))
                } else {
                    (IconName::WindowMaximize, tr("main-window-title-maximize"))
                };
                controls.child(
                    control(
                        "maximize",
                        icon,
                        false,
                        WINDOW_CONTROL,
                        |window, _| window.zoom_window(),
                        cx,
                    )
                    .tip(label),
                )
            })
            .child(
                control(
                    "close",
                    IconName::WindowClose,
                    true,
                    WINDOW_CONTROL,
                    move |window, cx| {
                        if closing.update(cx, |app, cx| app.leave(Switch::CloseWindow, cx)) {
                            window.remove_window();
                        }
                    },
                    cx,
                )
                .tip(tr("main-window-title-close")),
            )
    }
}

/// What a double click on the title bar does: maximize on Linux, and on
/// macOS what the system setting says.
///
/// # Parameters
/// - `window`: the window the click landed in.
fn double_click(window: &Window) {
    if cfg!(target_os = "macos") {
        window.titlebar_double_click();
    } else {
        window.zoom_window();
    }
}

/// A title bar control that runs `press`, square with the corners the app's
/// buttons have, drawn at `scale`. Close turns red under the pointer; the
/// others only light up, as far as a selected row. `id` also probes it, for
/// the snapshot scenes that hover or press it. The press belongs to the
/// control, not to the title bar's move.
///
/// # Parameters
/// - `id`: the control's element id and probe name.
/// - `icon`: its glyph.
/// - `close`: whether it is the close button.
/// - `(side, glyph)`: how big it draws.
/// - `press`: what a click does.
/// - `cx`: the app context, for the theme.
///
/// # Returns
/// The control, reachable from the keyboard.
fn control(
    id: &'static str,
    icon: impl Into<Icon>,
    close: bool,
    (side, glyph): Scale,
    press: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Reachable {
    let theme = cx.theme();
    let (hover, hover_text) = if close {
        ensemblr_ui::state::danger_hover(cx)
    } else {
        (Fill::Selected.color(cx), theme.foreground)
    };
    div()
        .probe(id)
        .id(id)
        .reachable()
        .size(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius)
        .text_color(theme.muted_foreground)
        .hover(move |style| style.bg(hover).text_color(hover_text))
        .active(|style| style.opacity(0.8))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            press(window, cx);
        })
        .child(match glyph {
            Glyph::Mark => Icon::new(icon).xsmall(),
            Glyph::Row => Icon::new(icon).medium(),
        })
}

#[cfg(all(test, feature = "ui-snapshots"))]
mod tests {
    use ensemblr_ui::title_bar::Chrome;
    use gpui::WindowControls;

    use super::{mac_snapshot_chrome, placeholder_chrome};

    #[test]
    fn a_mac_window_snapshot_draws_the_placeholders_and_a_linux_one_does_not() {
        let mac = Chrome::Mac {
            full_screen: false,
            placeholders: false,
        };
        assert_eq!(
            placeholder_chrome(mac, true),
            Some(Chrome::Mac {
                full_screen: false,
                placeholders: true,
            })
        );
        let linux = Chrome::Linux {
            controls: WindowControls {
                fullscreen: true,
                maximize: true,
                minimize: true,
                window_menu: true,
            },
            decorated: true,
        };
        assert_eq!(placeholder_chrome(linux, true), None);
    }

    #[test]
    fn a_window_the_runner_did_not_create_gets_no_snapshot_chrome_even_with_the_feature_on() {
        let mac = Chrome::Mac {
            full_screen: false,
            placeholders: false,
        };
        assert_eq!(placeholder_chrome(mac, false), None);
        assert_eq!(mac_snapshot_chrome(mac), None);
    }
}
