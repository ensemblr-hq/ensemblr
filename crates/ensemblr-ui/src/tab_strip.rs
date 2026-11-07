//! The one tab strip both apps draw: Ensemblr's chat tabs and its right
//! panel's, Concierge's Project and Automation tabs. A strip is a row of
//! square tabs on a hairline, the first flush with the panel's edge; the
//! tab in front takes the selected row fill and a 2 px underline in the app's accent, a
//! label keeps one weight in every state (an unread tab adds [`unread_dot`]), a
//! tab under the pointer the hover fill. The fills are the sidebar rows'
//! (Concierge's Task rows), so a tab and a row say "here" the same way.
//!
//! An app builds its strip from [`strip`] and each tab from [`tab`], adds
//! its own icon and label ([`label`]), and puts [`underline`] on the tab in
//! front. A tab in the panel's rounded corner takes [`in_corner`], so its
//! fill follows the corner.
//!
//! A tab is as wide as its icon and label: it keeps no room for a ×. A
//! tab that closes lays [`Close`] over its right end, shown on the tab in
//! front always and on another under the pointer or the keyboard: the ×
//! over a short fade of the tab's own fill, so the label's tail dissolves
//! under it and no tab changes width. The controls after the tabs (+,
//! "N more") sit in [`control_slot`]s, [`CONTROL_GAP`] after the last tab,
//! on the labels' centre line.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, linear_color_stop, linear_gradient,
    px,
};
use gpui_component::{ActiveTheme as _, IconName, h_flex};

use crate::nested::{self, Inner};
use crate::state::Fill;
use crate::tooltip::Tip;
use crate::type_ramp::TypeRamp as _;

/// A strip's height, in px.
pub const STRIP_HEIGHT: f32 = 36.;

/// The underline under the tab in front, in px.
pub const UNDERLINE: f32 = 2.;

/// The room on each side of a tab's content, in px: where its icon's ink
/// reads as far in as the ×'s from the other end ([`nested::lead`]).
pub const TAB_PAD: f32 = crate::space::STACK;

/// The strip's hairline under its tabs, in px.
pub const HAIRLINE: f32 = 1.;

/// A tab's height above the underline's room, inside the strip's hairline:
/// the parent its × sits in.
pub const TAB_CONTENT: f32 = STRIP_HEIGHT - HAIRLINE - UNDERLINE;

/// The fade over a label's tail before a tab's ×, in px.
pub const FADE: f32 = crate::space::STACK;

/// The solid room between the fade and the ×'s box, in px: where a label
/// that runs into the × stops showing.
pub const CLOSE_GAP: f32 = crate::space::TIGHT;

/// The room a tab whose × always shows (the one in front) adds after its
/// padding, so its × sits after its label with [`CLOSE_GAP`] between them
/// and covers none of it: in a tab `parent` px tall with `pad` on each
/// side. A tab behind adds none; its × lies over its label's tail, faded,
/// only while the pointer or the keyboard is on it.
#[must_use]
pub const fn close_room(parent: f32, pad: f32) -> f32 {
    CLOSE_GAP + nested::size(parent) + nested::inset(parent) - pad
}

/// [`close_room`] for a strip tab.
pub const CLOSE_ROOM: f32 = close_room(TAB_CONTENT, TAB_PAD);

/// The gap after the last tab, before + or "N more", and between them.
pub const CONTROL_GAP: f32 = crate::space::INLINE;

/// The height of +, "N more" and every control after the tabs.
pub const CONTROL: f32 = nested::BAR_CONTROL;

/// The fill under the pointer: the state token every row hovers with.
#[must_use]
pub fn hover_fill(cx: &App) -> Hsla {
    Fill::Hover.color(cx)
}

/// The fill of the tab in front: the selected state token.
#[must_use]
pub fn active_fill(cx: &App) -> Hsla {
    Fill::Selected.color(cx)
}

/// The strip: a full-width row on a hairline, its first tab flush with
/// the left edge.
pub fn strip(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    h_flex()
        .id(id)
        .role(gpui::Role::TabList)
        .w_full()
        .h(px(STRIP_HEIGHT))
        .flex_none()
        .relative()
        .items_center()
        .border_b_1()
        .border_color(cx.theme().border)
}

/// A square tab, in front when `active`: full height, its content
/// [`TAB_PAD`] in from each side, the fills on hover and in front.
pub fn tab(id: impl Into<ElementId>, active: bool, cx: &App) -> Stateful<Div> {
    let (hover, front, pressed) = (hover_fill(cx), active_fill(cx), Fill::Pressed.color(cx));
    h_flex()
        .id(id)
        .role(gpui::Role::Tab)
        .relative()
        .flex_none()
        .h_full()
        .items_center()
        .gap_2()
        .px(px(TAB_PAD))
        // Every tab keeps the underline's room, so its content sits on one
        // line in front, behind and under the pointer.
        .pb(px(UNDERLINE))
        .cursor_pointer()
        .when(active, |tab| tab.bg(front))
        .when(!active, |tab| tab.hover(move |style| style.bg(hover)))
        .active(move |style| style.bg(pressed))
}

/// A tab in the panel's top-left corner: its fill rounds with the panel,
/// which doesn't clip what it holds.
#[must_use]
pub fn in_corner(tab: Stateful<Div>) -> Stateful<Div> {
    tab.rounded_tl(px(crate::chrome::PANEL_RADIUS))
}

/// A tab's label: body text, medium, in ink in front and secondary behind.
pub fn label(text: impl Into<SharedString>, active: bool, cx: &App) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        })
        .child(text.into())
}

/// The mark after an unread tab's label: the accent's dot. A label keeps
/// one weight in every state; this says "unread".
pub fn unread_dot(cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(UNREAD_DOT))
        .rounded_full()
        .bg(cx.theme().primary)
}

/// The unread dot's size, in px.
pub const UNREAD_DOT: f32 = 6.;

/// A control after the tabs (+, "N more"): [`CONTROL_GAP`] after what is
/// before it, centred on the labels' line, which sits the underline's room
/// above the strip's middle.
pub fn control_slot() -> Div {
    div()
        .flex_none()
        .h_full()
        .ml(px(CONTROL_GAP))
        .pb(px(UNDERLINE))
        .flex()
        .items_center()
}

/// The fills under a tab's [`Close`], each opaque, as the tab shows at
/// rest, under the pointer and pressed: the fade blends into them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Under {
    /// At rest.
    pub rest: Hsla,
    /// Under the pointer.
    pub hover: Hsla,
    /// Held down.
    pub pressed: Hsla,
}

impl Under {
    /// A strip tab's, in front when `active`, laid on `base`, the surface
    /// the strip sits on; `tint` is a fill the tab wears at rest behind.
    /// Each is the tab's own see-through fill token blended on `base`, as
    /// the tab paints it, so the fade meets the tab without a seam in
    /// either look (`Fill::on` would turn Ensemblr's neutral, apart from a
    /// tab laid on a warmer base).
    #[must_use]
    pub fn tab(active: bool, base: Hsla, tint: Option<Hsla>, cx: &App) -> Self {
        let base = Hsla { a: 1., ..base };
        let pressed = base.blend(Fill::Pressed.color(cx));
        if active {
            let front = base.blend(active_fill(cx));
            return Self {
                rest: front,
                hover: front,
                pressed,
            };
        }
        Self {
            rest: tint.map_or(base, |tint| base.blend(tint)),
            hover: base.blend(hover_fill(cx)),
            pressed,
        }
    }

    /// A pill's, as the dock's tabs: no fill at rest, the hover and
    /// pressed fill tokens under the pointer, blended on `base` as the
    /// pill paints them.
    #[must_use]
    pub fn pill(base: Hsla, cx: &App) -> Self {
        let base = Hsla { a: 1., ..base };
        Self {
            rest: base,
            hover: base.blend(Fill::Hover.color(cx)),
            pressed: base.blend(Fill::Pressed.color(cx)),
        }
    }
}

type OnClose = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A tab's ×, laid over its right end: the fade, [`CLOSE_GAP`], then the
/// ×'s box with the [`nested::inset`] of its parent on every side, the
/// trailing one included. Shown while `shown` (the tab in front, or the
/// keyboard on the tab), under the pointer on the tab's `group`, and while
/// the keyboard is on the × itself; clear, not hidden, otherwise, so Tab
/// still reaches it.
#[derive(IntoElement)]
pub struct Close {
    id: ElementId,
    group: SharedString,
    parent: f32,
    shown: bool,
    fade: bool,
    under: Under,
    corner: Option<Pixels>,
    tip: Tip,
    on_close: OnClose,
}

impl Close {
    /// The × of the tab whose hover group is `group`, over `under`, saying
    /// `tip`, running `on_close`; in a strip tab, [`TAB_CONTENT`] tall.
    #[must_use]
    pub fn new(
        id: impl Into<ElementId>,
        group: impl Into<SharedString>,
        under: Under,
        tip: impl Into<Tip>,
        on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            group: group.into(),
            parent: TAB_CONTENT,
            shown: false,
            fade: true,
            under,
            corner: None,
            tip: tip.into(),
            on_close: Rc::new(on_close),
        }
    }

    /// In a tab `parent` px tall, as the dock's pill.
    #[must_use]
    pub fn parent(self, parent: f32) -> Self {
        Self { parent, ..self }
    }

    /// Shown whatever the pointer does.
    #[must_use]
    pub fn shown(self, shown: bool) -> Self {
        Self { shown, ..self }
    }

    /// Without the fade, for a tab that keeps [`close_room`] for its ×, so
    /// nothing of its label lies under it.
    #[must_use]
    pub fn in_room(self) -> Self {
        Self {
            fade: false,
            ..self
        }
    }

    /// Its fill rounds the tab's right corners by `radius`.
    #[must_use]
    pub fn corner(self, radius: Pixels) -> Self {
        Self {
            corner: Some(radius),
            ..self
        }
    }
}

impl std::fmt::Debug for Close {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Close")
            .field("id", &self.id)
            .field("shown", &self.shown)
            .finish_non_exhaustive()
    }
}

/// A fade from clear to `fill`, left to right.
fn fade(fill: Hsla) -> gpui::Background {
    linear_gradient(
        90.,
        linear_color_stop(fill.opacity(0.), 0.),
        linear_color_stop(fill, 1.),
    )
}

impl RenderOnce for Close {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            group,
            parent,
            shown,
            fade: fades,
            under,
            corner,
            tip,
            on_close,
        } = self;
        let focus = window
            .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        // Only the keyboard on the × itself shows it: GPUI's `in_focus`
        // also holds while a region round it has the keyboard.
        let shown = shown || focus.contains_focused(window, cx);
        let size = nested::size(parent);
        // Set, not shrink-wrapped: the ×'s hit target reaches past its box.
        let solid_width = CLOSE_GAP + size + nested::inset(parent);
        let x = Inner::icon(SharedString::from(format!("{id}-x")), IconName::Close, size)
            .tip(tip)
            .selector(format!("{id}-box"))
            .on_click(move |event, window, cx| on_close(event, window, cx));
        let Under {
            rest,
            hover,
            pressed,
        } = under;
        div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .absolute()
            .top_0()
            .right_0()
            .h(px(parent))
            .w(px(if fades { FADE } else { 0. } + solid_width))
            .flex()
            .track_focus(&focus)
            .when(!shown, |close| {
                close
                    .opacity(0.)
                    .group_hover(group.clone(), |close| close.opacity(1.))
            })
            .when(fades, |close| {
                close.child(
                    div()
                        .id("fade")
                        .flex_none()
                        .w(px(FADE))
                        .h_full()
                        .bg(fade(rest))
                        .group_hover(group.clone(), move |style| style.bg(fade(hover)))
                        .group_active(group.clone(), move |style| style.bg(fade(pressed))),
                )
            })
            .child(
                h_flex()
                    .id("solid")
                    .flex_none()
                    .w(px(solid_width))
                    .h_full()
                    .pl(px(CLOSE_GAP))
                    .pr(px(nested::inset(parent)))
                    .bg(rest)
                    .when_some(corner, |solid, radius| solid.rounded_r(radius))
                    .group_hover(group.clone(), move |style| style.bg(hover))
                    .group_active(group, move |style| style.bg(pressed))
                    .child(x),
            )
    }
}

/// The accent line under the tab in front, on the strip's hairline:
/// Concierge's amber, Ensemblr's blue.
pub fn underline(cx: &App) -> impl IntoElement {
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(UNDERLINE))
        .bg(cx.theme().primary)
}

#[cfg(test)]
mod tests {
    use super::*;

    use gpui::{Context, Render, TestAppContext, Window};

    /// Two tabs side by side, the first in front with its underline.
    struct Strip;

    impl Render for Strip {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            strip("strip", cx)
                .child(
                    tab("front", true, cx)
                        .child(
                            label("Fix the login redirect", true, cx)
                                .debug_selector(|| "front-label".into()),
                        )
                        .child(underline(cx)),
                )
                .child(tab("behind", false, cx).child(
                    label("Review the diff", false, cx).debug_selector(|| "behind-label".into()),
                ))
        }
    }

    /// The label in front and the one behind sit on one line: the
    /// underline takes no room from the tab in front alone.
    #[gpui::test]
    fn a_label_sits_on_the_same_line_in_front_and_behind(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Strip);
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        let front = cx.debug_bounds("front-label").unwrap();
        let behind = cx.debug_bounds("behind-label").unwrap();
        assert_eq!(front.top(), behind.top());
        assert_eq!(front.size.height, behind.size.height);
    }

    /// Two tabs that close and one that doesn't, the same label in each:
    /// the first in front, its × shown; the second behind, its × waiting
    /// for the pointer.
    struct Closing;

    fn closing_tab(name: &'static str, active: bool, close: bool, cx: &App) -> Stateful<Div> {
        let group = SharedString::from(format!("{name}-group"));
        tab(name, active, cx)
            .group(group.clone())
            .debug_selector(move || name.to_owned())
            .child(
                label("Fix the login redirect", active, cx)
                    .debug_selector(move || format!("{name}-label")),
            )
            .when(close, |tab| {
                tab.child(
                    Close::new(
                        SharedString::from(format!("{name}-close")),
                        group,
                        Under::tab(active, cx.theme().background, None, cx),
                        "Close",
                        |_, _, _| {},
                    )
                    .shown(active),
                )
            })
    }

    impl Render for Closing {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            strip("strip", cx)
                .child(closing_tab("front", true, true, cx))
                .child(closing_tab("behind", false, true, cx))
                .child(closing_tab("plain", false, false, cx))
        }
    }

    fn drawn_closing(cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
        cx.update(crate::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Closing);
        cx.run_until_parked();
        cx
    }

    /// A tab is as wide as its icon and label: a × it shows or waits to
    /// show takes none of its width.
    #[gpui::test]
    fn a_tabs_width_leaves_out_its_close(cx: &mut TestAppContext) {
        let cx = drawn_closing(cx);
        let plain = cx.debug_bounds("plain").unwrap().size.width;
        assert_eq!(cx.debug_bounds("front").unwrap().size.width, plain);
        assert_eq!(cx.debug_bounds("behind").unwrap().size.width, plain);
    }

    /// The pointer on a tab behind shows its ×: no tab moves or changes
    /// width.
    #[gpui::test]
    fn hovering_a_tab_changes_no_tabs_width(cx: &mut TestAppContext) {
        let cx = drawn_closing(cx);
        let names = ["front", "behind", "plain"];
        let before: Vec<_> = names
            .iter()
            .map(|name| cx.debug_bounds(name).unwrap())
            .collect();
        let at = cx.debug_bounds("behind").unwrap().center();
        cx.simulate_mouse_move(at, None, gpui::Modifiers::none());
        cx.run_until_parked();
        let after: Vec<_> = names
            .iter()
            .map(|name| cx.debug_bounds(name).unwrap())
            .collect();
        assert_eq!(before, after);
    }

    /// The ×'s box sits in the tab above its underline's room with one inset
    /// above, below and after it, on the label's centre line.
    #[gpui::test]
    fn a_tabs_close_sits_inside_it_evenly_on_the_labels_line(cx: &mut TestAppContext) {
        let cx = drawn_closing(cx);
        let tab = cx.debug_bounds("front").unwrap();
        let close = cx.debug_bounds("front-close-box").unwrap();
        let inset = px(nested::inset(TAB_CONTENT));
        assert_eq!(close.top() - tab.top(), inset);
        assert_eq!(
            tab.bottom() - px(UNDERLINE) - close.bottom(),
            inset,
            "tab {tab:?}, close {close:?}"
        );
        assert_eq!(
            tab.right() - close.right(),
            inset,
            "tab {tab:?}, close {close:?}, overlay {:?}",
            cx.debug_bounds("front-close")
        );
        let label = cx.debug_bounds("front-label").unwrap();
        let off = (label.center().y - close.center().y).abs();
        assert!(off <= px(0.5), "label {label:?}, close {close:?}");
    }

    /// The ×'s fade blends into exactly what the tab paints: its fill
    /// tokens laid on the strip's surface, in both looks and both modes.
    #[gpui::test]
    fn a_closes_fade_meets_the_tabs_own_fill(cx: &mut TestAppContext) {
        use crate::theme::Look;
        for look in [Look::Concierge, Look::Ensemblr] {
            for mode in [
                gpui_component::ThemeMode::Light,
                gpui_component::ThemeMode::Dark,
            ] {
                cx.update(|cx| {
                    crate::theme::init_with(look, cx);
                    gpui_component::Theme::change(mode, None, cx);
                    let base = Hsla {
                        a: 1.,
                        ..cx.theme().background
                    };
                    let behind = Under::tab(false, base, None, cx);
                    assert_eq!(behind.rest, base);
                    assert_eq!(
                        behind.hover,
                        base.blend(hover_fill(cx)),
                        "{look:?} {mode:?}"
                    );
                    let front = Under::tab(true, base, None, cx);
                    assert_eq!(front.rest, base.blend(active_fill(cx)), "{look:?} {mode:?}");
                });
            }
        }
    }

    /// The tab in front, keeping room for its ×.
    struct Roomy;

    impl Render for Roomy {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            let group = SharedString::from("roomy-group");
            strip("strip", cx).child(
                tab("roomy", true, cx)
                    .group(group.clone())
                    .pr(px(TAB_PAD + CLOSE_ROOM))
                    .debug_selector(|| "roomy".to_owned())
                    .child(
                        label("Terminal", true, cx).debug_selector(|| "roomy-label".to_owned()),
                    )
                    .child(
                        Close::new(
                            "roomy-close",
                            group,
                            Under::tab(true, cx.theme().background, None, cx),
                            "Close",
                            |_, _, _| {},
                        )
                        .shown(true)
                        .in_room(),
                    ),
            )
        }
    }

    /// The tab in front shows its whole label, then [`CLOSE_GAP`], then its
    /// ×'s box one inset from the tab's edge: nothing of the label under it.
    #[gpui::test]
    fn the_front_tabs_label_ends_before_its_close(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Roomy);
        cx.run_until_parked();
        let tab = cx.debug_bounds("roomy").unwrap();
        let label = cx.debug_bounds("roomy-label").unwrap();
        let close = cx.debug_bounds("roomy-close-box").unwrap();
        assert_eq!(close.left() - label.right(), px(CLOSE_GAP));
        assert_eq!(tab.right() - close.right(), px(nested::inset(TAB_CONTENT)));
    }

    #[test]
    fn a_tab_keeps_its_content_off_both_edges_on_the_spacing_scale() {
        assert!(crate::space::SCALE.contains(&TAB_PAD));
        const { assert!(UNDERLINE < STRIP_HEIGHT / 4.) };
    }
}
