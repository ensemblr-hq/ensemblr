//! The disclosure under a long command output (phase 22): a ghost button
//! with a chevron that adds the lines the preview leaves out, and takes
//! them away again.

use ensemblr_ui::icon_size;
use ensemblr_ui::parts::Dense as _;
use gpui::{
    AnyElement, App, Entity, IntoElement as _, ParentElement as _, SharedString, Styled as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use crate::model::chat::timeline::lines::hidden_lines;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::activity as words;

/// The disclosure of the command output `markdown` of the entry `seq`:
/// "Show N more lines" with a chevron down while the preview is cut, and
/// "Show fewer lines" with a chevron up once opened.
pub(crate) fn draw(
    seq: ensemblr_core::timeline::TimelineSeq,
    markdown: &str,
    timeline: &Entity<SessionTimeline>,
    cx: &App,
) -> AnyElement {
    let hidden = hidden_lines(markdown);
    let open = timeline.read(cx).toggled().contains(&seq);
    let timeline = timeline.clone();
    let label = if open {
        SharedString::from(words::SHOW_FEWER_LINES)
    } else {
        SharedString::from(words::show_more_lines(hidden))
    };
    h_flex()
        .w_full()
        .justify_start()
        .pl_3()
        .border_l_2()
        .border_color(cx.theme().border)
        .child(
            Button::new(SharedString::from(format!("more-lines-{}", seq.0)))
                .ghost()
                .dense()
                .label(label)
                .icon(
                    Icon::new(if open {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    })
                    .size(px(icon_size::META))
                    .text_color(cx.theme().muted_foreground),
                )
                .on_click(move |_, _, cx| {
                    timeline.update(cx, |timeline, cx| timeline.toggle(seq, cx));
                }),
        )
        .into_any_element()
}
