//! The title band both apps draw (ADR 0116: one component with a platform
//! parameter; Concierge ADR 0063). Its geometry is Concierge's: 36 tall,
//! the macOS traffic lights at (12, 11), and 76 px left for them.
//!
//! The platform is a value, [`Chrome`], not a `cfg`, so Linux renders the
//! macOS layout in snapshots, with dashed placeholders where AppKit draws
//! the lights (the design language, §3.2).

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Decorations, Div, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, Point, RenderOnce, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, WindowControls, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};

use crate::parts::no_text_selection;
use crate::state::{self, Fill};

/// The band's height.
pub const HEIGHT: f32 = 36.;

/// The side of AppKit's traffic-light buttons.
pub const TRAFFIC_LIGHT_SIZE: f32 = 14.;

/// The width the three lights take, gaps included.
pub const TRAFFIC_LIGHTS_WIDTH: f32 = 52.;

/// Where AppKit puts the traffic lights: as far in from the left as the
/// band's own padding, and centred on its height. Windows open with it as
/// `TitlebarOptions::traffic_light_position`.
pub const TRAFFIC_LIGHTS: Point<Pixels> = Point {
    x: px(12.),
    y: px((HEIGHT - TRAFFIC_LIGHT_SIZE) / 2.),
};

/// How far in the band's first content starts on macOS: past the lights,
/// with as much space again as they keep from the window's edge.
pub const LEADING_RESERVE: f32 = 12. * 2. + TRAFFIC_LIGHTS_WIDTH;

/// How far apart the lights' left edges are.
const TRAFFIC_LIGHT_PITCH: f32 = 20.;

/// The side of a placeholder's dashed circle, inside a light's square.
const PLACEHOLDER_SIZE: f32 = 12.;

/// The side of a Linux window control (Concierge's), and of the band's
/// icon buttons.
pub const CONTROL_SIZE: f32 = 24.;

/// Which platform's window chrome the band draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chrome {
    /// The app draws its own window controls, the ones `controls` offers,
    /// and only when the compositor leaves decorations to the app.
    Linux {
        /// What the platform offers.
        controls: WindowControls,
        /// The window is client-side decorated (`Decorations::Client`).
        decorated: bool,
    },
    /// AppKit draws the traffic lights; the band leaves them room.
    Mac {
        /// Full screen hides the lights, and the band drops the reserve.
        full_screen: bool,
        /// Draw dashed circles where the lights sit, for Linux snapshots.
        placeholders: bool,
    },
}

impl Chrome {
    /// The chrome of a real window on this platform.
    #[must_use]
    pub fn of(window: &Window) -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac {
                full_screen: window.is_fullscreen(),
                placeholders: false,
            }
        } else {
            Self::Linux {
                controls: window.window_controls(),
                decorated: matches!(window.window_decorations(), Decorations::Client { .. }),
            }
        }
    }

    /// How far in the band's first content starts.
    #[must_use]
    pub const fn leading_reserve(self) -> f32 {
        match self {
            Self::Mac {
                full_screen: false, ..
            } => LEADING_RESERVE,
            Self::Mac { .. } | Self::Linux { .. } => 12.,
        }
    }
}

/// The title band: `leading` content after the lights' reserve, `center`
/// content, which grows and clips, and `trailing` content before the Linux
/// window controls. It moves the window on the first mouse move after a
/// press, maximizes or does the system's double click, opens the window
/// menu on a right press on Linux, and keeps text selection off
/// (Concierge's `title_bar.rs`). Its controls stop their own presses; give
/// `leading` and `trailing` buttons, which do too.
#[derive(IntoElement)]
pub struct TitleBar {
    chrome: Chrome,
    leading: Vec<AnyElement>,
    center: Vec<AnyElement>,
    trailing: Vec<AnyElement>,
}

impl std::fmt::Debug for TitleBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TitleBar")
            .field("chrome", &self.chrome)
            .finish_non_exhaustive()
    }
}

impl TitleBar {
    /// An empty band for `chrome`.
    #[must_use]
    pub const fn new(chrome: Chrome) -> Self {
        Self {
            chrome,
            leading: Vec::new(),
            center: Vec::new(),
            trailing: Vec::new(),
        }
    }

    /// Adds `child` after the reserve, on the left.
    #[must_use]
    pub fn leading(mut self, child: impl IntoElement) -> Self {
        self.leading.push(child.into_any_element());
        self
    }

    /// Adds `child` in the middle, which grows.
    #[must_use]
    pub fn center(mut self, child: impl IntoElement) -> Self {
        self.center.push(child.into_any_element());
        self
    }

    /// Adds `child` on the right, before the window controls.
    #[must_use]
    pub fn trailing(mut self, child: impl IntoElement) -> Self {
        self.trailing.push(child.into_any_element());
        self
    }
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            chrome,
            leading,
            center,
            trailing,
        } = self;
        let moving = window.use_keyed_state("title-bar-moving", cx, |_, _| false);
        let controls = match chrome {
            Chrome::Linux {
                controls,
                decorated: true,
            } => Some(controls),
            Chrome::Linux { .. } | Chrome::Mac { .. } => None,
        };
        let placeholders = matches!(
            chrome,
            Chrome::Mac {
                full_screen: false,
                placeholders: true,
            }
        );
        let (down, up, out, moved) = (moving.clone(), moving.clone(), moving.clone(), moving);
        // A move hands the press's release to the compositor, so a text
        // selection the press started would never end.
        no_text_selection(h_flex().id("title-bar"))
            .relative()
            .h(px(HEIGHT))
            .flex_none()
            .gap_2()
            .pl(px(chrome.leading_reserve()))
            .pr_2()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                down.update(cx, |moving, _| *moving = true);
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                up.update(cx, |moving, _| *moving = false);
            })
            .on_mouse_down_out(move |_, _, cx| out.update(cx, |moving, _| *moving = false))
            // A move starts on the first move after a press, not on the
            // press, or a double click would never arrive.
            .on_mouse_move(move |_, window, cx| {
                if *moved.read(cx) {
                    moved.update(cx, |moving, _| *moving = false);
                    window.start_window_move();
                }
            })
            .on_click(move |event, window, _| {
                if event.click_count() == 2 {
                    double_click(chrome, window);
                }
            })
            .when(controls.is_some(), |band| {
                band.on_mouse_down(MouseButton::Right, |event, window, _| {
                    window.show_window_menu(event.position);
                })
            })
            .when(placeholders, |band| band.child(traffic_light_placeholders(cx)))
            .when(!leading.is_empty(), |band| {
                band.child(
                    h_flex()
                        .debug_selector(|| "title-first".into())
                        .flex_none()
                        .gap_1()
                        .children(leading),
                )
            })
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_2()
                    .children(center),
            )
            .when(!trailing.is_empty(), |band| {
                band.child(h_flex().flex_none().gap_1().children(trailing))
            })
            .children(controls.map(|controls| window_controls(controls, window, cx)))
    }
}

/// What a double click on `window`'s band does, by its `chrome`: on macOS what
/// the system setting says, elsewhere maximize.
pub fn double_click(chrome: Chrome, window: &Window) {
    match chrome {
        Chrome::Mac { .. } => window.titlebar_double_click(),
        Chrome::Linux { .. } => window.zoom_window(),
    }
}

/// Dashed circles where AppKit draws the traffic lights, so a snapshot
/// taken on Linux shows what the band leaves them (ADR 0116).
fn traffic_light_placeholders(cx: &App) -> impl IntoElement {
    let edge = cx.theme().muted_foreground.opacity(0.55);
    let light = |index: u8| {
        div()
            .absolute()
            .left(TRAFFIC_LIGHTS.x + px(f32::from(index) * TRAFFIC_LIGHT_PITCH))
            .top(TRAFFIC_LIGHTS.y)
            .size(px(TRAFFIC_LIGHT_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(PLACEHOLDER_SIZE))
                    .rounded_full()
                    .border_1()
                    .border_dashed()
                    .border_color(edge),
            )
    };
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(light(0))
        .child(light(1))
        .child(light(2))
}

/// Minimize and maximize where the desktop offers them, and close.
fn window_controls(controls: WindowControls, window: &Window, cx: &App) -> impl IntoElement {
    let maximize = if window.is_maximized() {
        IconName::WindowRestore
    } else {
        IconName::WindowMaximize
    };
    h_flex()
        .flex_none()
        .gap_2()
        .when(controls.minimize, |row| {
            row.child(control(
                "minimize",
                IconName::WindowMinimize,
                false,
                |window, _| window.minimize_window(),
                cx,
            ))
        })
        .when(controls.maximize, |row| {
            row.child(control(
                "maximize",
                maximize,
                false,
                |window, _| window.zoom_window(),
                cx,
            ))
        })
        .child(control(
            "close",
            IconName::WindowClose,
            true,
            |window, _| window.remove_window(),
            cx,
        ))
}

/// The window control `id`, drawn as `icon` with `cx`'s theme, that runs
/// `press`: square with the corners the app's buttons have. A `close` control
/// turns red under the pointer; the others only light up.
fn control(
    id: &'static str,
    icon: IconName,
    close: bool,
    press: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    control_surface(div().id(id), close, press, cx)
        .size(px(CONTROL_SIZE))
        .child(Icon::new(icon).xsmall())
}

/// Makes `control` a title bar control that runs `press`: centred, with the
/// corners the app's buttons have, and the press kept from the band's move.
/// The `close` button turns red under the pointer; the others only light up,
/// as far as a selected row. The caller sizes it and adds its glyph.
pub fn control_surface(
    control: Stateful<Div>,
    close: bool,
    press: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (hover, hover_text): (Hsla, Hsla) = if close {
        state::danger_hover(cx)
    } else {
        (Fill::Selected.color(cx), theme.foreground)
    };
    control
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
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window,
        WindowControls, div, px,
    };

    use super::{Chrome, HEIGHT, LEADING_RESERVE, TRAFFIC_LIGHTS, TitleBar};

    #[test]
    fn the_lights_sit_where_concierge_puts_them() {
        assert!((TRAFFIC_LIGHTS.x.as_f32() - 12.).abs() < f32::EPSILON);
        assert!((TRAFFIC_LIGHTS.y.as_f32() - 11.).abs() < f32::EPSILON);
        assert!((LEADING_RESERVE - 76.).abs() < f32::EPSILON);
        assert!((HEIGHT - 36.).abs() < f32::EPSILON);
    }

    #[test]
    fn full_screen_drops_the_reserve() {
        let mac = |full_screen| Chrome::Mac {
            full_screen,
            placeholders: true,
        };
        assert!((mac(false).leading_reserve() - 76.).abs() < f32::EPSILON);
        assert!((mac(true).leading_reserve() - 12.).abs() < f32::EPSILON);
    }

    /// A band with a 30 px button first, as the Main window's.
    struct Band(Chrome);

    impl Render for Band {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            div().size_full().child(
                TitleBar::new(self.0)
                    .leading(div().size(px(30.)))
                    .center(div().child("Project / Workspace")),
            )
        }
    }

    /// Where the band's first content lands in `chrome`.
    fn first_content(chrome: Chrome, cx: &mut TestAppContext) -> gpui::Bounds<gpui::Pixels> {
        cx.update(crate::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Band(chrome));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        cx.debug_bounds("title-first").unwrap()
    }

    /// Nothing sits under the traffic lights, and the band's controls line
    /// up with them (phase 7's "done when").
    #[gpui::test]
    fn title_bar_leaves_the_traffic_lights_alone(cx: &mut TestAppContext) {
        let first = first_content(
            Chrome::Mac {
                full_screen: false,
                placeholders: true,
            },
            cx,
        );
        assert!(first.left() >= px(LEADING_RESERVE), "{first:?}");
        let lights = TRAFFIC_LIGHTS.y + px(super::TRAFFIC_LIGHT_SIZE / 2.);
        assert!((first.center().y - lights).abs() <= px(0.5), "{first:?}");
        assert!((lights - px(18.)).abs() <= px(0.5));
    }

    #[gpui::test]
    fn linux_starts_at_the_bands_padding(cx: &mut TestAppContext) {
        let first = first_content(
            Chrome::Linux {
                controls: WindowControls::default(),
                decorated: true,
            },
            cx,
        );
        assert!((first.left() - px(12.)).abs() <= px(0.5), "{first:?}");
        assert!(
            (first.center().y - px(HEIGHT / 2.)).abs() <= px(0.5),
            "{first:?}"
        );
    }
}
