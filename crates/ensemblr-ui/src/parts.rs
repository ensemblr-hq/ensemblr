//! Small pieces the views share: the card that asks for something, keycaps,
//! headings, muted text, a path's file name, a picture format's file
//! extension, and chrome that keeps its presses from selecting text.

use std::path::Path;

use crate::harness_mark::Mark;
use crate::type_ramp::TypeRamp as _;
use crate::words::msg;

use gpui::{
    App, Div, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement as _,
    SharedString, Styled, div, px,
};
use gpui_component::{
    ActiveTheme as _, Disableable as _, GlobalState, Icon, IconName, Sizable as _,
};

/// The smallest a control either app draws, in px: the floor for a hit
/// target. A regular control is gpui-component's medium size, 32 px.
pub const DENSE_CONTROL: f32 = 28.;

/// A control at [`DENSE_CONTROL`], for rows, headers and toolbars where the
/// regular size is too tall. Its icon and label keep the small size; its box,
/// and so its hit target, is 28 px tall and at least as wide.
pub trait Dense: gpui_component::Sizable + Styled + Sized {
    /// Sets the control to the dense size.
    #[must_use]
    fn dense(self) -> Self {
        self.small().h(px(DENSE_CONTROL)).min_w(px(DENSE_CONTROL))
    }
}

impl Dense for gpui_component::button::Button {}

/// A menu's trigger and its caret.
pub trait MenuCaret {
    /// The caret of a dense menu trigger, greyed with its label while `off`.
    /// Call it after the trigger's other children.
    ///
    /// gpui-component's own caret keeps the enabled ink on a button that is
    /// off, so an off trigger draws the same glyph as its own last child,
    /// which takes the button's ink. gpui-component spreads a trigger's
    /// content only around its own caret, so the glyph takes the free space
    /// before it, and a wide trigger's label stays put.
    #[must_use]
    fn menu_caret(self, off: bool) -> Self;
}

impl MenuCaret for gpui_component::button::Button {
    /// Draws the caret of the trigger, its own glyph when `off`.
    fn menu_caret(self, off: bool) -> Self {
        if off {
            self.child(
                div()
                    .ml_auto()
                    .debug_selector(|| "menu-caret-off".to_owned())
                    .child(Icon::new(IconName::ChevronDown).small()),
            )
        } else {
            self.dropdown_caret(true)
        }
    }
}
impl Dense for gpui_component::input::Input {}

/// A primary action that can be off, as Send is with nothing to send.
/// Off, it takes [`crate::state::disabled_primary`]'s neutral fill and
/// 3:1 grey ink in both modes, instead of gpui-component's pale accent
/// with a faded label, which reads as a broken primary. A disabled button
/// replays the caller's own fill and ink, so setting them here holds.
pub trait PrimaryAction:
    gpui_component::button::ButtonVariants + gpui_component::Disableable + Styled + Sized
{
    /// The primary look, and on only while `on`.
    #[must_use]
    fn primary_action(self, on: bool, cx: &App) -> Self {
        if on {
            return self.primary();
        }
        let (fill, ink) = crate::state::disabled_primary(cx);
        self.disabled(true)
            .bg(fill)
            .border_color(fill)
            .text_color(ink)
    }
}

impl PrimaryAction for gpui_component::button::Button {}

/// The fill and the ink of a segmented control's picked segment: a raised
/// neutral, not the accent, which stays for primary actions, focus and an
/// agent needing the user. Pair it with a check or the medium weight, so
/// the choice doesn't rest on the fill alone.
pub fn picked_segment(cx: &App) -> (gpui::Hsla, gpui::Hsla) {
    (cx.theme().secondary_active, cx.theme().foreground)
}

/// What a Popover's `offset` must be for an 8 px gap between it and its
/// trigger: gpui-component draws the popover's 1 px ring outside its box.
pub const POPOVER_OFFSET: f32 = crate::space::INLINE + 1.;

/// The sunken step a card's code or command sits on: the code block's
/// `muted` in light; in dark, where `muted` is barely a step from a raised
/// card, the page under it.
pub fn sunken(cx: &App) -> gpui::Hsla {
    if cx.theme().is_dark() {
        cx.theme().background
    } else {
        cx.theme().muted
    }
}

/// The card that asks for the user: a bordered column on the raised surface,
/// read from the theme in `cx`. Returns it empty for the caller to fill.
///
/// The fill is a step above the page in dark, where the shadow doesn't show.
pub fn attention_card(cx: &App) -> Div {
    gpui_component::v_flex()
        .gap_3()
        .p_4()
        .rounded_xl()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().popover)
        .shadow_sm()
}

/// Which sub-agent asks, for [`asker`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asker {
    /// What it is, in words.
    pub text: SharedString,
    /// The logo of the program it runs on, which the text names.
    pub mark: Mark,
}

/// The line of an [`attention_card`] that says which sub-agent asks, as
/// `asker` puts it, drawn from the theme in `cx`. Returns the line, which
/// wraps rather than cut what it names.
pub fn asker(asker: &Asker, cx: &App) -> Div {
    gpui_component::h_flex()
        .debug_selector(|| "asker".to_owned())
        .items_start()
        .gap_2()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(
            asker
                .mark
                .icon()
                .small()
                .mt(px(ASKER_ICON_DROP))
                .flex_none(),
        )
        .child(div().flex_1().min_w_0().child(asker.text.clone()))
}

/// How far [`asker`]'s icon sits under the top of its first line, in px, so
/// that the two share a middle.
const ASKER_ICON_DROP: f32 = 2.;

pub use crate::commands::{code_chip, command_chip, output_box};

/// Retry, the one way every row, notice and popover draws it: a text
/// button with no refresh icon, `busy` as its label and disabled
/// while the retry runs, `primary` when it is the main recovery. The caller
/// adds `on_click`.
pub fn retry(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    busy: Option<SharedString>,
    primary: bool,
) -> gpui_component::button::Button {
    use gpui_component::button::{Button, ButtonVariants as _};
    let button = Button::new(id).dense().disabled(busy.is_some());
    let button = if primary {
        button.primary()
    } else {
        button.outline()
    };
    button.label(busy.unwrap_or_else(|| label.into()))
}

/// A keycap's height.
pub const KEYCAP_HEIGHT: f32 = 20.;

/// A chord, or a key, as the one keycap both apps draw: `⌘J` on macOS,
/// `Ctrl+J` on Linux, in one cap, on the sunken fill. The sidebar, the
/// palette, the hints and Settings all draw their keys with it. Returns the
/// keycap for `key`, with its radius, border and colours from `cx`'s theme.
pub fn keycap(key: impl Into<SharedString>, cx: &App) -> Div {
    gpui_component::h_flex()
        .flex_none()
        .h(px(KEYCAP_HEIGHT))
        .min_w(px(KEYCAP_HEIGHT))
        .px_2()
        .justify_center()
        .rounded(cx.theme().radius * 0.5)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().secondary_foreground)
        .child(key.into())
}

/// A Question left unanswered: plain italic text behind a warning sign.
pub fn no_answer(cx: &App) -> gpui::AnyElement {
    gpui_component::h_flex()
        .gap_2()
        .text_body()
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .text_color(cx.theme().warning),
        )
        .child(
            div()
                .italic()
                .text_color(cx.theme().foreground)
                .child(msg("ui-parts-no-answer")),
        )
        .into_any_element()
}

/// A small label over a group of rows.
pub fn heading(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// Secondary text.
pub fn muted(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// The last part of `path`, or all of it when it has none, as `/` has.
#[must_use]
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// `text` cut to `most` characters with an ellipsis when it is longer.
#[must_use]
pub fn ellipsized(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(most.saturating_sub(1)).collect();
    cut.push('\u{2026}');
    cut
}

/// `element`, its presses kept from selecting text, as gpui-component's
/// buttons and inputs keep theirs.
///
/// A window selects text the way a web page does: a press no control claims
/// starts a selection, and moving the pointer carries it to the nearest
/// text, which is the Task's history. Chrome claims its presses, so a click
/// in the sidebar that moves a pixel, or a window move whose release the
/// compositor keeps, leaves the history alone.
pub fn no_text_selection<E: InteractiveElement>(element: E) -> E {
    element.on_mouse_down(MouseButton::Left, |_, _, cx| {
        GlobalState::suppress_text_selection(cx);
    })
}

/// The line and character of byte `at` of `text`, both from 0, as a text
/// field's cursor counts them. An `at` that isn't a boundary in `text`
/// counts as its end.
#[must_use]
pub fn position_of(text: &str, at: usize) -> (u32, u32) {
    let before = text.get(..at).unwrap_or(text);
    let line = before.matches('\n').count();
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count();
    (
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
    )
}

/// What follows the pointer while a row or a tab is dragged: `label` on a
/// chip, in `cx`'s theme. Returns the chip.
pub fn drag_chip(label: SharedString, cx: &App) -> Div {
    div()
        .max_w(px(220.))
        .px_2()
        .py_1()
        .rounded_md()
        .truncate()
        .text_body()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .shadow_md()
        .child(label)
}

#[cfg(test)]
mod tests {
    use gpui::base::{Root, TextSelection};
    use gpui::{
        AppContext as _, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement as _,
        Render, Styled as _, TestAppContext, Window, div, point, px,
    };
    use gpui_component::text::{TextView, TextViewState};
    use gpui_component::v_flex;

    use super::{no_text_selection, position_of};

    #[test]
    fn positions_count_lines_and_characters() {
        assert_eq!(position_of("", 0), (0, 0));
        assert_eq!(position_of("ab\ncd", 4), (1, 1));
        assert_eq!(position_of("ü\nüx", "ü\nüx".len()), (1, 2));
    }

    /// Two dense buttons, one with a label and one with only an icon, each
    /// in a box the size it takes.
    struct DenseButtons;

    impl Render for DenseButtons {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            use gpui_component::IconName;
            use gpui_component::button::Button;

            use gpui::InteractiveElement as _;

            use super::Dense as _;
            gpui_component::h_flex()
                .items_start()
                .child(
                    div()
                        .flex_none()
                        .debug_selector(|| "labelled".to_owned())
                        .child(Button::new("labelled").label("Open").dense()),
                )
                .child(
                    div()
                        .flex_none()
                        .debug_selector(|| "icon".to_owned())
                        .child(Button::new("icon").icon(IconName::Close).dense()),
                )
        }
    }

    #[gpui::test]
    fn a_dense_control_is_never_under_the_floor(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| DenseButtons);
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        for name in ["labelled", "icon"] {
            let bounds = cx.debug_bounds(name).unwrap();
            assert!(
                bounds.size.height >= px(super::DENSE_CONTROL),
                "{name}: {bounds:?}"
            );
            assert!(
                bounds.size.width >= px(super::DENSE_CONTROL),
                "{name}: {bounds:?}"
            );
        }
    }

    /// A strip of chrome over a line of selectable text, as the Task's
    /// header sits over its history.
    struct Chrome {
        claims_presses: bool,
        history: Entity<TextViewState>,
    }

    impl Render for Chrome {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let strip = div().h(px(40.)).w_full();
            let strip = if self.claims_presses {
                no_text_selection(strip)
            } else {
                strip
            };
            v_flex().size_full().child(strip).child(
                div()
                    .h(px(40.))
                    .child(TextView::new(&self.history).selectable(true)),
            )
        }
    }

    /// Presses the strip, drags past the end of the text and lets go, then
    /// returns what the window has selected.
    fn drag_from_the_strip_into_the_text(claims_presses: bool, cx: &mut TestAppContext) -> String {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let history = cx.new(|cx| TextViewState::markdown("Hello from the history", cx));
            let view = cx.new(|_| Chrome {
                claims_presses,
                history,
            });
            Root::new(view, window, cx)
        });
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });
        };
        cx.run_until_parked();
        draw(cx);
        cx.simulate_mouse_down(
            point(px(10.), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        // Into the text, then past its end.
        let end = point(px(300.), px(60.));
        for to in [point(px(20.), px(60.)), end] {
            cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
            draw(cx);
        }
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        draw(cx);
        cx.update(TextSelection::selected_text)
    }

    #[gpui::test]
    fn a_drag_from_unclaimed_space_selects_the_text_below(cx: &mut TestAppContext) {
        let selected = drag_from_the_strip_into_the_text(false, cx);
        assert!(selected.contains("Hello"), "selected {selected:?}");
    }

    #[gpui::test]
    fn a_drag_from_chrome_that_claims_its_presses_selects_nothing(cx: &mut TestAppContext) {
        assert_eq!(drag_from_the_strip_into_the_text(true, cx), "");
    }
}
