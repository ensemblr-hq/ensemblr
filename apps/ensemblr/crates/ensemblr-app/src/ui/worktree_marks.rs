//! The parts that show a child worktree outside the Agents panel (phase
//! 21): the fork glyph on a chat tab and in a sub-agent's header, and the
//! count a sidebar row and a Board card carry. A worktree has no colour of
//! its own (ADR 0119, 0138): the glyph and the count are the line's quiet
//! ink, and a working Session in a child is a dot in the foreground.

use ensemblr_client::WorkspaceSummary;
use ensemblr_ui::icon_size;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex};

use crate::model::worktree_marks;
use crate::strings::worktree_marks as words;

/// The size of the working dot.
const DOT: f32 = 5.;

/// The fork glyph, in the quiet ink of a line's meta.
pub(crate) fn glyph(cx: &App) -> Icon {
    Icon::default()
        .path("icons/git-fork.svg")
        .size(px(icon_size::META))
        .text_color(ensemblr_ui::ink::meta(cx))
}

/// `workspace`'s count of live children for its row or card: the glyph,
/// the number and a dot while a Session in one works. `id` names it in the
/// tree; `None` while the Workspace has no live child.
pub(crate) fn count_mark(
    id: impl Into<SharedString>,
    workspace: &WorkspaceSummary,
    cx: &App,
) -> Option<gpui::Stateful<gpui::Div>> {
    let count = worktree_marks::count(workspace)?;
    let id = id.into();
    let children = worktree_marks::live(workspace);
    Some(
        h_flex()
            .id(ElementId::from(id.clone()))
            .probe(id)
            .flex_none()
            .items_center()
            .gap_1()
            .text_small()
            .text_color(ensemblr_ui::ink::meta(cx))
            .tip(words::count_tip(&children))
            .aria_label(words::count_name(count.live))
            .child(glyph(cx))
            .child(div().child(count.live.to_string()))
            .when_dot(count.working, cx),
    )
}

/// A row's dot, drawn after its count while a Session works.
trait WhenDot: Sized {
    fn when_dot(self, working: bool, cx: &App) -> Self;
}

impl WhenDot for gpui::Stateful<gpui::Div> {
    fn when_dot(self, working: bool, cx: &App) -> Self {
        if !working {
            return self;
        }
        self.child(
            div()
                .flex_none()
                .size(px(DOT))
                .rounded_full()
                .bg(cx.theme().foreground),
        )
    }
}
