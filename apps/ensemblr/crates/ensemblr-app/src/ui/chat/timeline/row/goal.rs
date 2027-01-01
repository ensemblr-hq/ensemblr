//! A goal's notices in the timeline (phase 22): icon rows like the
//! background work's, not dividers, which stay for compaction. A goal that
//! is reached takes the finished mark and ink, the outcome the user
//! waited for; the other notices are quiet. A long "Goal set" notice
//! wraps beside its icon instead of between two rule stubs.

use ensemblr_core::timeline::SessionNotice;
use ensemblr_ui::icon_size;
use ensemblr_ui::status_mark::{self, Shape, Tone};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex};

use crate::strings::chat::timeline as words;

/// The row's least height: the dense row of the scale.
const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::DENSE;

/// The row of the goal notice `notice` of the entry `seq`, or `None` for a
/// notice that is not about the goal.
pub(crate) fn draw(seq: u64, notice: &SessionNotice, cx: &App) -> Option<AnyElement> {
    let text = words::goal_notice(notice)?;
    let reached = matches!(notice, SessionNotice::GoalReached);
    let theme = cx.theme();
    let ink = if reached {
        ensemblr_ui::theme::hues(cx).finished_text
    } else {
        theme.muted_foreground
    };
    let mark = if reached {
        status_mark::mark(Shape::Finished, Tone::Finished, cx)
    } else {
        Icon::default()
            .path(match notice {
                SessionNotice::GoalPaused => "icons/pause.svg",
                SessionNotice::GoalCleared => "icons/circle-x.svg",
                _ => "icons/circle-dot.svg",
            })
            .size(px(icon_size::INLINE))
            .text_color(ink)
            .into_any_element()
    };
    Some(
        h_flex()
            .id(ElementId::from(SharedString::from(format!("goal-{seq}"))))
            .min_h(px(ROW_HEIGHT))
            .mx(px(-ensemblr_ui::space::INLINE))
            .px(px(ensemblr_ui::space::INLINE))
            .py_1()
            .gap_2()
            .items_start()
            .text_body()
            .text_color(ink)
            .child(
                div()
                    .flex_none()
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .child(mark),
            )
            .child(div().min_w_0().flex_1().child(SharedString::from(text)))
            .into_any_element(),
    )
}
