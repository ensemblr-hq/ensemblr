//! When every scrollbar in both apps shows. By default they keep out of
//! the way, as macOS's do: hidden at rest, shown while the area scrolls
//! and while the pointer is over the bar's edge, where a drag can take
//! the thumb, and gone again about a second after. On macOS they follow
//! Show scroll bars in the system's settings: Always, or Automatically
//! with a mouse plugged in, keeps them shown. Linux has no such setting
//! GPUI reads, so they hide there.
//!
//! A bar is laid over what scrolls and takes no room of its own. Set a
//! scrollbar's `mode` only where something else depends on it.
//!
//! A pane that scrolls top to bottom, such as a preview tab's diff, file
//! or Markdown, puts its bar at the pane's right edge ([`pane_edge`]) and
//! keeps its text [`GUTTER`] clear of that edge, so the bar never sits on
//! the text.

use std::time::Duration;

use gpui::base::ScrollbarMode;
use gpui::{App, Div, Global, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::Theme;
use gpui_component::scroll::{Scrollbar, ScrollbarHandle};

use crate::clock::Clock;

/// How long a bar stays after the last scroll or hover, before it fades.
pub const IDLE: Duration = Duration::from_secs(1);

/// The strip a bar takes at its edge, in pixels: its hit target, and the
/// room a pane keeps clear of text under it (`Scrollbar::width()`).
pub const GUTTER: f32 = 16.;

/// A vertical bar for `handle`, flush with the right edge of the
/// `relative` pane it is a child of, whatever the box that scrolls inside.
#[must_use]
#[track_caller]
pub fn pane_edge<H: ScrollbarHandle + Clone>(handle: &H) -> Div {
    // The bar fills its parent; its own bounds, not the scrolled box's,
    // say where it draws.
    over_pane(Scrollbar::vertical(handle).viewport_from_layout())
}

/// Pins `bar` to its pane's padding box. A `Scrollbar` is absolute with
/// no insets and takes no styles, so taffy puts it at its static
/// position: after the pane's in-flow children, inside its padding,
/// which drew it below the pane and past its right edge. Alone in a box
/// pinned to every edge, that position is the pane's top left corner.
fn over_pane(bar: impl IntoElement) -> Div {
    div().absolute().inset_0().child(bar)
}

/// The mode for bars that hide when `auto_hide`, and stay otherwise.
#[must_use]
pub const fn mode(auto_hide: bool) -> ScrollbarMode {
    if auto_hide {
        // Shown while scrolling, and while the pointer is on the bar.
        ScrollbarMode::Hover
    } else {
        ScrollbarMode::Always
    }
}

/// Whether the system wants bars hidden at rest.
fn system_auto_hides(cx: &App) -> bool {
    !cfg!(target_os = "macos") || cx.should_auto_hide_scrollbars()
}

/// Sets every scrollbar to follow the system, and keeps its idle at
/// [`IDLE`] through every later theme change. [`crate::theme::init_with`]
/// calls it.
pub fn init(cx: &mut App) {
    if !cx.has_global::<Watching>() {
        cx.set_global(Watching);
        cx.observe_global::<gpui::base::Theme>(keep_idle).detach();
    }
    auto_hide(system_auto_hides(cx), cx);
}

/// Hides every scrollbar at rest when `on`, or keeps them all shown.
pub fn auto_hide(on: bool, cx: &mut App) {
    Theme::set_scrollbar_mode(mode(on), cx);
    keep_idle(cx);
}

/// Marks that [`keep_idle`] watches the theme.
struct Watching;

impl Global for Watching {}

/// gpui-component rebuilds the scrollbars' timing, with its own idle, on
/// every theme change; this puts [`IDLE`] back. [`crate::clock::freeze`]
/// calls it too.
pub(crate) fn keep_idle(cx: &mut App) {
    let idle = idle(cx);
    let mut base = gpui::base::Theme::global(cx);
    let motion = base.scrollbar.motion();
    if motion.idle() == idle {
        return;
    }
    base.scrollbar = base.scrollbar.clone().with_motion(motion.with_idle(idle));
    cx.set_global(base);
}

/// [`IDLE`], or none while the clock is frozen: a bar times its idle on the
/// system's clock, so a snapshot would show it or not by how fast the
/// machine drew the scene. A frozen app shows its bars as they rest.
fn idle(cx: &App) -> Duration {
    if matches!(cx.try_global::<Clock>(), Some(Clock::Frozen(_))) {
        Duration::ZERO
    } else {
        IDLE
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use gpui::base::ScrollbarMode;
    use gpui_component::{Theme, ThemeMode};

    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{
        AnyElement, Bounds, Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _,
        Window, canvas, div, point, px, size,
    };

    use super::{GUTTER, IDLE, auto_hide, mode, over_pane};

    /// A padded pane with a full-height child, and over it a box styled as
    /// a `Scrollbar` styles itself: absolute, the pane's size, no insets.
    struct Pane {
        pinned: bool,
        bar: Rc<Cell<Option<Bounds<Pixels>>>>,
    }

    impl Render for Pane {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let at = self.bar.clone();
            let bar = canvas(move |bounds, _, _| at.set(Some(bounds)), |_, (), _, _| {})
                .absolute()
                .size_full();
            let bar: AnyElement = if self.pinned {
                over_pane(bar).into_any_element()
            } else {
                bar.into_any_element()
            };
            div()
                .size(px(100.))
                .p(px(10.))
                .child(div().size_full())
                .child(bar)
        }
    }

    fn drawn_bar(pinned: bool, cx: &mut TestAppContext) -> Bounds<Pixels> {
        let bar = Rc::new(Cell::new(None));
        let at = bar.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Pane { pinned, bar: at });
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        bar.get().expect("the bar was laid out")
    }

    #[gpui::test]
    fn a_bar_without_insets_lands_below_its_pane(cx: &mut TestAppContext) {
        // taffy's static position: after the in-flow child, inside the padding.
        assert_eq!(drawn_bar(false, cx).origin, point(px(10.), px(90.)));
    }

    #[gpui::test]
    fn a_pane_edge_bar_covers_its_pane_exactly(cx: &mut TestAppContext) {
        let pane = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.)));
        assert_eq!(drawn_bar(true, cx), pane);
    }

    #[test]
    fn a_panes_gutter_is_as_wide_as_the_bars_strip() {
        assert_eq!(px(GUTTER), gpui_component::scroll::Scrollbar::width());
    }

    fn shown(cx: &mut TestAppContext) -> (ScrollbarMode, std::time::Duration) {
        cx.update(|cx| {
            let bar = gpui::base::Theme::global(cx).scrollbar;
            (bar.mode(), bar.motion().idle())
        })
    }

    #[test]
    fn bars_hide_at_rest_unless_the_system_keeps_them() {
        assert_eq!(mode(true), ScrollbarMode::Hover);
        assert_eq!(mode(false), ScrollbarMode::Always);
    }

    #[gpui::test]
    fn hidden_bars_fade_a_second_after_and_stay_so_through_a_theme_change(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::theme::init(cx);
            auto_hide(true, cx);
        });
        assert_eq!(shown(cx), (ScrollbarMode::Hover, IDLE));

        cx.update(|cx| Theme::change(ThemeMode::Dark, None, cx));
        cx.run_until_parked();
        assert_eq!(shown(cx), (ScrollbarMode::Hover, IDLE));

        cx.update(|cx| auto_hide(false, cx));
        assert_eq!(shown(cx).0, ScrollbarMode::Always);
    }

    #[gpui::test]
    fn a_frozen_clock_leaves_bars_at_rest_after_a_scroll_through_a_theme_change(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            crate::theme::init(cx);
            auto_hide(true, cx);
            crate::clock::freeze(0, cx);
        });
        assert_eq!(shown(cx), (ScrollbarMode::Hover, std::time::Duration::ZERO));

        cx.update(|cx| Theme::change(ThemeMode::Dark, None, cx));
        cx.run_until_parked();
        assert_eq!(shown(cx), (ScrollbarMode::Hover, std::time::Duration::ZERO));
    }

    #[gpui::test]
    fn linux_hides_bars_and_macos_asks_the_system(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        // The test platform says the system doesn't hide them.
        let expected = mode(!cfg!(target_os = "macos"));
        assert_eq!(shown(cx).0, expected);
    }
}
