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
//! leaves them room and draws no controls of its own, and a double click
//! does what the system setting says: zoom, minimize, or nothing.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Decorations, Div, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled, Window, div, px,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};

use super::{MainWindow, ToggleSidebar};
use crate::model::tasks;
use crate::state::app::AppState;
use crate::ui::parts::{SIDEBAR_GLYPH, brand_mark, no_text_selection};

/// The title bar's height.
const HEIGHT: f32 = 36.;

/// The side of AppKit's traffic-light buttons, close to minimize to zoom,
/// and of the space they take, gaps included.
#[cfg(target_os = "macos")]
const TRAFFIC_LIGHT_SIZE: f32 = 14.;
#[cfg(target_os = "macos")]
const TRAFFIC_LIGHTS_WIDTH: f32 = 52.;

/// Where AppKit puts the traffic lights: as far in from the left as the bar's
/// own padding, and centred on the bar's height.
#[cfg(target_os = "macos")]
pub(crate) const TRAFFIC_LIGHTS: gpui::Point<gpui::Pixels> = gpui::Point {
    x: px(12.),
    y: px((HEIGHT - TRAFFIC_LIGHT_SIZE) / 2.),
};

/// `bar` with its padding on the left: past the traffic lights on macOS,
/// with as much space again as they keep from the window's edge.
#[cfg(target_os = "macos")]
fn leading_padding<E: Styled>(bar: E) -> E {
    bar.pl(TRAFFIC_LIGHTS.x * 2. + px(TRAFFIC_LIGHTS_WIDTH))
}

/// `bar` with its padding on the left.
#[cfg(not(target_os = "macos"))]
fn leading_padding<E: Styled>(bar: E) -> E {
    bar.pl_3()
}

/// A window control's side.
const CONTROL_SIZE: f32 = 24.;

impl MainWindow {
    /// The title bar: the sidebar's button, the brand, then the open
    /// Automation or the open Task's Project and title, then the window's
    /// controls.
    pub(super) fn title_bar(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        let decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        // A move hands the press's release to the compositor, so a text
        // selection the press started would never end.
        leading_padding(no_text_selection(h_flex().id("title-bar")))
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
    }

    /// The button that shows the sidebar, or hides it.
    fn sidebar_toggle(&self, cx: &App) -> impl IntoElement {
        let app = self.app.clone();
        let tooltip = if app.read(cx).layout().sidebar_hidden() {
            "Show sidebar"
        } else {
            "Hide sidebar"
        };
        control(
            "toggle-sidebar",
            SIDEBAR_GLYPH,
            false,
            move |_, cx| app.update(cx, AppState::toggle_sidebar),
            cx,
        )
        .tooltip(move |window, cx| {
            Tooltip::new(tooltip)
                .action(&ToggleSidebar, None)
                .build(window, cx)
        })
    }

    /// The brand, then where the user is.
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
                "New Automation".to_owned()
            } else {
                draft
            }
        });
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
            .text_sm()
            .child(brand_mark(px(14.)))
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
                    .children(automation.map(crumb))
                    .children(project.map(crumb))
                    .children(title.map(|task| crumb(tasks::title(&task).to_owned()))),
            )
    }

    /// Minimize and maximize where the desktop offers them, and close.
    fn window_controls(&self, window: &Window, cx: &App) -> impl IntoElement {
        let offered = window.window_controls();
        let closing = self.app.clone();
        h_flex()
            .flex_none()
            .gap_1p5()
            .when(offered.minimize, |controls| {
                controls.child(control(
                    "minimize",
                    IconName::WindowMinimize,
                    false,
                    |window, _| window.minimize_window(),
                    cx,
                ))
            })
            .when(offered.maximize, |controls| {
                let icon = if window.is_maximized() {
                    IconName::WindowRestore
                } else {
                    IconName::WindowMaximize
                };
                controls.child(control(
                    "maximize",
                    icon,
                    false,
                    |window, _| window.zoom_window(),
                    cx,
                ))
            })
            .child(control(
                "close",
                IconName::WindowClose,
                true,
                move |window, cx| {
                    if closing.update(cx, AppState::ask_to_close) {
                        window.remove_window();
                    }
                },
                cx,
            ))
    }
}

/// What a double click on the title bar does: maximize on Linux, and on
/// macOS what the system setting says.
fn double_click(window: &Window) {
    if cfg!(target_os = "macos") {
        window.titlebar_double_click();
    } else {
        window.zoom_window();
    }
}

/// A title bar control that runs `press`, square with the corners the app's
/// buttons have. Close turns red under the pointer; the others only light
/// up.
fn control(
    id: &'static str,
    icon: impl Into<Icon>,
    close: bool,
    press: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (hover, hover_text) = if close {
        (theme.danger, theme.danger_foreground)
    } else {
        (theme.sidebar_accent, theme.foreground)
    };
    div()
        .id(id)
        .size(px(CONTROL_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius)
        .text_color(theme.muted_foreground)
        .hover(move |style| style.bg(hover).text_color(hover_text))
        .active(|style| style.opacity(0.8))
        // The press belongs to the control, not to the title bar's move.
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            press(window, cx);
        })
        .child(Icon::new(icon).xsmall())
}
