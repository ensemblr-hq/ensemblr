//! The open issue. Its reading pane edits the title and description in
//! place, at the width they read at; while editing, a properties column
//! beside it holds State, Assignee and Priority.

use ensemblr_client::integrations::{IssuePatch, LinearIssueDetail};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Styled as _, Window, div, img, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::{TextView, TextViewState};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::{
    EditorFields, LinearView, READING, description_of, image_placeholder, labelled, pickers, quiet,
    section_title, state_name, state_shape, tag,
};
use crate::model::linear::LinearModel;
use crate::strings::integrations::linear as words;

/// The properties column's width while editing.
pub(super) const PROPERTIES_WIDTH: f32 = 240.;

/// How tall the description's editor starts: it edits at reading length.
const DESCRIPTION_EDITOR: f32 = 220.;

impl LinearView {
    /// The reading pane: the issue, its description and comments; while
    /// editing, the title and description are fields in place.
    pub(super) fn detail(
        &mut self,
        model: &LinearModel,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let Some(detail) = &model.detail else {
            return quiet(words::PICK, cx);
        };
        let fields = model.editing.then(|| {
            let fields = self.editor_fields(detail, window, cx);
            (fields.title.clone(), fields.description.clone())
        });
        let title = match &fields {
            Some((title, _)) => self.title_editor(title, cx),
            None => div()
                .text_title()
                .child(detail.issue.title.clone())
                .into_any_element(),
        };
        let description = match &fields {
            Some((_, description)) => self.description_editor(description, cx),
            None => self.description_view(model, detail, cx),
        };
        let app = self.app.clone();
        let column = || v_flex().w_full().max_w(px(READING));
        v_flex()
            .id("linear-issue-detail")
            .size_full()
            .overflow_y_scrollbar()
            .px_6()
            .py_4()
            .gap_6()
            // The issue reads in the answers' column, centred in a wide pane.
            .items_center()
            .child(
                column()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(tag(detail.issue.identifier.clone(), cx))
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(ensemblr_ui::status_mark::issue_mark(
                                        state_shape(detail.issue.state),
                                        cx,
                                    ))
                                    .child(state_name(detail.issue.state)),
                            ),
                    )
                    .child(title)
                    .child(
                        h_flex()
                            .gap_2()
                            .text_small()
                            .text_color(ensemblr_ui::ink::meta(cx))
                            .children(detail.issue.organization_name.clone())
                            .children(detail.issue.project_name.clone()),
                    ),
            )
            .child(
                column()
                    .gap_2()
                    .child(section_title(words::DESCRIPTION))
                    .child(description),
            )
            .child(comments(detail, cx))
            .when(!model.editing, |pane| {
                pane.child(
                    h_flex().w_full().max_w(px(READING)).child(
                        Button::new("linear-edit")
                            .secondary()
                            .dense()
                            .label(words::EDIT)
                            .on_click(move |_, _, cx| {
                                app.update(cx, |app, cx| app.edit_linear(true, cx));
                            }),
                    ),
                )
            })
            .into_any_element()
    }

    /// The description as it reads, parsed once per text so a selection
    /// holds, with the pictures Linear's uploads hold.
    fn description_view(
        &mut self,
        model: &LinearModel,
        detail: &LinearIssueDetail,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let description = description_of(detail);
        let markdown = match &self.body {
            Some((text, state)) if text == description => state.clone(),
            _ => {
                let state = cx.new(|cx| TextViewState::markdown(description, cx));
                self.body = Some((description.to_owned(), state.clone()));
                state
            }
        };
        v_flex()
            .gap_2()
            .child(
                div()
                    .text_reading()
                    .child(TextView::new(&markdown).plugin(ensemblr_ui::markdown::Titled)),
            )
            .when(description.contains("uploads.linear.app"), |body| {
                if model.assets.is_empty() {
                    body.child(image_placeholder(cx))
                } else {
                    body.children(model.assets.values().map(|path| {
                        img(path.clone())
                            .w_full()
                            .max_h(px(360.))
                            .rounded_lg()
                            .into_any_element()
                    }))
                }
            })
            .into_any_element()
    }

    /// The column beside the reading pane while editing: State, Assignee
    /// and Priority, each a picker that writes on choosing.
    pub(super) fn properties(
        &self,
        detail: Option<&LinearIssueDetail>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let Some(detail) = detail else {
            return div().into_any_element();
        };
        let metadata = detail
            .issue
            .account
            .and_then(|account| self.app.read(cx).linear().metadata.get(&account).cloned());
        let metadata = metadata.as_ref();
        v_flex()
            .id("linear-properties")
            .w(px(PROPERTIES_WIDTH))
            .h_full()
            // A short window would cut the last pickers off.
            .overflow_y_scrollbar()
            .flex_none()
            .border_l_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .px_4()
            .py_4()
            .gap_4()
            .child(self.editor_header())
            .child(labelled(
                words::STATE,
                pickers::state(&self.app, detail, metadata),
                cx,
            ))
            .child(labelled(
                words::ASSIGNEE,
                pickers::assignee(&self.app, detail, metadata),
                cx,
            ))
            .child(labelled(
                words::PRIORITY,
                pickers::priority(&self.app, detail.issue.priority),
                cx,
            ))
            .into_any_element()
    }

    fn editor_header(&self) -> AnyElement {
        let app = self.app.clone();
        h_flex()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(words::EDIT))
            .child(div().flex_1())
            .child(
                Button::new("linear-editor-close")
                    .ghost()
                    .dense()
                    .icon(IconName::Close)
                    .tip(words::CLOSE_EDITOR)
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| app.edit_linear(false, cx));
                    }),
            )
            .into_any_element()
    }

    /// The title as a field where it reads; Enter or Save title writes it.
    fn title_editor(&self, field: &Entity<InputState>, _: &App) -> AnyElement {
        let app = self.app.clone();
        let value = field.clone();
        v_flex()
            .gap_2()
            .py_1()
            .child(Input::new(field))
            .child(
                h_flex().child(
                    Button::new("linear-save-title")
                        .secondary()
                        .dense()
                        .label(words::SAVE_TITLE)
                        .on_click(move |_, _, cx| {
                            let title = value.read(cx).value().to_string();
                            save(&app, title_patch(title), cx);
                        }),
                ),
            )
            .into_any_element()
    }

    /// The description's Markdown as a field at reading width.
    fn description_editor(&self, field: &Entity<TextareaState>, _: &App) -> AnyElement {
        let app = self.app.clone();
        let value = field.clone();
        v_flex()
            .gap_2()
            .child(Textarea::new(field).h(px(DESCRIPTION_EDITOR)))
            .child(
                h_flex().child(
                    Button::new("linear-save-description")
                        .secondary()
                        .dense()
                        .label(words::SAVE_DESCRIPTION)
                        .on_click(move |_, _, cx| {
                            let description = value.read(cx).value().to_string();
                            save(
                                &app,
                                IssuePatch {
                                    description: Some(description),
                                    ..IssuePatch::default()
                                },
                                cx,
                            );
                        }),
                ),
            )
            .into_any_element()
    }

    /// The fields of the issue being edited, made once per issue.
    fn editor_fields(
        &mut self,
        detail: &LinearIssueDetail,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> &EditorFields {
        let current = self
            .fields
            .as_ref()
            .is_some_and(|fields| fields.identifier == detail.issue.identifier);
        if !current {
            self.fields = None;
        }
        let app = self.app.clone();
        self.fields.get_or_insert_with(|| {
            let title = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(words::TITLE)
                    .default_value(detail.issue.title.clone())
            });
            let description = cx.new(|cx| TextareaState::new(window, cx).submit_on_enter(false));
            description.update(cx, |input, cx| {
                input.set_value(detail.description.clone().unwrap_or_default(), window, cx);
            });
            let enter = cx.subscribe(&title, move |_, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let title = field.read(cx).value().to_string();
                    save(&app, title_patch(title), cx);
                }
            });
            EditorFields {
                identifier: detail.issue.identifier.clone(),
                title,
                description,
                _enter: enter,
            }
        })
    }
}

fn title_patch(title: String) -> IssuePatch {
    IssuePatch {
        title: Some(title),
        ..IssuePatch::default()
    }
}

fn save(app: &Entity<crate::state::app::AppState>, patch: IssuePatch, cx: &mut App) {
    app.update(cx, |app, cx| app.update_linear_issue(patch, cx));
}

/// The issue's comments under its description.
fn comments(detail: &LinearIssueDetail, cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .max_w(px(READING))
        .gap_2()
        .child(section_title(words::COMMENTS))
        .children(detail.comments.iter().map(|comment| {
            v_flex()
                .gap_1()
                .py_2()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    div().text_small().font_weight(FontWeight::MEDIUM).child(
                        comment
                            .author
                            .clone()
                            .unwrap_or_else(|| words::ACCOUNTS.to_owned()),
                    ),
                )
                .child(div().text_reading().child(comment.body.clone()))
        }))
        .into_any_element()
}
