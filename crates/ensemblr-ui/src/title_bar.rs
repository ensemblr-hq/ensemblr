//! The title band both apps draw (ADR 0116: one component with a platform
//! parameter; Concierge ADR 0063). Its geometry is Concierge's: 36 tall,
//! the macOS traffic lights at (12, 11), and 76 px left for them.
//!
//! The platform is a value, [`Chrome`], not a `cfg`, so Linux renders the
//! macOS layout in snapshots, with dashed placeholders where AppKit draws
//! the lights (the design language, §3.2).

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Decorations, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Point, RenderOnce, Styled as _, Window, WindowControls, px,
};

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
/// content, and `trailing` content before the Linux window controls. It
/// moves the window on the first mouse move after a press, maximizes or
/// does the system's double click, opens the window menu on a right press
/// on Linux, and keeps text selection off (Concierge's `title_bar.rs`).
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
    /// Phase 7 step 0 lays the three groups out in a row; Builder A adds
    /// the reserve, the placeholders, the controls and the move rules.
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            chrome,
            leading,
            center,
            trailing,
        } = self;
        gpui_component::h_flex()
            .id("title-bar")
            .h(px(HEIGHT))
            .flex_none()
            .pl(px(chrome.leading_reserve()))
            .children(leading)
            .child(gpui_component::h_flex().flex_1().children(center))
            .when(!trailing.is_empty(), |band| band.children(trailing))
    }
}

#[cfg(test)]
mod tests {
    use super::{Chrome, HEIGHT, LEADING_RESERVE, TRAFFIC_LIGHTS};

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
}
