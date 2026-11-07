//! The states sheet both apps render (`states-sheet`): every control type
//! down the side, each in rest, hover, pressed, selected, selected under
//! the pointer, on the keyboard and turned off across, each band on the
//! surface that control sits on. A render can't hold the pointer over
//! thirty controls at once, so each cell draws its state as the control
//! draws it: the fills from [`crate::state`], gpui-component's own from
//! the theme's button keys. A dash marks a state the control doesn't have.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::radio::Radio;
use gpui_component::switch::Switch;
use gpui_component::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, ThemeStyled as _, h_flex, v_flex,
};

use crate::parts::PrimaryAction as _;
use crate::space;
use crate::state::{self, Fill};
use crate::type_ramp::TypeRamp as _;

/// The states across the sheet.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    Rest,
    Hover,
    Pressed,
    Selected,
    SelectedHover,
    Focus,
    Disabled,
}

impl Shown {
    const ALL: [Self; 7] = [
        Self::Rest,
        Self::Hover,
        Self::Pressed,
        Self::Selected,
        Self::SelectedHover,
        Self::Focus,
        Self::Disabled,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Rest => "Rest",
            Self::Hover => "Hover",
            Self::Pressed => "Pressed",
            Self::Selected => "Selected",
            Self::SelectedHover => "Selected, hover",
            Self::Focus => "Focus",
            Self::Disabled => "Disabled",
        }
    }
}

/// The surface a control's band sits on.
#[derive(Clone, Copy)]
enum On {
    Chrome,
    Popover,
    Panel,
}

/// The control types down the sheet.
#[derive(Clone, Copy)]
enum Control {
    NavRow,
    MenuRow,
    QuietRow,
    Tab,
    Card,
    Chip,
    Ghost,
    Icon,
    Primary,
    DangerGhost,
    Close,
    Lit,
    Switch,
    Checkbox,
    Radio,
    Link,
    Overlay,
}

impl Control {
    const ALL: [Self; 17] = [
        Self::NavRow,
        Self::MenuRow,
        Self::QuietRow,
        Self::Tab,
        Self::Card,
        Self::Chip,
        Self::Ghost,
        Self::Icon,
        Self::Primary,
        Self::DangerGhost,
        Self::Close,
        Self::Lit,
        Self::Switch,
        Self::Checkbox,
        Self::Radio,
        Self::Link,
        Self::Overlay,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::NavRow => "Nav row",
            Self::MenuRow => "Menu or list row",
            Self::QuietRow => "Line or Settings row",
            Self::Tab => "Tab",
            Self::Card => "Card",
            Self::Chip => "Chip",
            Self::Ghost => "Ghost button",
            Self::Icon => "Icon button",
            Self::Primary => "Primary button",
            Self::DangerGhost => "Danger ghost",
            Self::Close => "Window control",
            Self::Lit => "Toggle",
            Self::Switch => "Switch",
            Self::Checkbox => "Checkbox",
            Self::Radio => "Radio",
            Self::Link => "Link",
            Self::Overlay => "Menu or popover",
        }
    }

    const fn on(self) -> On {
        match self {
            Self::NavRow | Self::Close => On::Chrome,
            Self::MenuRow => On::Popover,
            _ => On::Panel,
        }
    }

    /// Whether it can be selected; a quiet one never is.
    const fn selects(self) -> bool {
        !matches!(
            self,
            Self::QuietRow
                | Self::Chip
                | Self::DangerGhost
                | Self::Close
                | Self::Link
                | Self::Overlay
        )
    }
}

/// The sheet.
#[derive(Debug)]
pub struct StatesSheet;

impl Render for StatesSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let theme = cx.theme();
        let header = band(None, cx).children(Shown::ALL.map(|shown| {
            cell_box()
                .text_small()
                .text_color(theme.muted_foreground)
                .child(shown.label())
                .into_any_element()
        }));
        v_flex()
            .size_full()
            .p(px(space::STACK))
            .gap(px(2.))
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(header)
            .children(Control::ALL.map(|control| {
                band(Some(control), cx).children(
                    Shown::ALL
                        .into_iter()
                        .enumerate()
                        .map(|(index, shown)| cell(control, shown, index, cx)),
                )
            }))
    }
}

/// The width of the column naming each control.
const LABEL: f32 = 136.;

/// A row of the sheet, on `control`'s surface, its name first.
fn band(control: Option<Control>, cx: &App) -> Div {
    let theme = cx.theme();
    let surface = match control.map(Control::on) {
        Some(On::Chrome) => Some(Hsla {
            a: 1.,
            ..theme.sidebar
        }),
        Some(On::Popover) => Some(theme.popover),
        Some(On::Panel) | None => None,
    };
    h_flex()
        .h(px(30.))
        .flex_none()
        .px(px(space::TIGHT))
        .gap(px(space::TIGHT))
        .rounded_md()
        .when_some(surface, gpui::Styled::bg)
        .child(
            div()
                .w(px(LABEL))
                .flex_none()
                .text_small()
                .text_color(theme.muted_foreground)
                .truncate()
                .children(control.map(Control::label)),
        )
}

fn cell_box() -> Div {
    h_flex().flex_1().min_w_0().h_full().items_center()
}

/// A dash: the control has no such state.
fn none(cx: &App) -> AnyElement {
    cell_box()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child("–")
        .into_any_element()
}

/// The keyboard's ring around `element`, as `crate::focus` draws it.
fn ringed(element: Div, cx: &App) -> Div {
    element.relative().child(
        div()
            .absolute()
            .inset_0()
            .rounded_md()
            .border_2()
            .border_color(state::focus_ring(cx)),
    )
}

/// The fill a token-drawn control takes in `shown`, if any.
fn token_fill(control: Control, shown: Shown) -> Option<Fill> {
    let quiet = !control.selects();
    match shown {
        Shown::Hover if quiet => Some(Fill::Quiet),
        Shown::Pressed if quiet => Some(Fill::QuietPressed),
        Shown::Hover => Some(Fill::Hover),
        Shown::Pressed => Some(Fill::Pressed),
        Shown::Selected => Some(Fill::Selected),
        Shown::SelectedHover => Some(Fill::SelectedHover),
        Shown::Rest | Shown::Focus | Shown::Disabled => None,
    }
}

fn cell(control: Control, shown: Shown, index: usize, cx: &App) -> AnyElement {
    let selected_state = matches!(shown, Shown::Selected | Shown::SelectedHover);
    if selected_state && !control.selects() {
        return none(cx);
    }
    let id = SharedString::from(format!("sheet-{}-{index}", control.label()));
    let element: AnyElement = match control {
        Control::NavRow | Control::MenuRow | Control::QuietRow | Control::Tab => {
            drawn(control, shown, cx).into_any_element()
        }
        Control::Card => drawn(control, shown, cx)
            .h(px(26.))
            .border_1()
            .border_color(cx.theme().border)
            .rounded_lg()
            .into_any_element(),
        Control::Chip => drawn(control, shown, cx).rounded_full().into_any_element(),
        Control::Ghost | Control::Icon | Control::Primary | Control::DangerGhost | Control::Lit => {
            button(control, shown, id, cx)
        }
        Control::Close => close(shown, cx),
        Control::Switch => {
            let checked = selected_state;
            Switch::new(id)
                .checked(checked)
                .disabled(shown == Shown::Disabled)
                .into_any_element()
        }
        Control::Checkbox => Checkbox::new(id)
            .checked(selected_state)
            .disabled(shown == Shown::Disabled)
            .into_any_element(),
        Control::Radio => Radio::new(id)
            .checked(selected_state)
            .disabled(shown == Shown::Disabled)
            .into_any_element(),
        Control::Link => link(shown, cx),
        Control::Overlay => return overlay(shown, cx),
    };
    let held = cell_box().child(element);
    match shown {
        Shown::Focus => cell_box()
            .child(ringed(div().p(px(2.)).child(held), cx))
            .into_any_element(),
        // An off primary draws its own neutral look, not a faded accent.
        Shown::Disabled if matches!(control, Control::Primary) => held.into_any_element(),
        Shown::Disabled => held.opacity(state::DISABLED_OPACITY).into_any_element(),
        _ => held.into_any_element(),
    }
}

/// A row, tab, card or chip drawn by the apps themselves: its fill from
/// [`crate::state`].
fn drawn(control: Control, shown: Shown, cx: &App) -> Div {
    let selected = matches!(shown, Shown::Selected | Shown::SelectedHover);
    let words = match control {
        Control::Tab => "Session",
        Control::Card => "Open",
        Control::Chip => "notes.md",
        _ => "Workspace",
    };
    h_flex()
        .h(px(26.))
        .w_full()
        .px(px(space::INLINE))
        .rounded_md()
        .text_body()
        .relative()
        .when(selected, |row| row.font_weight(FontWeight::MEDIUM))
        .when_some(token_fill(control, shown), |row, fill| {
            row.bg(fill.color(cx))
        })
        .when(selected && matches!(control, Control::NavRow), |row| {
            row.child(crate::nav_row::selected_mark(cx))
        })
        .child(div().truncate().child(words))
}

/// gpui-component's button, in `shown` as its theme draws it: the hover
/// and press it would take under the pointer, set as its fill here.
fn button(control: Control, shown: Shown, id: SharedString, cx: &App) -> AnyElement {
    let theme = cx.theme();
    // A ghost button's hover, as gpui-component draws it.
    let ghost_hover = if theme.is_dark() {
        theme.accent.opacity(0.5)
    } else {
        theme.accent
    };
    let base = match control {
        Control::Icon | Control::Lit => Button::new(id).icon(IconName::Map),
        Control::Primary => Button::new(id).label("Merge"),
        Control::DangerGhost => Button::new(id).label("Delete"),
        _ => Button::new(id).label("Refresh"),
    };
    // The cell's state held still: its fill at rest, under the pointer and
    // pressed alike, or a custom variant lightens and darkens it again.
    let custom = |fill: Hsla, ink: Hsla| {
        ButtonCustomVariant::new(cx)
            .color(fill)
            .hover(fill)
            .active(fill)
            .foreground(ink)
    };
    let button = match (control, shown) {
        // The primary look with its hover or press fill set on it, as the
        // button takes under the pointer: a custom variant fades the
        // accent.
        (Control::Primary, Shown::Hover) => base.primary().bg(state::primary_fills(cx).hover),
        (Control::Primary, Shown::Pressed) => base.primary().bg(state::primary_fills(cx).pressed),
        (Control::Primary, Shown::Disabled) => base.primary_action(false, cx),
        (Control::Primary, _) => base.primary(),
        (Control::DangerGhost, Shown::Hover) => {
            base.custom(custom(Fill::Quiet.color(cx), theme.danger))
        }
        (Control::DangerGhost, Shown::Pressed) => {
            base.custom(custom(Fill::QuietPressed.color(cx), theme.danger))
        }
        (Control::DangerGhost, _) => base.custom(custom(gpui::transparent_black(), theme.danger)),
        (Control::Lit, Shown::Selected | Shown::SelectedHover) => {
            base.custom(custom(state::lit(cx), crate::theme::accent_text(cx)))
        }
        (_, Shown::Hover) => base.custom(custom(ghost_hover, theme.foreground)),
        (_, Shown::Pressed) => base.custom(custom(theme.button_active, theme.foreground)),
        (_, Shown::Selected | Shown::SelectedHover) => base.ghost().selected(true),
        _ => base.ghost(),
    };
    button.disabled(shown == Shown::Disabled).into_any_element()
}

/// A menu or popover, raised as every overlay is: gpui-component's
/// surface with [`crate::chrome::overlay`]'s dark edge and shadow, at rest
/// and with its highlighted row (`accent.background`, the menu's own).
fn overlay(shown: Shown, cx: &App) -> AnyElement {
    if !matches!(shown, Shown::Rest | Shown::Hover) {
        return none(cx);
    }
    let theme = cx.theme();
    let row = h_flex()
        .h(px(20.))
        .w_full()
        .px(px(space::TIGHT))
        .rounded_sm()
        .text_small()
        .when(shown == Shown::Hover, |row| row.bg(theme.accent))
        .child("Rename");
    let surface = crate::chrome::overlay(div().popover_style(cx), cx)
        .w_full()
        .p(px(2.))
        .child(row);
    cell_box()
        .pr(px(space::INLINE))
        .child(surface)
        .into_any_element()
}

/// A window control that closes: red under the pointer.
fn close(shown: Shown, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (fill, ink) = match shown {
        Shown::Hover | Shown::Pressed => {
            let (fill, ink) = state::danger_hover(cx);
            (Some(fill), ink)
        }
        _ => (None, theme.muted_foreground),
    };
    h_flex()
        .size(px(26.))
        .justify_center()
        .rounded(theme.radius)
        .text_color(ink)
        .when(shown == Shown::Pressed, |control| control.opacity(0.8))
        .when_some(fill, gpui::Styled::bg)
        .child(gpui_component::Icon::new(IconName::Close).size(px(14.)))
        .into_any_element()
}

/// A link in the theme's link inks.
fn link(shown: Shown, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let ink = match shown {
        Shown::Hover => theme.link_hover,
        Shown::Pressed => theme.link_active,
        _ => theme.link,
    };
    div()
        .text_body()
        .text_color(ink)
        .when(shown == Shown::Hover, gpui::Styled::underline)
        .child("Open the docs")
        .into_any_element()
}
