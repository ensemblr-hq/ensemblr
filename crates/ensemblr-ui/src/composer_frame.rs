//! The composer's frame both apps draw (Concierge's, ADR 0119): a raised
//! surface a step lighter than the history under it, rounded, on a 1 px
//! edge and a small shadow, with the field and its toolbar inside. The
//! toolbar's groups sit [`GROUP_GAP`] apart, their controls
//! [`CONTROL_GAP`] apart, every control at the default button size. Under
//! the frame a quiet line of [`quiet`] buttons in muted ink says where the
//! chat works, its groups split by a [`line_rule`].

use gpui::{App, Div, FontWeight, InteractiveElement as _, ParentElement as _, Styled as _, div};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, v_flex};

use crate::words::msg;
use ensemblr_lang::Msg;

use crate::state::Fill;
use crate::type_ramp::TypeRamp as _;

/// What the frame says while files are dragged over it.
pub const DROP: Msg = msg("ui-composer-drop");

/// The room between two controls of one toolbar group, in px.
pub const CONTROL_GAP: f32 = crate::space::TIGHT;

/// The room between two toolbar groups, such as what goes in and how it
/// runs, in px.
pub const GROUP_GAP: f32 = crate::space::STACK;

/// The hairline between two toolbar groups, [`GROUP_GAP`] from each: a
/// 1 px rule as tall as an icon, in the border's ink.
#[must_use]
pub fn group_rule(cx: &App) -> Div {
    div()
        .flex_none()
        .w(gpui::px(1.))
        .h(gpui::px(crate::icon_size::ROW))
        .bg(cx.theme().border)
}

/// How tall the hairline between the quiet line's groups is: a control's
/// text, not its whole height.
const LINE_RULE_HEIGHT: f32 = 14.;

/// `button` as a ghost in muted ink, for the quiet line under the frame
/// (Concierge's Task context): it reads as the line's text until the
/// pointer is on it.
#[must_use]
pub fn quiet(button: Button, cx: &App) -> Button {
    let theme = cx.theme();
    button.custom(
        ButtonCustomVariant::new(cx)
            .foreground(theme.muted_foreground)
            .hover(Fill::Quiet.color(cx))
            .active(Fill::QuietPressed.color(cx)),
    )
}

/// The hairline between two groups of the quiet line under the frame, so
/// what the chat may do and where it works read apart.
#[must_use]
pub fn line_rule(cx: &App) -> Div {
    div()
        .flex_none()
        .w(gpui::px(1.))
        .h(gpui::px(LINE_RULE_HEIGHT))
        .bg(cx.theme().border)
}

/// Whether the toolbar's last button is Stop rather than Send: Send and
/// Stop share one icon-only button, which stops a `running` turn only
/// while there is no `draft` (typed text, an attachment, or a message
/// still on its way). With a draft it sends, so a follow-up still goes
/// out mid-turn.
#[must_use]
pub const fn shows_stop(running: bool, draft: bool) -> bool {
    running && !draft
}

/// The frame: the raised surface, its edge, radius, shadow and padding.
/// The app adds its id, its drop target and its children.
#[must_use]
pub fn frame(cx: &App) -> Div {
    v_flex()
        .relative()
        .rounded_xl()
        .border_1()
        .border_color(cx.theme().input)
        // The raised surface, as the cards that ask above it.
        .bg(cx.theme().popover)
        .shadow_sm()
        .p_2()
        .gap_1()
}

/// The cue a drag of `T` (files, say) shows over the frame: a dashed
/// outline in the app's accent mark and [`DROP`] on the frame's own
/// surface, covering what the frame holds. It stays transparent until
/// such a drag is over it, or while `lit` (the scenes). Add it last, so it
/// paints over the field; it takes no clicks.
///
/// Its surface is opaque: the draft, the toolbar and Send hide behind the
/// words until the drop lands, so nothing reads as clickable under it.
#[must_use]
pub fn drop_cue<T: 'static>(lit: bool, cx: &App) -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_xl()
        .border_2()
        .border_dashed()
        .border_color(crate::theme::accent_mark(cx))
        .bg(cx.theme().popover)
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .text_color(crate::theme::accent_text(cx))
        .child(DROP)
        .opacity(if lit { 1. } else { 0. })
        .drag_over::<T>(|style, _, _, _| style.opacity(1.))
}

#[cfg(test)]
mod tests {
    use super::shows_stop;

    #[test]
    fn stop_takes_sends_place_only_while_a_turn_runs_with_nothing_to_send() {
        assert!(shows_stop(true, false));
        assert!(!shows_stop(true, true), "a draft mid-turn still sends");
        assert!(!shows_stop(false, false));
        assert!(!shows_stop(false, true));
    }
}
