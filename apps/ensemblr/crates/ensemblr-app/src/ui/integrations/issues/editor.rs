//! The open issue's editor: the property pickers under the title, the title
//! and description fields, the foot with Save, and what an edit of a GitHub or
//! GitLab issue says of itself.

use ensemblr_client::integrations::{ForgeIssueOutcome, IssueDetail, IssuePatch};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::IssueSource;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::{EditorFields, IssuesView, labelled, pickers};
use crate::model::issues::forge_open::ForgeOpen;
use crate::model::issues::pictures::placed;
use crate::strings::integrations::forge_issues as forge_words;
use crate::strings::integrations::linear as words;
use crate::strings::integrations::trackers;

/// How tall the description's editor starts: it edits at reading length.
const DESCRIPTION_EDITOR: f32 = 220.;

impl IssuesView {
    /// The row under the title while editing `detail`: State, Assignee and
    /// Priority, each a picker that writes on choosing. It wraps in a
    /// narrow pane. `forge` is the open GitHub or GitLab issue's state and
    /// rights, if it is one. `cx` reads the app. Returns the row, empty when
    /// nothing of it can be changed.
    pub(super) fn properties(
        &self,
        detail: &IssueDetail,
        forge: Option<&ForgeOpen>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let account = detail.issue.account;
        let model = self.app.read(cx).issues();
        let metadata = account.and_then(|account| model.metadata.get(&account));
        let issue = &detail.issue;
        let state = forge.map_or_else(
            || model.offers_issue(issue, |capabilities| capabilities.update_state),
            |open| open.may.state,
        );
        let assignee = forge.map_or_else(
            || model.offers_issue(issue, |capabilities| capabilities.update_assignee),
            |open| open.may.assignees,
        );
        let priority = model.offers_issue(issue, |capabilities| capabilities.update_priority);
        if !(state || assignee || priority) {
            return div().into_any_element();
        }
        let held = forge.is_some_and(|open| open.stale || open.writing.is_some());
        let state_picker = state.then(|| match forge {
            Some(_) => pickers::forge_state(&self.app, detail, held).into_any_element(),
            None => pickers::state(&self.app, detail, metadata).into_any_element(),
        });
        let assignee_picker = assignee.then(|| match forge {
            Some(open) => {
                let names = assignee_names(open);
                pickers::forge_assignees(&self.app, open, names, held).into_any_element()
            }
            None => pickers::assignee(&self.app, detail, metadata).into_any_element(),
        });
        let pickers = h_flex()
            .debug_selector(|| "linear-properties".to_owned())
            .flex_wrap()
            .gap_x_6()
            .gap_y_3()
            .when_some(state_picker, |row, picker| {
                row.child(
                    div()
                        .debug_selector(|| "issues-edit-state".to_owned())
                        .child(labelled(
                            if issue.key.source() == IssueSource::Kaneo {
                                trackers::KANEO_COLUMN.get()
                            } else {
                                words::STATE.get()
                            },
                            picker,
                            cx,
                        )),
                )
            })
            .when_some(assignee_picker, |row, picker| {
                row.child(
                    div()
                        .probe("issues-edit-assignee")
                        .debug_selector(|| "issues-edit-assignee".to_owned())
                        .child(labelled(words::ASSIGNEE.get(), picker, cx)),
                )
            })
            .when(priority, |row| {
                row.child(
                    div()
                        .debug_selector(|| "issues-edit-priority".to_owned())
                        .child(labelled(
                            words::PRIORITY.get(),
                            pickers::priority(&self.app, issue.priority),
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
    /// editing, and Save, which writes what changed and leaves it. `fields`
    /// are the title and description fields; without them there is no text to
    /// save. A GitHub or GitLab issue that `held` can't write keeps Save off.
    pub(super) fn editor_foot(
        &self,
        fields: Option<(Entity<InputState>, Entity<TextareaState>)>,
        held: bool,
        cx: &App,
    ) -> AnyElement {
        let cancel_app = self.app.clone();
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
            .when_some(fields, |foot, (title, description)| {
                let save_app = self.app.clone();
                foot.child(
                    div()
                        .debug_selector(|| "issues-editor-save".to_owned())
                        .child(
                            Button::new("issues-editor-save")
                                .primary_action(!held, cx)
                                .dense()
                                .label(words::SAVE)
                                .disabled(held)
                                .on_click(move |_, _, cx| {
                                    save_edits(&save_app, &title, &description, cx);
                                }),
                        ),
                )
            })
            .into_any_element()
    }

    /// The title as a field where it reads; Enter saves, as Save does.
    pub(super) fn title_editor(field: &Entity<InputState>) -> AnyElement {
        div().py_1().child(Input::new(field)).into_any_element()
    }

    /// The description's Markdown as a field at reading width.
    pub(super) fn description_editor(field: &Entity<TextareaState>) -> AnyElement {
        Textarea::new(field)
            .h(px(DESCRIPTION_EDITOR))
            .into_any_element()
    }

    /// The fields of `detail`, the issue being edited, made once per issue in
    /// `window` with `cx`. Returns them.
    pub(super) fn editor_fields(
        &mut self,
        detail: &IssueDetail,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> &EditorFields {
        if self
            .fields
            .as_ref()
            .is_some_and(|fields| fields.key != detail.issue.key)
        {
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

/// Returns the names of everyone `open` has, or "Unassigned".
pub(super) fn assignee_names(open: &ForgeOpen) -> String {
    if open.assignees.is_empty() {
        return words::UNASSIGNED.to_string();
    }
    open.assignees
        .iter()
        .map(|person| person.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Returns what the open GitHub or GitLab issue `open` says of itself over its
/// text, in the theme of `cx`: that it can't be changed, that it must be read
/// again, that an edit is on its way, or what the last one left undone. A
/// conflict shows what `forge` holds now, read from `detail`, so that nothing
/// is overwritten unseen. Returns nothing when there is nothing to say.
pub(super) fn forge_notes(
    open: &ForgeOpen,
    detail: &IssueDetail,
    forge: Forge,
    cx: &App,
) -> Option<AnyElement> {
    let read_only = !(open.may.text || open.may.state || open.may.assignees);
    let mut notes: Vec<AnyElement> = Vec::new();
    if read_only {
        notes.push(note_line(
            "issues-read-only",
            forge_words::READ_ONLY.get(),
            cx,
        ));
    }
    if open.stale {
        notes.push(note_line("issues-stale", forge_words::STALE.get(), cx));
    }
    if open.writing.is_some() {
        notes.push(note_line("issues-saving", forge_words::SAVING.get(), cx));
    }
    match &open.outcome {
        Some(ForgeIssueOutcome::Partly { dropped }) => {
            for field in dropped {
                notes.push(warning("issues-dropped", forge_words::dropped(*field), cx));
            }
        }
        Some(ForgeIssueOutcome::Conflict { changed }) => {
            notes.push(conflict(changed, detail, forge, cx));
        }
        Some(ForgeIssueOutcome::Saved) | None => {}
    }
    (!notes.is_empty()).then(|| v_flex().gap_2().children(notes).into_any_element())
}

/// Returns a quiet line reading `text`, which tests find as `selector`, in the
/// theme of `cx`.
fn note_line(selector: &'static str, text: &'static str, cx: &App) -> AnyElement {
    div()
        .debug_selector(move || selector.to_owned())
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// Returns a line reading `text` behind a warning mark, which tests find as
/// `selector`, in the theme of `cx`.
fn warning(selector: &'static str, text: String, cx: &App) -> AnyElement {
    h_flex()
        .debug_selector(move || selector.to_owned())
        .gap_2()
        .items_start()
        .text_small()
        .child(
            gpui_component::Icon::new(IconName::TriangleAlert)
                .small()
                .text_color(cx.theme().warning),
        )
        .child(div().flex_1().min_w_0().child(text))
        .into_any_element()
}

/// Returns the conflict's box: that `changed` moved on, then the title and the
/// description of `detail` as `forge` holds them now, in the theme of `cx`.
fn conflict(
    changed: &[ensemblr_client::integrations::ForgeIssueField],
    detail: &IssueDetail,
    forge: Forge,
    cx: &App,
) -> AnyElement {
    use ensemblr_client::integrations::ForgeIssueField as Field;
    let heading = |text: String| {
        div()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().muted_foreground)
            .child(text)
    };
    v_flex()
        .debug_selector(|| "issues-conflict".to_owned())
        .gap_2()
        .p_3()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().warning.opacity(0.4))
        .bg(cx.theme().warning.opacity(0.08))
        .child(warning(
            "issues-conflict-said",
            forge_words::conflict(changed).to_owned(),
            cx,
        ))
        .when(changed.contains(&Field::Title), |held| {
            held.child(heading(forge_words::current_title(forge)))
                .child(div().text_body().child(detail.issue.title.clone()))
        })
        .when(changed.contains(&Field::Description), |held| {
            let text = detail.description.clone().unwrap_or_default();
            held.child(heading(forge_words::current_description(forge)))
                .child(div().text_body().child(TextView::markdown(
                    "issue-conflict-description",
                    placed(&text).into_owned(),
                )))
        })
        .into_any_element()
}

/// What to write for `title` and `description` against `was_title` and
/// `was_description`, as the issue held them when editing began: only the
/// fields that changed, and `None` when neither did.
fn edits(
    was_title: &str,
    was_description: &str,
    title: String,
    description: String,
) -> Option<IssuePatch> {
    let title = (title.trim() != was_title.trim()).then_some(title);
    let description = (description != was_description).then_some(description);
    (title.is_some() || description.is_some()).then(|| IssuePatch {
        title,
        description,
        ..IssuePatch::default()
    })
}

/// Save: writes what changed in the `title` and `description` fields against
/// the issue of `app` as it stands, which an earlier Save may have moved on,
/// then leaves editing. `cx` reads the fields and the app.
fn save_edits(
    app: &Entity<crate::state::app::AppState>,
    title: &Entity<InputState>,
    description: &Entity<TextareaState>,
    cx: &mut App,
) {
    let Some(detail) = app.read(cx).issues().detail.as_ref() else {
        return;
    };
    let title = title.read(cx).value().to_string();
    let description = description.read(cx).value().to_string();
    let patch = edits(
        &detail.issue.title,
        detail.description.as_deref().unwrap_or_default(),
        title,
        description,
    );
    app.update(cx, |app, cx| match patch {
        Some(patch) => app.save_linear_issue(patch, cx),
        None => app.edit_linear(false, cx),
    });
}

#[cfg(test)]
mod tests {
    use super::edits;

    #[test]
    fn save_writes_only_the_fields_that_changed() {
        let patch = edits(
            "Install Ensemblr",
            "## Goal",
            "Install it".to_owned(),
            "## Goal".to_owned(),
        );
        let patch = patch.expect("the title changed");
        assert_eq!(patch.title.as_deref(), Some("Install it"));
        assert_eq!(patch.description, None);

        let patch = edits(
            "Install Ensemblr",
            "## Goal",
            "Install Ensemblr".to_owned(),
            "## Aim".to_owned(),
        );
        let patch = patch.expect("the description changed");
        assert_eq!(patch.title, None);
        assert_eq!(patch.description.as_deref(), Some("## Aim"));
    }

    #[test]
    fn save_with_nothing_changed_writes_nothing() {
        assert!(
            edits(
                "Install Ensemblr",
                "## Goal",
                "Install Ensemblr ".to_owned(),
                "## Goal".to_owned()
            )
            .is_none()
        );
    }
}
