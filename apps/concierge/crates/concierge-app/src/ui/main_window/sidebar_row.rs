//! The one row every sidebar list draws: a Task, a Project, an Automation,
//! and the placeholders and buttons among them. Each has the same parts in
//! the same places: an indent, a leading slot for an icon or the room for
//! one, so every title starts at the same x, the title, an optional second
//! line, and a trailing slot for marks and buttons. One-line rows share one
//! height, two-line rows another, and every row has the same hover,
//! selected fill and focus ring.

use ensemblr_ui::icon_size::{self, Row as _};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::space;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::input::Input;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::ui::keyboard::{Reach as _, Reachable};

/// The height of a one-line row.
const ROW_HEIGHT: f32 = 28.;

/// The height of a two-line row: its title over its second line.
const TWO_LINE_HEIGHT: f32 = 40.;

/// The leading slot's width: a row's icon, or the room for one.
const ICON_SLOT: f32 = icon_size::ROW;

/// How far a Project's Tasks sit in: one slot and its gap, so a Task's slot
/// sits under the Project's name.
const INDENT_STEP: f32 = ICON_SLOT + space::INLINE;

/// How strong the selected fill is under the pointer, or under a dragged
/// row that would drop there.
const HOVER_ALPHA: f32 = 0.6;

/// The fill under the pointer, and under a dragged row that would drop.
pub(super) fn hover_fill(cx: &App) -> Hsla {
    cx.theme().sidebar_accent.opacity(HOVER_ALPHA)
}

/// Where a row sits in the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Depth {
    /// A section's own row.
    Top,
    /// A Project's Task, one step in.
    Nested,
}

impl Depth {
    const fn indent(self) -> f32 {
        match self {
            Self::Top => 0.,
            Self::Nested => INDENT_STEP,
        }
    }
}

/// A sidebar row being put together. [`SidebarRow::render`] makes it a
/// row the pointer and the keyboard reach; [`SidebarRow::frame`] draws it
/// alone, for a row nothing acts on.
pub(super) struct SidebarRow {
    title: SharedString,
    depth: Depth,
    icon: Option<AnyElement>,
    title_tooltip: Option<(ElementId, SharedString)>,
    /// The second line, and whether it tells of a problem.
    detail: Option<(SharedString, bool)>,
    trailing: Vec<AnyElement>,
    selected: bool,
    quiet: bool,
}

impl SidebarRow {
    pub(super) fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            depth: Depth::Top,
            icon: None,
            title_tooltip: None,
            detail: None,
            trailing: Vec::new(),
            selected: false,
            quiet: false,
        }
    }

    pub(super) const fn depth(mut self, depth: Depth) -> Self {
        self.depth = depth;
        self
    }

    /// What the leading slot holds; without one the slot stays empty.
    pub(super) fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// A tooltip on the title alone, `id` naming it.
    pub(super) fn title_tooltip(
        mut self,
        id: impl Into<ElementId>,
        said: impl Into<SharedString>,
    ) -> Self {
        self.title_tooltip = Some((id.into(), said.into()));
        self
    }

    /// The second line, muted under the title.
    pub(super) fn detail(mut self, said: impl Into<SharedString>) -> Self {
        self.detail = Some((said.into(), false));
        self
    }

    /// A second line that tells of a problem, with its sign.
    pub(super) fn problem(mut self, said: impl Into<SharedString>) -> Self {
        self.detail = Some((said.into(), true));
        self
    }

    /// Marks and buttons at the row's end, in order.
    pub(super) fn trailing(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.trailing
            .extend(items.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// Whether the row is what the content pane shows.
    pub(super) const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Whether the row is in muted ink: a placeholder, an offer, or
    /// something turned off.
    pub(super) const fn quiet(mut self, quiet: bool) -> Self {
        self.quiet = quiet;
        self
    }

    /// The row as one the pointer and the keyboard reach: the pointer's
    /// fill under it, the focus ring when the keyboard is on it.
    pub(super) fn render(self, id: impl Into<ElementId>, cx: &App) -> Reachable {
        let selected = self.selected;
        let fill = hover_fill(cx);
        self.frame(cx)
            .cursor_pointer()
            .when(!selected, |row| row.hover(move |style| style.bg(fill)))
            .id(id)
            .reachable()
    }

    /// The row's layout and ink, with nothing that acts on it.
    pub(super) fn frame(self, cx: &App) -> Div {
        let theme = cx.theme();
        let ink = if self.quiet {
            theme.muted_foreground
        } else if self.selected {
            theme.sidebar_accent_foreground
        } else {
            theme.sidebar_foreground
        };
        let title = div()
            .min_w_0()
            .truncate()
            .when(self.selected, |title| title.font_weight(FontWeight::MEDIUM))
            .child(self.title);
        let title = match self.title_tooltip {
            Some((id, said)) => title
                .id(id)
                .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
                .into_any_element(),
            None => title.into_any_element(),
        };
        let two_lines = self.detail.is_some();
        let text = v_flex().flex_1().min_w_0().child(title).children(
            self.detail
                .map(|(said, problem)| second_line(said, problem, cx)),
        );
        h_flex()
            .h(px(if two_lines {
                TWO_LINE_HEIGHT
            } else {
                ROW_HEIGHT
            }))
            .gap_2()
            .pl(px(space::INLINE + self.depth.indent()))
            .pr_2()
            .rounded_md()
            .text_body()
            .text_color(ink)
            .when(self.selected, |row| row.bg(theme.sidebar_accent))
            .child(
                h_flex()
                    .flex_none()
                    .w(px(ICON_SLOT))
                    .justify_center()
                    .children(self.icon),
            )
            .child(text)
            .when(!self.trailing.is_empty(), |row| {
                row.child(h_flex().flex_none().gap_1().children(self.trailing))
            })
    }
}

/// The muted Small line under a title, or the warning's with its sign.
fn second_line(said: SharedString, problem: bool, cx: &App) -> Div {
    h_flex()
        .gap_1()
        .min_w_0()
        .text_small()
        .text_color(if problem {
            cx.theme().warning
        } else {
            cx.theme().muted_foreground
        })
        .when(problem, |line| {
            line.child(Icon::new(IconName::TriangleAlert).xsmall().flex_none())
        })
        .child(div().min_w_0().truncate().child(said))
}

/// What an empty section shows: the row's layout, muted.
pub(super) fn placeholder(icon: impl Into<Icon>, text: &'static str, cx: &App) -> AnyElement {
    // Full muted ink: over the translucent chrome a fainter grey all but
    // vanished in a real window.
    SidebarRow::new(text)
        .icon(Icon::new(icon).medium())
        .quiet(true)
        .frame(cx)
        .into_any_element()
}

/// The box a row is renamed in, in its row's place. Its text starts where
/// the row's title does: past the leading slot, or, with `icon` in the box,
/// after it, the icon where the slot's was.
pub(super) fn rename_box(depth: Depth, input: Input, icon: Option<Icon>) -> Div {
    // The box pads its text by one gap of its own.
    let lead = if icon.is_some() { 0. } else { INDENT_STEP };
    let input = match icon {
        Some(icon) => input.prefix(icon),
        None => input,
    };
    div()
        .py_1()
        .pl(px(depth.indent() + lead))
        .child(input.dense())
}

#[cfg(test)]
mod tests {
    use ensemblr_ui::parts::DENSE_CONTROL;
    use ensemblr_ui::space::{INLINE, PAGE, SCALE};

    use super::{Depth, ICON_SLOT, INDENT_STEP, ROW_HEIGHT, TWO_LINE_HEIGHT};

    #[test]
    fn a_nested_row_sits_one_slot_and_its_gap_in_on_the_spacing_scale() {
        assert_eq!(Depth::Top.indent(), 0.);
        assert_eq!(Depth::Nested.indent(), ICON_SLOT + INLINE);
        assert_eq!(INDENT_STEP, PAGE);
        assert!(SCALE.contains(&(INLINE + INDENT_STEP)));
    }

    #[test]
    fn every_row_is_at_least_a_dense_control_and_on_the_four_pixel_grid() {
        for height in [ROW_HEIGHT, TWO_LINE_HEIGHT] {
            assert!(height >= DENSE_CONTROL);
            assert_eq!(height.rem_euclid(4.), 0.);
        }
    }
}
