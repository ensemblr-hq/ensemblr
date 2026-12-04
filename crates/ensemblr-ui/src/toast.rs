//! Toasts a window keeps up while their state lasts: drawn from a model on
//! every render, at the top right of the content they float over, so
//! nothing under them moves (the design language's Toast row, §2.9 level 3).
//! A page that fills the window with controls has a [`tray`] under it
//! instead.
//!
//! gpui-component's `Notification` suits a one-off message. A toast that
//! mirrors a live model is drawn here instead: it appears, changes and goes
//! with the model, never twice, with no list of pushed ids to keep in step.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, ElementId, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Pixels, Styled, div, ease_out_quint, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, ThemeStyled as _, h_flex, v_flex,
};

use crate::parts::Dense as _;
use crate::tooltip::Tipped as _;
use crate::type_ramp::TypeRamp as _;

/// A toast's width where the window has room for it.
pub const WIDTH: f32 = 360.;

/// How far a toast sits from the edges of the content it floats over.
pub const INSET: f32 = crate::space::CARD;

/// How long a toast takes to fade in.
const ENTER: Duration = Duration::from_millis(140);

/// How a toast's mark reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Information: the info mark in the muted ink.
    Info,
    /// Something the user should see to: the warning mark in its colour.
    Attention,
}

/// One toast's content: its mark, a title, an optional body, one action and
/// a close button.
pub struct Toast {
    /// The id its element and its fade keep while it is up.
    pub id: &'static str,
    /// The mark beside the title.
    pub tone: Tone,
    /// The first line, at 13/500.
    pub title: String,
    /// What follows the title, at 12 in the muted ink.
    pub body: Option<String>,
    /// The one action, under the text.
    pub action: Option<AnyElement>,
    /// The close button with its click; the toast gives it its icon and tip.
    pub close: Option<(Button, &'static str)>,
}

impl std::fmt::Debug for Toast {
    /// Writes the toast's id, tone and text into `f`; its elements stay out.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Toast")
            .field("id", &self.id)
            .field("tone", &self.tone)
            .field("title", &self.title)
            .field("body", &self.body)
            .finish_non_exhaustive()
    }
}

impl Toast {
    /// Draws the toast with the theme `cx` holds: raised and opaque,
    /// `radius.lg`, at most [`WIDTH`] wide, fading in over [`ENTER`] the
    /// first time it is drawn. Returns the card, to put in a [`stack`].
    #[must_use]
    pub fn render(self, cx: &App) -> AnyElement {
        let id = self.id;
        let mark = match self.tone {
            Tone::Info => Icon::new(IconName::Info).text_color(cx.theme().muted_foreground),
            Tone::Attention => Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning),
        };
        let card = crate::chrome::overlay(div().popover_style(cx), cx)
            .id(id)
            .debug_selector(move || id.to_owned())
            .occlude()
            .w(px(WIDTH))
            .max_w_full()
            .rounded(cx.theme().radius_lg)
            .pl_4()
            .pr_2()
            .py_2()
            .child(
                h_flex()
                    .items_start()
                    .gap_3()
                    .child(
                        h_flex()
                            .flex_none()
                            .mt_1()
                            .h(px(crate::type_ramp::BODY.line))
                            .child(mark.small()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .py_1()
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(self.title),
                            )
                            .children(self.body.map(|body| {
                                div()
                                    .text_small()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(body)
                            }))
                            .children(self.action.map(|action| h_flex().pt_2().child(action))),
                    )
                    .children(self.close.map(|(close, tip)| {
                        div()
                            .flex_none()
                            .debug_selector(move || format!("{id}-close"))
                            .child(
                                close
                                    .ghost()
                                    .dense()
                                    .icon(IconName::Close)
                                    .accessibility_label(tip)
                                    .tip(tip),
                            )
                    })),
            );
        card.with_animation(
            ElementId::from((ElementId::from(id), "enter")),
            Animation::new(ENTER).with_easing(ease_out_quint()),
            Styled::opacity,
        )
        .into_any_element()
    }
}

/// Lays `toasts`, oldest first, in a tray of their own at the bottom right,
/// `right` further in from the window's edge, under a page that holds
/// controls from edge to edge, such as Settings or a full-window review. The
/// page above gives up the tray's height, so a toast covers none of it, at
/// any scroll. Toasts that fit side by side share a line. Returns nothing
/// when there is no toast.
#[must_use]
pub fn tray(right: Pixels, toasts: Vec<AnyElement>) -> Option<AnyElement> {
    (!toasts.is_empty()).then(|| {
        h_flex()
            .debug_selector(|| "toast-tray".to_owned())
            .flex_none()
            .flex_wrap()
            .justify_end()
            .items_end()
            .gap_2()
            .pl(px(INSET))
            .pr(right + px(INSET))
            .py(px(INSET))
            .children(toasts)
            .into_any_element()
    })
}

/// Stacks `toasts`, oldest first, at the top right of the nearest
/// positioned parent, [`INSET`] inside what it keeps clear there: `top`
/// under the parent's upper edge, the fixed header of the view below it
/// (a tab strip, a toolbar), and `right` inside its right edge, such as the
/// panel's inset from the window. Under the header only content that
/// scrolls lies, so a toast that stays up covers no composer, dock or
/// header control; the bottom right can't promise that, since a composer
/// grows as the user types. The stack
/// itself takes no clicks; each toast does. Returns nothing when there is
/// no toast.
#[must_use]
pub fn stack(top: Pixels, right: Pixels, toasts: Vec<AnyElement>) -> Option<AnyElement> {
    (!toasts.is_empty()).then(|| {
        v_flex()
            .absolute()
            .left(px(INSET))
            .right(right + px(INSET))
            .top(top + px(INSET))
            .items_end()
            .gap_2()
            .children(toasts)
            .into_any_element()
    })
}
