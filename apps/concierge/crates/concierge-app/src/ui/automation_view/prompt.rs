//! The Prompt tab: the prompt in an editor as tall as the tab, highlighted
//! as Markdown, with its line count and the button that opens it in the
//! user's own editor (ADR 0062).

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::Editor;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use super::{AutomationView, INSET, field_error};
use crate::model::automations::form::Field;
use crate::model::automations::tabs::line_count;
use crate::state::automation::AutomationModel;

use crate::ui::task_view::CHAT_TEXT_SIZE;

/// The widest the prompt's text runs, so its lines stay readable.
const PROMPT_WIDTH: f32 = 760.;

/// What the foot of the tab says while the prompt is open in the user's
/// editor.
const OPEN_ELSEWHERE: &str = "Open in your editor. Saving it there brings it back here.";

impl AutomationView {
    pub(super) fn prompt_tab(&self, editable: bool, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let error = model
            .field_error(Field::Prompt)
            .map(|error| error.to_string());
        let lines = line_count(&model.draft().prompt);
        let elsewhere = model.prompt_file().is_some();
        let messages = self.messages(cx);
        let theme = cx.theme();
        let danger = theme.danger;
        let open = self.model.clone();
        v_flex()
            .id("automation-prompt")
            .size_full()
            .gap_2()
            .px(px(INSET))
            .pt_3()
            .pb_2()
            .when(!messages.is_empty(), |tab| {
                tab.child(v_flex().gap_3().children(messages))
            })
            .child(
                div().flex_1().min_h_0().max_w(px(PROMPT_WIDTH)).child(
                    Editor::new(&self.prompt)
                        .h_full()
                        .font_family(theme.font_family.clone())
                        .text_size(px(CHAT_TEXT_SIZE))
                        .disabled(!editable)
                        .when(error.is_some(), |editor| editor.border_color(danger)),
                ),
            )
            .children(error.map(|error| field_error(error, danger)))
            .child(
                h_flex()
                    .gap_3()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(div().flex_none().child(lines))
                    .when(elsewhere, |foot| {
                        foot.child(div().min_w_0().truncate().child(OPEN_ELSEWHERE))
                    })
                    .child(div().flex_1())
                    .child(
                        Button::new("open-prompt-in-editor")
                            .dense()
                            .ghost()
                            .icon(Lucide::ExternalLink)
                            .label("Open in editor")
                            .tooltip(
                                "Opens the prompt in the app your desktop opens Markdown with. \
                                 What you save there comes back here.",
                            )
                            .disabled(!editable)
                            .on_click(move |_, _, cx| {
                                open.update(cx, AutomationModel::open_prompt_in_editor);
                            }),
                    ),
            )
            .into_any_element()
    }
}
