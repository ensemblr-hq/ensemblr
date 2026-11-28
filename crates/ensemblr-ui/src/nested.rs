//! Controls inside controls, in both apps: a tab's ×, a chip's remove, a
//! field's clear, the dock bar's chevron and +, a strip's "N more".
//!
//! - Rule 1: an inner control's visible box (its hover and pressed fill)
//!   sits inside its parent with one [`inset`] on every side, the trailing
//!   one included, so it is never taller than the parent and never touches
//!   its edge. Its hit target grows to the [`HIT`] floor round that box,
//!   invisibly, through negative margins, so the layout keeps the box's
//!   size.
//! - Rule 2: a tab-like control reads the same before its icon as after
//!   its ×: [`lead`] is where its content starts for that.
//! - Rule 3: a bar of tabs, as the dock's, holds every control at
//!   [`BAR_CONTROL`], the tab pill's height, on one centre line with
//!   [`bar_height`]'s even room above and below.
//!
//! [`Inner`] draws the control: an icon, or a label with a trailing icon.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, GlobalState, Icon, Selectable, Sizable as _};

use crate::focus::Reach as _;
use crate::icon_size;
use crate::probe::Probe as _;
use crate::space::{INLINE, TIGHT, rows};
use crate::state::Fill;
use crate::tooltip::{Tip, Tipped};
use crate::type_ramp::TypeRamp as _;

/// The smallest hit target an inner control has, whatever its visible box:
/// the 28 px floor every control keeps ([`crate::parts::DENSE_CONTROL`]).
pub const HIT: f32 = crate::parts::DENSE_CONTROL;

/// Every control in a bar of tabs: the dock's tab pill and toggle, +, the
/// run button's halves; the chat strip's + and "N more".
pub const BAR_CONTROL: f32 = 24.;

/// A pill tab's room before its icon, as the dock's: its icon's ink then
/// reads as far in as its ×'s from the other end ([`lead`]).
pub const PILL_PAD: f32 = INLINE;

/// A bar that holds controls `control` tall: [`TIGHT`] above and below
/// them.
#[must_use]
pub const fn bar_height(control: f32) -> f32 {
    control + 2. * TIGHT
}

/// A gpui-component control at [`BAR_CONTROL`], for a labelled control in
/// a bar of tabs (the dock's Set up scripts): its small step, which is that
/// tall, with or without a label.
pub trait InBar: gpui_component::Sizable + gpui::Styled + Sized {
    /// Sets the control to the bar's height.
    #[must_use]
    fn in_bar(self) -> Self {
        self.small().h(px(BAR_CONTROL))
    }
}

impl InBar for gpui_component::button::Button {}

/// The hit target round a control drawn `visible` px tall, as the dock's
/// 24 px run button: a zone [`HIT`] tall whose padding a negative margin
/// takes back, so the layout keeps the control's height. Put the control's
/// click on the zone, never on the control: a press in the padding counts
/// too, and a gpui-component `Button` with no click of its own lets the
/// press through to the zone.
#[must_use]
pub fn hit_zone(id: impl Into<ElementId>, visible: f32) -> Stateful<Div> {
    let pull = ((HIT - visible) / 2.).max(0.);
    div().id(id).flex_none().py(px(pull)).my(px(-pull))
}

/// The room between an inner control's visible box and its parent's edges,
/// on every side: [`TIGHT`] in a pill, a chip or a field up to a row's
/// height, [`INLINE`] in a full-height tab.
#[must_use]
pub const fn inset(parent: f32) -> f32 {
    if parent > rows::ROW { INLINE } else { TIGHT }
}

/// The visible box of an inner control in a parent `parent` px tall.
#[must_use]
pub const fn size(parent: f32) -> f32 {
    parent - 2. * inset(parent)
}

/// The icon in a visible box `size` px across: the meta step in the
/// smallest boxes, else the inline step.
#[must_use]
pub const fn icon(size: f32) -> f32 {
    if size <= 16. {
        icon_size::META
    } else {
        icon_size::INLINE
    }
}

/// How much of its box Lucide's × leaves empty on each side: its strokes
/// run from 6 to 18 on the 24 grid.
pub const CLOSE_AIR: f32 = 6. / 24.;

/// How much of its box a Lucide glyph usually leaves empty on each side:
/// its strokes keep 2 off the 24 grid's edge.
pub const GLYPH_AIR: f32 = 2. / 24.;

/// Where a tab-like control in a parent `parent` px tall starts its
/// content, a `lead_icon` px icon, so the icon's ink sits as far in from
/// the leading edge as the ×'s ink from the trailing one: the ×'s inset,
/// its box's room round its icon, and the × glyph's own air, less the
/// leading glyph's.
#[must_use]
pub fn lead(parent: f32, lead_icon: f32) -> f32 {
    let size = size(parent);
    let close = icon(size);
    inset(parent) + (size - close) / 2. + close * CLOSE_AIR - lead_icon * GLYPH_AIR
}

/// The corner of a visible box `size` px across: the theme's radius, but
/// never past a quarter of the box.
fn radius(size: f32, cx: &App) -> gpui::Pixels {
    cx.theme().radius.min(px(size / 4.))
}

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What an inner control shows.
enum Face {
    Icon(Icon),
    Label(SharedString, Option<Icon>),
}

/// An inner control: its visible box `size` px tall, quiet at rest, the
/// hover fill under the pointer and the pressed one held down; its hit
/// target at least [`HIT`] round it.
#[derive(IntoElement)]
pub struct Inner {
    id: ElementId,
    face: Face,
    size: f32,
    ink: Option<Hsla>,
    tip: Option<Tip>,
    selector: Option<SharedString>,
    selected: bool,
    busy: bool,
    on_click: Option<OnClick>,
    after_label: Option<AnyElement>,
    accessibility_label: Option<SharedString>,
}

impl Inner {
    /// An icon in a box `size` px across: [`size`] of its parent's height,
    /// or [`BAR_CONTROL`] in a bar of tabs.
    #[must_use]
    pub fn icon(id: impl Into<ElementId>, icon: impl Into<Icon>, size: f32) -> Self {
        Self::with(id, Face::Icon(icon.into()), size)
    }

    /// A label `size` px tall, with `trailing` after it: "3 more ⌄".
    #[must_use]
    pub fn label(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        trailing: Option<Icon>,
        size: f32,
    ) -> Self {
        Self::with(id, Face::Label(label.into(), trailing), size)
    }

    fn with(id: impl Into<ElementId>, face: Face, size: f32) -> Self {
        Self {
            id: id.into(),
            face,
            size,
            ink: None,
            tip: None,
            selector: None,
            selected: false,
            busy: false,
            on_click: None,
            after_label: None,
            accessibility_label: None,
        }
    }

    /// An element between a label's text and its trailing icon: the marks
    /// "4 more ⌄" carries for the tabs it hides. Only a label has a place
    /// for it.
    #[must_use]
    pub fn after_label(self, element: impl IntoElement) -> Self {
        Self {
            after_label: Some(element.into_any_element()),
            ..self
        }
    }

    /// What a screen reader calls it, in place of its label: a control whose
    /// marks and counts carry meaning the label doesn't say.
    #[must_use]
    pub fn accessibility_label(self, label: impl Into<SharedString>) -> Self {
        Self {
            accessibility_label: Some(label.into()),
            ..self
        }
    }

    /// Its ink, in place of the secondary grey.
    #[must_use]
    pub fn ink(self, ink: Hsla) -> Self {
        Self {
            ink: Some(ink),
            ..self
        }
    }

    /// Its tooltip: an icon alone always needs one.
    #[must_use]
    pub fn tip(self, tip: impl Into<Tip>) -> Self {
        Self {
            tip: Some(tip.into()),
            ..self
        }
    }

    /// While `busy`, a spinner in place of its icon, and a click does
    /// nothing: a Project's + while its Workspace is being made.
    #[must_use]
    pub fn busy(self, busy: bool) -> Self {
        Self { busy, ..self }
    }

    /// Names its visible box for a test's `debug_bounds`.
    #[must_use]
    pub fn selector(self, name: impl Into<SharedString>) -> Self {
        Self {
            selector: Some(name.into()),
            ..self
        }
    }

    /// What a click does. The click stays with the control: the tab or row
    /// under it doesn't take it too.
    #[must_use]
    pub fn on_click(self, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Self {
            on_click: Some(Rc::new(on_click)),
            ..self
        }
    }
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inner")
            .field("id", &self.id)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Selectable for Inner {
    fn selected(self, selected: bool) -> Self {
        Self { selected, ..self }
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl RenderOnce for Inner {
    /// Renders the control with its usual hit target.
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        self.render_with_hit(cx, |hit| hit)
    }
}

impl Inner {
    /// Draws the control in `cx`, letting `configure` add behavior to its
    /// enlarged hit target. Icon targets extend outside their layout box.
    /// A control with a click owns its press, and every press suppresses
    /// text selection.
    pub(crate) fn render_with_hit(
        self,
        cx: &App,
        configure: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
    ) -> AnyElement {
        let Self {
            id,
            face,
            size,
            ink,
            tip,
            selector,
            selected,
            busy,
            on_click,
            after_label,
            accessibility_label,
        } = self;
        let on_click = on_click.filter(|_| !busy);
        let ink = ink.unwrap_or(cx.theme().muted_foreground);
        let hit_selector = selector.as_ref().map(|name| format!("{name}-hit"));
        let group = SharedString::from(format!("nested-{id}"));
        let pull = ((HIT - size) / 2.).max(0.);
        let is_icon = matches!(face, Face::Icon(_));
        let frame = frame(&group, size, ink, selected, selector, cx);
        let frame = if is_icon {
            frame.absolute().top(px(pull)).left(px(pull))
        } else {
            frame
        };
        let visible = faced(frame, face, size, ink, busy, after_label);
        let hit = div().id(id).group(group).flex_none();
        let hit = if is_icon {
            hit.absolute()
                .top(px(-pull))
                .left(px(-pull))
                .size(px(size + 2. * pull))
        } else {
            hit.flex()
                .items_center()
                .justify_center()
                .p(px(pull))
                .m(px(-pull))
        };
        let hit = hit
            .when_some(hit_selector, |hit, name| hit.debug_selector(move || name))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                GlobalState::suppress_text_selection(cx);
            })
            .when_some(on_click, |hit, on_click| {
                hit.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        on_click(event, window, cx);
                    })
            })
            .when_some(
                accessibility_label,
                gpui::StatefulInteractiveElement::aria_label,
            )
            .when_some(tip, Tipped::tip)
            .child(visible);
        let hit = configure(hit).reachable();
        if is_icon {
            div()
                .relative()
                .flex_none()
                .size(px(size))
                .child(hit)
                .into_any_element()
        } else {
            hit.into_any_element()
        }
    }
}

/// An inner control's visible box, `size` px tall, without its face: the
/// fills its hover `group` and `selected` give it, its ink, and `selector`
/// for tests and scenes.
fn frame(
    group: &SharedString,
    size: f32,
    ink: Hsla,
    selected: bool,
    selector: Option<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let rest = selected.then(|| Fill::Selected.color(cx));
    let hover = if selected {
        Fill::SelectedHover.color(cx)
    } else {
        Fill::Hover.color(cx)
    };
    let pressed = Fill::Pressed.color(cx);
    gpui_component::h_flex()
        .id(SharedString::from(format!("{group}-box")))
        .flex_none()
        .h(px(size))
        .justify_center()
        .rounded(radius(size, cx))
        .text_color(ink)
        .when_some(rest, gpui::Styled::bg)
        .group_hover(group.clone(), move |style| style.bg(hover))
        .group_active(group.clone(), move |style| style.bg(pressed))
        .when_some(selector, |visible, name| {
            let probed = name.clone();
            visible
                .debug_selector(move || name.to_string())
                .probe(probed)
        })
}

/// `frame` showing `face`: an icon (a spinner while `busy`) in a square
/// box, or a label and its trailing icon.
fn faced(
    frame: Stateful<Div>,
    face: Face,
    size: f32,
    ink: Hsla,
    busy: bool,
    after_label: Option<AnyElement>,
) -> AnyElement {
    let glyph = icon(size);
    match face {
        Face::Icon(_) if busy => frame
            .w(px(size))
            .child(
                gpui_component::spinner::Spinner::new()
                    .with_size(px(glyph))
                    .color(ink),
            )
            .into_any_element(),
        Face::Icon(icon) => frame
            .w(px(size))
            .child(icon.size(px(glyph)))
            .into_any_element(),
        Face::Label(label, trailing) => frame
            .px(px(INLINE))
            .gap(px(TIGHT))
            .text_body()
            .whitespace_nowrap()
            .child(label)
            .children(after_label)
            .children(trailing.map(|icon| icon.size(px(icon_size::META))))
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests;
