//! An empty chat's suggestions: one quiet line over the field naming the
//! Workspace's earlier chats whose summaries were saved, newest first,
//! each a chip a click attaches. A chip is the composer's own (22 px,
//! round, a hairline, as the linked folders' under the field), outlined
//! where an attached one is filled. The chips shrink and cut their titles
//! rather than wrap, so the line stays one row; the tooltip has the whole
//! title. It shows only before the chat's first message, and only while
//! there is one to suggest. The attach menu lists the same summaries for
//! the keyboard.

use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use ensemblr_ui::{nested, space};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use super::ComposerView;
use crate::model::chat::summaries::SUGGEST_MAX;
use crate::state::chat::composer::ComposerEvent;
use crate::strings::chat::composer as words;

/// A chip's height: the linked folders' and the field's tokens'.
const CHIP_HEIGHT: f32 = 22.;

/// The icon before a chip's title.
const CHIP_ICON: f32 = 13.;

/// The widest a chip grows; a longer title is cut.
const CHIP_MAX: f32 = 220.;

/// The narrowest a chip shrinks to in a narrow composer: its icon and a
/// few letters.
const CHIP_MIN: f32 = 64.;

impl ComposerView {
    /// "Earlier chats" and up to [`SUGGEST_MAX`] of their summaries, while
    /// the chat is empty and there is one it may attach.
    pub(super) fn suggestions(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if !self.facts.fresh {
            return None;
        }
        let summaries = self.state.read(cx).summary_choices(cx);
        if summaries.is_empty() {
            return None;
        }
        let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
        let theme = cx.theme();
        let (muted, ink) = (theme.muted_foreground, theme.foreground);
        let (hover, pressed) = (Fill::Quiet.color(cx), Fill::QuietPressed.color(cx));
        let chips = summaries
            .into_iter()
            .take(SUGGEST_MAX)
            .enumerate()
            .map(|(ix, summary)| {
                let ago = crate::strings::review::ago(summary.captured_at, now);
                let tip = Tip::new(words::attach_summary(&summary.title, &ago));
                let title = summary.title.clone();
                let state = self.state.clone();
                h_flex()
                    .id(("composer-summary", ix))
                    .probe("composer-summary")
                    .h(px(CHIP_HEIGHT))
                    .min_w(px(CHIP_MIN))
                    .max_w(px(CHIP_MAX))
                    // Its icon's ink as far in as a linked folder's.
                    .pl(px(nested::lead(CHIP_HEIGHT, CHIP_ICON).round()))
                    .pr(px(space::INLINE))
                    .gap_1()
                    .rounded_full()
                    .border_1()
                    .border_color(theme.border)
                    .text_small()
                    .text_color(muted)
                    .cursor_pointer()
                    .hover(move |chip| chip.bg(hover).text_color(ink))
                    .active(move |chip| chip.bg(pressed))
                    .tip(tip)
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            state.attach_summary(&summary, cx);
                            cx.emit(ComposerEvent::Refocus);
                        });
                    })
                    .child(
                        Icon::new(IconName::FileText)
                            .flex_none()
                            .size(px(CHIP_ICON))
                            .text_color(muted),
                    )
                    .child(div().min_w_0().truncate().child(title))
            });
        Some(
            h_flex()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .px_1()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .flex_none()
                        .pr_1()
                        .text_small()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(muted)
                        .child(words::EARLIER_CHATS),
                )
                .children(chips)
                .into_any_element(),
        )
    }
}
