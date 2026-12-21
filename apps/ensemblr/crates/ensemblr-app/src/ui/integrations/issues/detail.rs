//! The open issue. Its reading pane edits the title and description in
//! place, at the width they read at; while editing, State, Assignee and
//! Priority sit in a row under the title, and one Save at the editor's
//! foot writes what changed.

use std::sync::Arc;

use crate::model::issues::pictures::placed;
use ensemblr_client::integrations::{IssueDetail, IssuePatch};
use ensemblr_core::integrations::IssueAccountId;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::markdown::{Resolver, Titled};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::{TextView, TextViewState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::{
    EditorFields, IssuesView, READING, description_of, labelled, pickers, pictures, quiet,
    section_title, tag,
};
use crate::model::issue_mark::{of_issue, state_label};
use crate::model::issues::IssuesModel;
use crate::strings::integrations::linear as words;
use crate::strings::integrations::trackers;

/// How tall the description's editor starts: it edits at reading length.
const DESCRIPTION_EDITOR: f32 = 220.;

impl IssuesView {
    /// The reading pane: the issue in `model`, its description and comments;
    /// while editing, the title and description are fields in place, made in
    /// `window` through `cx`. Returns the pane.
    ///
    /// Closed, the fields go, so the next Edit starts from the issue, not
    /// from a cancelled draft. The identity row is measured with the room
    /// above it, for the toasts of a window too narrow for the list. The
    /// issue reads in the answers' column, centred in a wide pane.
    pub(super) fn detail(
        &mut self,
        model: &IssuesModel,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let Some(detail) = &model.detail else {
            return quiet(words::PICK.get(), cx);
        };
        if !model.editing {
            self.fields = None;
        }
        let pictures = model
            .offers(detail.issue.account, |capabilities| capabilities.assets)
            .then(|| pictures::resolver(&model.assets));
        let fields = model.editing.then(|| {
            let fields = self.editor_fields(detail, window, cx);
            (fields.title.clone(), fields.description.clone())
        });
        let title = match &fields {
            Some((title, _)) => Self::title_editor(title),
            None => div()
                .text_title()
                .child(detail.issue.title.clone())
                .into_any_element(),
        };
        let description = match &fields {
            Some((_, description)) => Self::description_editor(description),
            None => self.description_view(detail, pictures.clone(), cx),
        };
        let identity = self.identity(detail, model.editing, cx);
        let head = self.head_top.measure(div().pt_4().child(identity), cx);
        let column = || v_flex().w_full().max_w(px(READING));
        v_flex()
            .id("linear-issue-detail")
            .size_full()
            .overflow_y_scrollbar()
            .px_6()
            .pb_4()
            .gap_6()
            .items_center()
            .child(
                column()
                    .gap_1()
                    .child(head)
                    .child(title)
                    .child(
                        h_flex()
                            .gap_2()
                            .text_small()
                            .text_color(ensemblr_ui::ink::meta(cx))
                            .children(detail.issue.owner.as_ref().map(|owner| owner.name.clone()))
                            .children(detail.issue.project_name.clone()),
                    )
                    .when(model.editing, |head| {
                        head.child(self.properties(detail, cx))
                    }),
            )
            .when(
                detail.issue.key.source() == ensemblr_core::integrations::IssueSource::Kaneo,
                |pane| pane.child(column().child(kaneo_properties(detail, model.editing, cx))),
            )
            .child(
                column()
                    .gap_2()
                    .child(section_title(words::DESCRIPTION.get()))
                    .child(description)
                    .when_some(fields.clone(), |body, (title, description)| {
                        body.child(self.editor_foot(title, description, cx))
                    }),
            )
            .when(
                model.offers(detail.issue.account, |capabilities| capabilities.comments),
                |pane| {
                    pane.child(
                        column()
                            .debug_selector(|| "issues-comments".to_owned())
                            .child(comments(detail, pictures.as_ref(), cx)),
                    )
                },
            )
            .into_any_element()
    }

    /// Returns the identity row for `detail` with its Workspace, browser and
    /// edit actions. Edit is hidden while `editing`. `cx` draws the marks.
    fn identity(&self, detail: &IssueDetail, editing: bool, cx: &App) -> Div {
        let url = detail.issue.url.clone();
        let app = self.app.clone();
        let issue_key = detail.issue.key.clone();
        let exact_issue = detail.issue.clone();
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(tag(detail.issue.identifier.clone(), cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(ensemblr_ui::status_mark::issue_mark(
                        of_issue(&detail.issue),
                        cx,
                    ))
                    .child(state_label(&detail.issue).to_owned()),
            )
            .child(div().flex_1())
            .when_some(detail.issue.account.filter(|_| !editing), |row, account| {
                let app = self.app.clone();
                let identifier = detail.issue.identifier.clone();
                let (label, creating) = self.workspace_button(account, &identifier, cx);
                let label = if self
                    .app
                    .read(cx)
                    .live_kaneo_workspace(&detail.issue, cx)
                    .is_some()
                {
                    words::OPEN_WORKSPACE.get()
                } else {
                    label
                };
                row.child(
                    Button::new("linear-new-workspace")
                        .outline()
                        .dense()
                        .label(label)
                        .tip(label)
                        .disabled(creating)
                        .on_click(move |_, window, cx| {
                            if matches!(
                                issue_key,
                                ensemblr_core::integrations::TrackerKey::Kaneo { .. }
                            ) {
                                crate::ui::integrations::trackers::choose_issue(
                                    &app,
                                    &exact_issue,
                                    window,
                                    cx,
                                );
                                return;
                            }
                            app.update(cx, |app, cx| {
                                app.work_on_linear_issue(
                                    account,
                                    identifier.clone(),
                                    window.window_handle(),
                                    cx,
                                );
                            });
                        }),
                )
            })
            .child(
                div()
                    .debug_selector(|| "linear-open-in-linear".to_owned())
                    .child(
                        Button::new("linear-open-in-linear")
                            .ghost()
                            .dense()
                            .icon(IconName::ExternalLink)
                            .label(
                                if detail.issue.key.source()
                                    == ensemblr_core::integrations::IssueSource::Kaneo
                                {
                                    trackers::OPEN_IN_KANEO
                                } else {
                                    words::OPEN_IN_LINEAR
                                },
                            )
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                    ),
            )
            .when(!editing, |row| {
                row.child(
                    div().debug_selector(|| "linear-edit".to_owned()).child(
                        Button::new("linear-edit")
                            .ghost()
                            .dense()
                            .label(words::EDIT_ISSUE)
                            .on_click(move |_, _, cx| {
                                app.update(cx, |app, cx| app.edit_linear(true, cx));
                            }),
                    ),
                )
            })
    }

    /// The workspace button's words for `identifier` in `account` and whether
    /// it is disabled: Creating Workspace… from the click to the answer, Open
    /// Workspace while a live Workspace the app lists was made from the
    /// issue, New Workspace otherwise.
    pub(super) fn workspace_button(
        &self,
        account: IssueAccountId,
        identifier: &str,
        cx: &App,
    ) -> (&'static str, bool) {
        let app = self.app.read(cx);
        if app.issues().is_opening(account, identifier) {
            return (trackers::CREATING.get(), true);
        }
        let holds = app.live_linear_workspace(account, identifier).is_some();
        (
            if holds {
                words::OPEN_WORKSPACE.get()
            } else {
                words::NEW_WORKSPACE.get()
            },
            false,
        )
    }

    /// Returns the description of `detail` as it reads, each picture where
    /// it is written, through `pictures`. Its text is parsed once, in `cx`,
    /// so a selection holds.
    fn description_view(
        &mut self,
        detail: &IssueDetail,
        pictures: Option<Arc<dyn Resolver>>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let Some(description) = description_of(detail) else {
            return empty(words::NO_DESCRIPTION.get(), cx);
        };
        let markdown = match &self.body {
            Some((text, state)) if text == description => state.clone(),
            _ => {
                let state = cx.new(|cx| TextViewState::markdown(&placed(description), cx));
                self.body = Some((description.to_owned(), state.clone()));
                state
            }
        };
        div()
            .text_reading()
            .child(TextView::new(&markdown).plugin(Titled(pictures)))
            .into_any_element()
    }

    /// The row under the title while editing: State, Assignee and
    /// Priority, each a picker that writes on choosing. It wraps in a
    /// narrow pane.
    fn properties(&self, detail: &IssueDetail, cx: &mut Context<'_, Self>) -> AnyElement {
        let metadata = detail
            .issue
            .account
            .and_then(|account| self.app.read(cx).issues().metadata.get(&account).cloned());
        let metadata = metadata.as_ref();
        let account = detail.issue.account;
        let model = self.app.read(cx).issues();
        let state = model.offers(account, |capabilities| capabilities.update_state);
        let assignee = model.offers(account, |capabilities| capabilities.update_assignee);
        let priority = model.offers(account, |capabilities| capabilities.update_priority);
        if !(state || assignee || priority) {
            return div().into_any_element();
        }
        let pickers = h_flex()
            .debug_selector(|| "linear-properties".to_owned())
            .flex_wrap()
            .gap_x_6()
            .gap_y_3()
            .when(state, |row| {
                row.child(
                    div()
                        .debug_selector(|| "issues-edit-state".to_owned())
                        .child(labelled(
                            if detail.issue.key.source()
                                == ensemblr_core::integrations::IssueSource::Kaneo
                            {
                                trackers::KANEO_COLUMN.get()
                            } else {
                                words::STATE.get()
                            },
                            pickers::state(&self.app, detail, metadata),
                            cx,
                        )),
                )
            })
            .when(assignee, |row| {
                row.child(
                    div()
                        .debug_selector(|| "issues-edit-assignee".to_owned())
                        .child(labelled(
                            words::ASSIGNEE.get(),
                            pickers::assignee(&self.app, detail, metadata),
                            cx,
                        )),
                )
            })
            .when(priority, |row| {
                row.child(
                    div()
                        .debug_selector(|| "issues-edit-priority".to_owned())
                        .child(labelled(
                            words::PRIORITY.get(),
                            pickers::priority(&self.app, detail.issue.priority),
                            cx,
                        )),
                )
            });
        v_flex()
            .pt_3()
            .gap_1()
            .child(ensemblr_ui::settings_parts::note(
                words::APPLY_IMMEDIATELY.get(),
                cx,
            ))
            .child(pickers)
            .into_any_element()
    }

    /// The editor's foot, under the description: Cancel, which leaves
    /// editing, and Save, which writes what changed and leaves it.
    fn editor_foot(
        &self,
        title: Entity<InputState>,
        description: Entity<TextareaState>,
        cx: &App,
    ) -> AnyElement {
        let (cancel_app, save_app) = (self.app.clone(), self.app.clone());
        let failure = self.app.read(cx).issues().failure.clone().map(|why| {
            h_flex()
                .debug_selector(|| "issues-editor-failure".to_owned())
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(
                    gpui_component::Icon::new(IconName::CircleX)
                        .small()
                        .text_color(cx.theme().danger),
                )
                .child(div().text_small().text_color(cx.theme().danger).child(why))
        });
        h_flex()
            .pt_1()
            .gap_2()
            .justify_end()
            .children(failure)
            .child(
                Button::new("issues-editor-cancel")
                    .ghost()
                    .dense()
                    .label(words::CANCEL)
                    .on_click(move |_, _, cx| {
                        cancel_app.update(cx, |app, cx| app.edit_linear(false, cx));
                    }),
            )
            .child(
                Button::new("issues-editor-save")
                    .primary_action(true, cx)
                    .dense()
                    .label(words::SAVE)
                    .on_click(move |_, _, cx| {
                        save_edits(&save_app, &title, &description, cx);
                    }),
            )
            .into_any_element()
    }

    /// The title as a field where it reads; Enter saves, as Save does.
    fn title_editor(field: &Entity<InputState>) -> AnyElement {
        div().py_1().child(Input::new(field)).into_any_element()
    }

    /// The description's Markdown as a field at reading width.
    fn description_editor(field: &Entity<TextareaState>) -> AnyElement {
        Textarea::new(field)
            .h(px(DESCRIPTION_EDITOR))
            .into_any_element()
    }

    /// The fields of the issue being edited, made once per issue.
    fn editor_fields(
        &mut self,
        detail: &IssueDetail,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> &EditorFields {
        let current = self
            .fields
            .as_ref()
            .is_some_and(|fields| fields.key == detail.issue.key);
        if !current {
            self.fields = None;
        }
        let app = self.app.clone();
        self.fields.get_or_insert_with(|| {
            let title = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder_following(window, cx, || words::TITLE)
                    .default_value(detail.issue.title.clone())
            });
            let description = cx.new(|cx| TextareaState::new(window, cx).submit_on_enter(false));
            description.update(cx, |input, cx| {
                input.set_value(detail.description.clone().unwrap_or_default(), window, cx);
            });
            let body = description.clone();
            let enter = cx.subscribe(&title, move |_, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    save_edits(&app, &field, &body, cx);
                }
            });
            let draft = |this: &mut Self, event: &InputEvent, cx: &mut Context<'_, Self>| {
                if matches!(event, InputEvent::Change) {
                    this.app.update(cx, |app, _| app.linear_draft_changed());
                }
            };
            let changes = [
                cx.subscribe(&title, move |this, _, event, cx| draft(this, event, cx)),
                cx.subscribe(&description, move |this, _, event, cx| {
                    draft(this, event, cx);
                }),
            ];
            EditorFields {
                key: detail.issue.key.clone(),
                title,
                description,
                _enter: enter,
                _changes: changes,
            }
        })
    }
}

/// The title and the description as the issue held them when editing
/// began: what Save compares the fields with.
#[derive(Clone, Debug)]
struct Original {
    title: String,
    description: String,
}

impl Original {
    /// Copies the original title and description from `detail` for edit comparison.
    fn of(detail: &IssueDetail) -> Self {
        Self {
            title: detail.issue.title.clone(),
            description: detail.description.clone().unwrap_or_default(),
        }
    }
}

/// What to write for `title` and `description` against `was`: only the
/// fields that changed, and nothing when neither did.
fn edits(was: &Original, title: String, description: String) -> Option<IssuePatch> {
    let title = (title.trim() != was.title.trim()).then_some(title);
    let description = (description != was.description).then_some(description);
    (title.is_some() || description.is_some()).then(|| IssuePatch {
        title,
        description,
        ..IssuePatch::default()
    })
}

/// Save: writes what changed in the fields against the issue as it
/// stands, which an earlier Save may have moved on, then leaves editing.
fn save_edits(
    app: &Entity<crate::state::app::AppState>,
    title: &Entity<InputState>,
    description: &Entity<TextareaState>,
    cx: &mut App,
) {
    let Some(was) = app.read(cx).issues().detail.as_ref().map(Original::of) else {
        return;
    };
    let title = title.read(cx).value().to_string();
    let description = description.read(cx).value().to_string();
    let patch = edits(&was, title, description);
    app.update(cx, |app, cx| match patch {
        Some(patch) => app.save_linear_issue(patch, cx),
        None => app.edit_linear(false, cx),
    });
}

/// A section with nothing in it: one quiet line where its content goes.
fn empty(text: &'static str, cx: &App) -> AnyElement {
    div()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// Returns the comments of `detail` under their title, their pictures
/// through `pictures`, or a quiet line when it has none, in the theme of
/// `cx`. The caller's column sets the width.
fn comments(detail: &IssueDetail, pictures: Option<&Arc<dyn Resolver>>, cx: &App) -> AnyElement {
    v_flex()
        .gap_2()
        .child(section_title(words::COMMENTS.get()))
        .when(detail.comments.is_empty(), |section| {
            section.child(empty(words::NO_COMMENTS.get(), cx))
        })
        .children(detail.comments.iter().map(|comment| {
            v_flex()
                .gap_1()
                .py_2()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(div().text_small().font_weight(FontWeight::MEDIUM).child(
                    comment.author.clone().unwrap_or_else(|| {
                        super::tracker_mark(detail.issue.account).map_or_else(
                            || words::ACCOUNTS.to_string(),
                            |(_, tracker)| tracker.to_string(),
                        )
                    }),
                ))
                .child(
                    div().text_reading().child(
                        TextView::markdown(
                            SharedString::from(format!("issue-comment-{}", comment.id)),
                            placed(&comment.body).into_owned(),
                        )
                        .plugin(Titled(pictures.cloned())),
                    ),
                )
        }))
        .into_any_element()
}

/// Returns the read-only fields from `detail` using `cx`, excluding editable controls while `editing`.
fn kaneo_properties(detail: &IssueDetail, editing: bool, cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap_x_6()
        .gap_y_3()
        .debug_selector(|| "issues-kaneo-properties".to_owned())
        .children(
            kaneo_fields(detail, editing)
                .into_iter()
                .map(|(label, value)| {
                    v_flex()
                        .gap_1()
                        .items_start()
                        .child(super::note(label, cx))
                        .child(div().child(value))
                }),
        )
        .into_any_element()
}

/// Returns the plain fields from `detail`, omitting the three editor-controlled fields while `editing`.
fn kaneo_fields(detail: &IssueDetail, editing: bool) -> Vec<(&'static str, String)> {
    let fields = [
        (
            trackers::KANEO_DUE.get(),
            detail
                .due_date
                .as_deref()
                .map_or_else(|| trackers::KANEO_NO_DUE.to_string(), due_day),
        ),
        (trackers::KANEO_COLUMN.get(), detail.state_name.clone()),
        (
            words::PRIORITY.get(),
            trackers::priority(detail.issue.priority).to_owned(),
        ),
        (
            words::ASSIGNEE.get(),
            detail.issue.assignee.as_ref().map_or_else(
                || words::UNASSIGNED.to_string(),
                |person| person.name.clone(),
            ),
        ),
        (
            trackers::KANEO_LABELS.get(),
            detail
                .labels
                .iter()
                .map(|label| label.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ),
    ];
    fields
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !editing || *index == 0 || *index == 4)
        .map(|(_, field)| field)
        .collect()
}

/// Returns the day of `due`, a due date as Kaneo sends it, in the system's
/// date format: a plain day, or the local day of a timestamp. Any other text
/// stays as it is.
fn due_day(due: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(due)
        .map(|at| at.with_timezone(&chrono::Local).date_naive())
        .or_else(|_| due.parse::<chrono::NaiveDate>())
        .map_or_else(|_| due.to_owned(), ensemblr_ui::clock::date)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_due_date_reads_as_the_system_writes_dates() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let written = ensemblr_ui::clock::date(day);
        assert_eq!(super::due_day("2026-12-31"), written);
        let noon = day
            .and_hms_opt(12, 0, 0)
            .and_then(|noon| noon.and_local_timezone(chrono::Local).single())
            .unwrap();
        assert_eq!(super::due_day(&noon.to_rfc3339()), written);
        assert_eq!(super::due_day("someday"), "someday");
    }

    /// Verifies edit mode retains only fields that have no editor control.
    #[test]
    fn editing_kaneo_detail_does_not_repeat_editable_properties() {
        let detail = crate::ui::snapshots::issues_view::kaneo_fixture(true)
            .detail
            .unwrap();
        let fields = super::kaneo_fields(&detail, true);
        assert_eq!(
            fields.iter().map(|(label, _)| *label).collect::<Vec<_>>(),
            vec![
                crate::strings::integrations::trackers::KANEO_DUE.get(),
                crate::strings::integrations::trackers::KANEO_LABELS.get()
            ]
        );
        assert_eq!(super::kaneo_fields(&detail, false).len(), 5);
    }

    use super::{Original, edits};

    fn was() -> Original {
        Original {
            title: "Install Ensemblr".to_owned(),
            description: "## Goal".to_owned(),
        }
    }

    #[test]
    fn save_writes_only_the_fields_that_changed() {
        let patch = edits(&was(), "Install it".to_owned(), "## Goal".to_owned());
        let patch = patch.expect("the title changed");
        assert_eq!(patch.title.as_deref(), Some("Install it"));
        assert_eq!(patch.description, None);

        let patch = edits(&was(), "Install Ensemblr".to_owned(), "## Aim".to_owned());
        let patch = patch.expect("the description changed");
        assert_eq!(patch.title, None);
        assert_eq!(patch.description.as_deref(), Some("## Aim"));
    }

    #[test]
    fn save_with_nothing_changed_writes_nothing() {
        assert!(edits(&was(), "Install Ensemblr ".to_owned(), "## Goal".to_owned()).is_none());
    }
}
