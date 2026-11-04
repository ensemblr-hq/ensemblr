//! Small pieces the views share: the card that asks for something, keycaps,
//! headings, muted text, the icon for each tool, a path's file name, and
//! chrome that keeps its presses from selecting text.

use std::path::Path;

use gpui::{
    App, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement as _,
    SharedString, Styled, div, px, rems,
};
use gpui_component::{ActiveTheme as _, GlobalState, Icon, IconName};

/// The size of the smallest text a view sets, in rems: metadata, notes,
/// hints, small labels and code in a card. At the 15 px UI size it is about
/// 12 px, where gpui's `text_xs` read at 11 px.
pub const SMALL_TEXT: f32 = 0.8125;

/// [`SMALL_TEXT`] on any element, in place of `text_xs`.
pub trait SmallText: Styled + Sized {
    /// Sets the element's text at [`SMALL_TEXT`].
    #[must_use]
    fn text_small(self) -> Self {
        self.text_size(rems(SMALL_TEXT))
    }
}

impl<T: Styled> SmallText for T {}

/// The frame of a card that asks the user for something, above the
/// composer: a permission request or Claude's Questions. It is the
/// composer's neutral surface, so the two read as one place to answer in;
/// the accent is left to what the user acts on inside it.
pub fn attention_card(cx: &App) -> gpui::Div {
    gpui_component::v_flex()
        .gap_3()
        .p_4()
        .rounded_xl()
        .border_1()
        .border_color(cx.theme().border)
        // The raised surface: a step above the page in dark, where the
        // shadow doesn't show.
        .bg(cx.theme().popover)
        .shadow_sm()
}

/// A key as a small keycap, for the hints that say which keys do what.
pub fn keycap(key: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .px_1()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().foreground)
        .child(key.into())
}

/// A Question left unanswered: plain italic text behind a warning sign.
pub fn no_answer(cx: &App) -> gpui::AnyElement {
    gpui_component::h_flex()
        .gap_1p5()
        .text_sm()
        .child(
            Icon::new(IconName::TriangleAlert)
                .size(px(13.))
                .text_color(cx.theme().warning),
        )
        .child(
            div()
                .italic()
                .text_color(cx.theme().foreground)
                .child("No answer"),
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
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// The icon a tool call shows.
#[must_use]
pub fn tool_icon(tool: &str) -> IconName {
    match tool {
        "Bash" | "BashOutput" | "KillShell" => IconName::SquareTerminal,
        "Read" | "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => IconName::FileText,
        "Glob" | "Grep" => IconName::Search,
        "WebFetch" | "WebSearch" => IconName::Globe,
        "Task" | "Agent" => IconName::Bot,
        "TodoWrite" => IconName::CircleCheck,
        tool if tool.starts_with("mcp__") => IconName::Cpu,
        _ => IconName::Asterisk,
    }
}

/// The last part of `path`, or all of it when it has none, as `/` has.
#[must_use]
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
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

#[cfg(test)]
mod tests {
    use gpui::base::{Root, TextSelection};
    use gpui::{
        AppContext as _, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement as _,
        Render, Styled as _, TestAppContext, Window, div, point, px,
    };
    use gpui_component::text::{TextView, TextViewState};
    use gpui_component::v_flex;

    use super::no_text_selection;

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
