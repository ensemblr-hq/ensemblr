//! An empty chat's suggestions: a quiet line over the field naming the
//! Workspace's earlier chats whose summaries were saved, newest first,
//! each a click away from being attached. It shows only before the chat's
//! first message, and only while there is one to suggest.

use ensemblr_ui::composer_frame::quiet;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use super::ComposerView;
use crate::model::chat::summaries::{SUGGEST_MAX, short_title};
use crate::state::chat::composer::ComposerEvent;
use crate::strings::chat::composer as words;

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
        let buttons = summaries
            .into_iter()
            .take(SUGGEST_MAX)
            .enumerate()
            .map(|(ix, summary)| {
                let ago = crate::strings::review::ago(summary.captured_at, now);
                let state = self.state.clone();
                quiet(Button::new(("composer-summary", ix)), cx)
                    .dense()
                    .icon(Icon::new(IconName::FileText))
                    .label(short_title(&summary.title))
                    .tip(Tip::new(words::attach_summary(&ago)).rising())
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            state.attach_summary(&summary, cx);
                            cx.emit(ComposerEvent::Refocus);
                        });
                    })
            });
        Some(
            h_flex()
                .px_1()
                .flex_wrap()
                .items_center()
                .gap_1()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(div().pr_1().child(words::EARLIER_CHATS))
                .children(buttons)
                .into_any_element(),
        )
    }
}
