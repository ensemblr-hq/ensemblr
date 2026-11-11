//! The colours a control takes as the user reaches it, in both apps: under
//! the pointer, pressed, selected, selected under the pointer, on the
//! keyboard, turned off, and about to destroy something. Concierge's
//! controls set them (the owner's reference); Ensemblr's draw the same, so
//! the two apps can't drift apart.
//!
//! Every fill is [`theme::selected_fill`], the sidebar's see-through ink, at
//! a [`Fill::strength`]. Laid over any surface (the chrome, the panel, a
//! card, a popover, the composer) it is the same step off that surface,
//! where an opaque grey would vanish on one and shout on another:
//!
//! - [`Fill::Quiet`]: the hover of what is never selected, such as a
//!   disclosure line, a link row, a card that opens something, a chip or a
//!   quiet ghost control. Concierge's timeline lines and Settings rows.
//! - [`Fill::Hover`]: the hover of what can be selected, such as a nav row,
//!   a list or menu row, a tab or a Board card. Concierge's Task list.
//! - [`Fill::Selected`]: the one selected, which keeps it under the
//!   pointer ([`Fill::SelectedHover`]), as Concierge's Task list does.
//! - [`Fill::Pressed`]: what can be selected, held down. Concierge's rows
//!   have no press of their own; it takes the selected strength, the step
//!   past hover the Task list makes.
//! - [`Fill::QuietPressed`]: a quiet control held down, Concierge's quiet
//!   ghost button's press.
//!
//! On the chrome a fill is painted opaque, laid on the sidebar's colour
//! ([`Fill::on_sidebar`]), since the translucent sidebar can swallow a
//! see-through one.
//!
//! A toggle that is on is [`lit`] in the accent. The keyboard's ring is
//! [`focus_ring`], from the accent. A control that
//! can't act now is drawn at [`DISABLED_OPACITY`]. A control that closes or
//! destroys turns [`danger_hover`] under the pointer; a ghost one in the
//! danger ink keeps the neutral fills, as Concierge's Never ask button keeps
//! them in the warning ink; a quiet one, neutral at rest, takes
//! [`danger_tint`] under the pointer.
//!
//! gpui-component's own buttons, switches, checkboxes, radios, inputs and
//! segmented controls take their states from the theme's keys, which both
//! looks share; nothing here redraws them.

use gpui::{App, Hsla};
use gpui_component::ActiveTheme as _;

use crate::theme;

/// What a control is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// Under the pointer, on what is never selected.
    Quiet,
    /// A quiet control held down.
    QuietPressed,
    /// Under the pointer, on what can be selected.
    Hover,
    /// Held down, on what can be selected.
    Pressed,
    /// The selected one.
    Selected,
    /// The selected one under the pointer: unchanged.
    SelectedHover,
}

/// How strong [`Fill::Quiet`] is, as a share of the selected fill: on the
/// panel it draws what Concierge's half-strength muted fill drew.
pub const QUIET_ALPHA: f32 = 0.28;

impl Fill {
    /// Every state, quietest first.
    pub const ALL: [Self; 6] = [
        Self::Quiet,
        Self::QuietPressed,
        Self::Hover,
        Self::Pressed,
        Self::Selected,
        Self::SelectedHover,
    ];

    /// How much of [`theme::selected_fill`] the fill takes.
    #[must_use]
    pub const fn strength(self) -> f32 {
        match self {
            Self::Quiet => QUIET_ALPHA,
            Self::QuietPressed | Self::Hover => theme::HOVER_ALPHA,
            Self::Pressed | Self::Selected | Self::SelectedHover => 1.,
        }
    }

    /// The fill, see-through, for any surface.
    #[must_use]
    pub fn color(self, cx: &App) -> Hsla {
        theme::selected_fill(cx).opacity(self.strength())
    }

    /// The fill laid on `base` as one opaque colour, for a part that must
    /// not show what is behind it, or that replaces a fill of its own.
    #[must_use]
    pub fn on(self, base: Hsla, cx: &App) -> Hsla {
        laid(base, self.color(cx), theme::look(cx))
    }

    /// The fill laid on the sidebar as the chrome paints it, opaque: what
    /// every fill on the chrome paints, since the translucent sidebar can
    /// swallow a see-through one ([`crate::nav_row::on_sidebar`], which
    /// lays a see-through chrome on white so a Dark fill reads above the
    /// blur). Offscreen the chrome is opaque, so renders don't change.
    #[must_use]
    pub fn on_sidebar(self, cx: &App) -> Hsla {
        crate::nav_row::on_sidebar(self.color(cx), cx)
    }
}

/// `fill` laid on `base` as one opaque colour, in `look`'s hue. Concierge's
/// keeps the warm grey its surfaces give it. Ensemblr's is a neutral grey of
/// the same lightness: its chrome shows the cool desktop through the blur,
/// and a fill that took the warm base's hue read grey-brown on it.
#[must_use]
pub fn laid(base: Hsla, fill: Hsla, look: theme::Look) -> Hsla {
    let laid = Hsla { a: 1., ..base }.blend(fill);
    match look {
        theme::Look::Concierge => laid,
        theme::Look::Ensemblr => Hsla { s: 0., ..laid },
    }
}

/// How strong the accent is behind a toggle that is on, such as Plan and
/// AFK, and behind a tag that needs the user: Concierge's attention tag's.
pub const LIT_ALPHA: f32 = 0.14;

/// The fill of a toggle that is on: the app's accent at [`LIT_ALPHA`]. It
/// stays under the pointer and pressed, as a selected row's does.
#[must_use]
pub fn lit(cx: &App) -> Hsla {
    theme::accent(cx).opacity(LIT_ALPHA)
}

/// `button` as a toggle that is `on` or off: pressed to assistive
/// technology while on, and on, [`lit`], its icon in the accent on the lit
/// fill, which stays under the pointer and pressed, as a selected row's
/// does. Plan and AFK in the composer, Wrap and Show hidden on the code
/// surface.
#[must_use]
pub fn toggle(
    button: gpui_component::button::Button,
    on: bool,
    cx: &App,
) -> gpui_component::button::Button {
    use gpui_component::button::{ButtonCustomVariant, ButtonVariants as _};
    let button = button.toggled(on);
    let Some((fill, ink)) = toggle_colors(on, cx) else {
        return button;
    };
    let variant = ButtonCustomVariant::new(cx)
        .color(fill)
        .hover(fill)
        .active(fill)
        .foreground(ink);
    gpui::Styled::bg(button.custom(variant), fill)
}

/// The fill and the ink of a [`toggle`] that is `on`: [`lit`] and the
/// accent's text; off, it keeps its own variant's.
#[must_use]
pub fn toggle_colors(on: bool, cx: &App) -> Option<(Hsla, Hsla)> {
    on.then(|| (lit(cx), theme::accent_text(cx)))
}

/// The ring a control wears while the keyboard is on it: the theme's ring,
/// which follows the app's accent.
#[must_use]
pub fn focus_ring(cx: &App) -> Hsla {
    cx.theme().ring
}

/// How opaque a control that can't act now is drawn: Concierge's
/// unconnected Automation rows'.
pub const DISABLED_OPACITY: f32 = 0.5;

/// The fill and the ink of a primary action that can't act now, such as
/// Send with nothing to send, in both looks and both modes: a neutral
/// fill, the plain button's `secondary`, and the 3:1 control grey
/// ([`theme::control_edge`]) for its label and icon. gpui-component's own
/// off primary is the accent at 15% with a faded label, which reads as a
/// broken primary rather than as off.
#[must_use]
pub fn disabled_primary(cx: &App) -> (Hsla, Hsla) {
    (cx.theme().secondary, theme::control_edge(cx))
}

/// What a primary action that can act draws: its fill at rest, under the
/// pointer and pressed, and its label in all three. Hovered and pressed it
/// keeps the accent, a step lighter or darker (the theme's
/// `primary.hover` and `primary.active`, which gpui-component's primary
/// `Button` takes), and its label, so it never reads as the neutral
/// [`disabled_primary`]. Never a quiet [`Fill`].
#[must_use]
pub fn primary_fills(cx: &App) -> PrimaryFills {
    let theme = cx.theme();
    PrimaryFills {
        rest: theme.button_primary,
        hover: theme.button_primary_hover,
        pressed: theme.button_primary_active,
        ink: theme.button_primary_foreground,
    }
}

/// [`primary_fills`]' colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrimaryFills {
    /// At rest.
    pub rest: Hsla,
    /// Under the pointer.
    pub hover: Hsla,
    /// Held down.
    pub pressed: Hsla,
    /// The label, in every state.
    pub ink: Hsla,
}

/// The fill and the ink of a control that closes or destroys, under the
/// pointer: the danger fill, as the window's Close takes it.
#[must_use]
pub fn danger_hover(cx: &App) -> (Hsla, Hsla) {
    (cx.theme().danger, cx.theme().danger_foreground)
}

/// The fills of a quiet control that destroys, such as a list row's
/// Delete, which rests neutral among its neighbours: the danger colour's
/// [`tint`]. Its label keeps its ink.
#[must_use]
pub fn danger_tint(cx: &App) -> DangerTint {
    tint(cx.theme().danger)
}

/// The fills of a quiet control drawn in a hue of its own, such as the PR
/// band's controls in their state's ink: under the pointer `hue` at the
/// [`LIT_ALPHA`] a lit toggle takes the accent at, and pressed at twice
/// that, so the press reads past the hover as [`Fill::QuietPressed`] does
/// past [`Fill::Quiet`].
#[must_use]
pub fn tint(hue: Hsla) -> Tint {
    Tint {
        hover: hue.opacity(LIT_ALPHA),
        pressed: hue.opacity(LIT_ALPHA * 2.),
    }
}

/// [`tint`]'s two fills.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    /// Under the pointer.
    pub hover: Hsla,
    /// Held down.
    pub pressed: Hsla,
}

/// [`danger_tint`]'s two fills.
pub type DangerTint = Tint;

/// How much of the ink the neutral primary keeps under the pointer, and
/// pressed (shadcn's `bg-primary/90`).
const NEUTRAL_HOVER: f32 = 0.9;
const NEUTRAL_PRESSED: f32 = 0.8;

/// What the neutral primary draws, the primary on a tinted band or banner
/// where the accent would sit on a tint: the ink fills it under a label
/// in the surface's colour (Ensemblr 0.2's shadcn primary), a step
/// lighter under the pointer and another pressed.
#[must_use]
pub fn neutral_primary_fills(cx: &App) -> PrimaryFills {
    let theme = cx.theme();
    PrimaryFills {
        rest: theme.foreground,
        hover: theme.foreground.opacity(NEUTRAL_HOVER),
        pressed: theme.foreground.opacity(NEUTRAL_PRESSED),
        ink: theme.background,
    }
}

#[cfg(test)]
mod tests;
