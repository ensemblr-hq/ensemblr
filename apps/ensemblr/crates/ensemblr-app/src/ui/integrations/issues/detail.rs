//! The open issue's reading pane: its identity, description, properties and
//! comments. `editor` holds what changes it.

use std::sync::Arc;

use crate::model::issues::pictures::{names, placed};
use ensemblr_client::integrations::{ForgeIssueRow, IssueDetail};
use ensemblr_core::integrations::{IssueAccountId, IssueSource};
use ensemblr_ui::markdown::{Resolver, Titled};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::{TextView, TextViewState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::editor::{assignee_names, forge_notes, their_title};
use super::toolbar::origin_mark;
use super::{IssuesView, READING, description_of, pictures, quiet, section_title, tag};
use crate::model::issue_mark::{of_issue, state_label};
use crate::model::issues::IssuesModel;
use crate::model::issues::forge_open::ForgeOpen;
use crate::model::issues::origin::{IssueOrigin, forge_of};
use crate::strings::integrations::forge_issues as forge_words;
use crate::strings::integrations::linear as words;
use crate::strings::integrations::trackers;

impl IssuesView {
    /// The reading pane: the issue in `model`, its description and comments;
    /// while editing, the title and description are fields in place, made in
    /// `window` through `cx`. Returns the pane.
    ///
    /// Closed, the fields go, so the next Edit starts from the issue, not
    /// from a cancelled draft. The identity row is measured with the room
    /// above it, for the toasts of a window too narrow for the list. The
    /// issue reads in the answers' column, centred in a wide pane. A GitHub or
    /// GitLab issue the signed-in user may not rewrite keeps its text as it
    /// reads.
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
        let forge = forge_of(&detail.issue);
        let open = forge.and(model.forge_open.as_ref());
        let pictures = model
            .offers_issue(&detail.issue, |capabilities| capabilities.assets)
            .then(|| pictures::resolver(&model.assets, forge.map(|_| page_of(model, detail))));
        let fields = (model.editing && open.is_none_or(|open| open.may.text)).then(|| {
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
        let identity = self.identity(detail, open, model.editing, cx);
        let head = self.head_top.measure(div().pt_4().child(identity), cx);
        let column = || v_flex().w_full().max_w(px(READING));
        let notes = open
            .zip(forge)
            .and_then(|(open, _)| forge_notes(open, model.editing, cx));
        let their_title = open
            .zip(forge)
            .and_then(|(open, forge)| their_title(open, detail, forge, cx));
        let conflict = open
            .zip(forge)
            .and_then(|(open, forge)| self.conflict(open, detail, forge, window, cx));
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
                    .children(their_title)
                    .when(forge.is_none(), |head| {
                        head.child(
                            h_flex()
                                .gap_2()
                                .text_small()
                                .text_color(ensemblr_ui::ink::meta(cx))
                                .children(place_of(detail)),
                        )
                    })
                    .when(model.editing, |head| {
                        head.child(self.properties(detail, open, cx))
                    }),
            )
            .when(
                forge.is_some() || detail.issue.key.source() == IssueSource::Kaneo,
                |pane| {
                    pane.child(column().child(properties_shown(detail, open, model.editing, cx)))
                },
            )
            .children(notes.map(|notes| column().child(notes)))
            .child(
                column()
                    .gap_2()
                    .child(section_title(words::DESCRIPTION.get()))
                    .child(description)
                    .when(model.editing, |body| {
                        body.children(conflict)
                            .child(self.editor_foot(fields.clone(), open, cx))
                    }),
            )
            .when(
                model.offers_issue(&detail.issue, |capabilities| capabilities.comments),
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
    /// edit actions. `open` is what a GitHub or GitLab issue holds beside its
    /// detail. Edit is hidden while `editing`, and when nothing may be changed.
    /// Where the row is too narrow the actions wrap together, and keep to the
    /// right edge. `cx` draws the marks.
    fn identity(
        &self,
        detail: &IssueDetail,
        open: Option<&ForgeOpen>,
        editing: bool,
        cx: &App,
    ) -> Div {
        let url = detail.issue.url.clone();
        let app = self.app.clone();
        let source = detail.issue.key.source();
        let forge = forge_of(&detail.issue);
        let number = match (forge, &detail.issue.container) {
            (Some(_), Some(repository)) => {
                format!("{}{}", repository.key, detail.issue.identifier)
            }
            _ => detail.issue.identifier.clone(),
        };
        let editable = forge.is_none()
            || open.is_some_and(|open| open.may.text || open.may.state || open.may.assignees);
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "issues-tag".to_owned())
                    .child(tag(number, cx)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(ensemblr_ui::status_mark::issue_mark(
                        of_issue(&detail.issue),
                        cx,
                    ))
                    .child(state_label(&detail.issue).to_owned()),
            )
            .child(
                h_flex()
                    .ml_auto()
                    .gap_2()
                    .when(!editing, |row| {
                        row.children(self.workspace_action(detail, open, cx))
                    })
                    .child(
                        div()
                            .debug_selector(|| "linear-open-in-linear".to_owned())
                            .child(
                                Button::new("linear-open-in-linear")
                                    .ghost()
                                    .dense()
                                    .icon(IconName::ExternalLink)
                                    .label(match source {
                                        IssueSource::Kaneo => trackers::OPEN_IN_KANEO.to_string(),
                                        IssueSource::Linear => words::OPEN_IN_LINEAR.to_string(),
                                        IssueSource::Github | IssueSource::Gitlab => {
                                            trackers::open_in_forge(source)
                                        }
                                    })
                                    .on_click(move |_, _, cx| cx.open_url(&url)),
                            ),
                    )
                    .when(!editing && editable, |row| {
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
                    }),
            )
    }

    /// Returns the button that makes or opens the Workspace of `detail`, read
    /// through `cx`, or none where there is nothing to start: an account's
    /// issue needs its account, and a closed GitHub or GitLab issue offers
    /// only a Workspace that is already there. One whose batch holds the issue
    /// counts as there, and is only named while its Machine is away. `open` is
    /// what the forge issue holds beside its detail.
    fn workspace_action(
        &self,
        detail: &IssueDetail,
        open: Option<&ForgeOpen>,
        cx: &App,
    ) -> Option<AnyElement> {
        let state = self.app.read(cx);
        let id = open.and_then(|open| open.id.as_deref());
        let holder = state.issue_holder(&detail.issue, id);
        if let Some(away) = holder.filter(|held| state.store().workspace(held.id).is_none()) {
            let named = crate::strings::board::issue_held(away.name.as_str());
            return Some(held_away(named, cx));
        }
        let held = holder.is_some();
        let app = self.app.clone();
        let exact = detail.issue.clone();
        let button = |label: &'static str, creating: bool| {
            Button::new("linear-new-workspace")
                .outline()
                .dense()
                .label(label)
                .tip(label)
                .disabled(creating)
        };
        if forge_of(&detail.issue).is_some() {
            let row = ForgeIssueRow {
                issue: exact,
                id: open?.id.clone(),
            };
            let live = held || state.live_forge_workspace(&row).is_some();
            if !live && row.issue.state.is_terminal() {
                return None;
            }
            let label = if live {
                words::OPEN_WORKSPACE.get()
            } else {
                words::NEW_WORKSPACE.get()
            };
            return Some(
                div()
                    .debug_selector(|| "issues-new-workspace".to_owned())
                    .child(button(label, false).on_click(move |_, window, cx| {
                        crate::ui::integrations::trackers::choose_forge_issue(
                            &app, &row, window, cx,
                        );
                    }))
                    .into_any_element(),
            );
        }
        let account = detail.issue.account?;
        let identifier = detail.issue.identifier.clone();
        let (label, creating) = self.workspace_button(account, &identifier, cx);
        let live = held || state.live_kaneo_workspace(&detail.issue, cx).is_some();
        let label = if live && !creating {
            words::OPEN_WORKSPACE.get()
        } else {
            label
        };
        let kaneo = matches!(
            detail.issue.key,
            ensemblr_core::integrations::TrackerKey::Kaneo { .. }
        );
        Some(
            button(label, creating)
                .on_click(move |_, window, cx| {
                    if kaneo {
                        crate::ui::integrations::trackers::choose_issue(&app, &exact, window, cx);
                        return;
                    }
                    app.update(cx, |app, cx| {
                        app.work_on_linear_issue(&exact, window.window_handle(), cx);
                    });
                })
                .into_any_element(),
        )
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
}

/// Says `named`, the Workspace whose batch holds the open issue on a Machine
/// that is away, where its button would be, in the theme of `cx`.
fn held_away(named: String, cx: &App) -> AnyElement {
    div()
        .debug_selector(|| "issues-held".to_owned())
        .min_w_0()
        .truncate()
        .text_small()
        .text_color(ensemblr_ui::ink::meta(cx))
        .child(named)
        .into_any_element()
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
                .child(
                    div().text_small().font_weight(FontWeight::MEDIUM).child(
                        comment
                            .author
                            .clone()
                            .unwrap_or_else(|| unsigned_author(detail)),
                    ),
                )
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

/// Returns who a comment of `detail` with no author is signed as: its
/// tracker or forge.
fn unsigned_author(detail: &IssueDetail) -> String {
    if let Some(forge) = forge_of(&detail.issue) {
        return forge_words::source_name(forge).to_owned();
    }
    detail
        .issue
        .account
        .and_then(|account: IssueAccountId| origin_mark(IssueOrigin::Account(account)))
        .map_or_else(
            || words::ACCOUNTS.to_string(),
            |(_, tracker)| tracker.to_string(),
        )
}

/// Returns the page of the GitHub or GitLab issue `detail` for its pictures.
/// They are named only when `model` holds one that could not be fetched, since
/// only its card shows the name.
fn page_of(model: &IssuesModel, detail: &IssueDetail) -> pictures::ForgePage {
    let comments = detail.comments.iter().map(|comment| comment.body.as_str());
    let texts = detail.description.as_deref().into_iter().chain(comments);
    pictures::ForgePage {
        url: detail.issue.url.clone(),
        names: if model.assets.values().any(Result::is_err) {
            texts.flat_map(names).collect()
        } else {
            std::collections::BTreeMap::new()
        },
    }
}

/// Returns where the Tracker issue of `detail` lives, as the line under its
/// title says it: its organization and its project. A GitHub or GitLab issue's
/// tag names its repository already.
fn place_of(detail: &IssueDetail) -> Vec<String> {
    detail
        .issue
        .owner
        .iter()
        .map(|owner| owner.name.clone())
        .chain(detail.issue.project_name.clone())
        .collect()
}

/// Returns the read-only fields from `detail` using `cx`: Kaneo's, or a GitHub
/// or GitLab issue's `open` assignees and labels. Editor-controlled fields are
/// left out while `editing`.
fn properties_shown(
    detail: &IssueDetail,
    open: Option<&ForgeOpen>,
    editing: bool,
    cx: &App,
) -> AnyElement {
    let fields = if forge_of(&detail.issue).is_some() {
        forge_fields(detail, open, editing)
    } else {
        kaneo_fields(detail, editing)
    };
    h_flex()
        .flex_wrap()
        .gap_x_6()
        .gap_y_3()
        .debug_selector(|| "issues-kaneo-properties".to_owned())
        .children(fields.into_iter().map(|(label, value)| {
            v_flex()
                .max_w_full()
                .gap_1()
                .items_start()
                .child(super::note(label, cx))
                .child(div().max_w_full().child(value))
        }))
        .into_any_element()
}

/// Returns the fields of a GitHub or GitLab issue: everyone who has it, from
/// `open`, unless `editing` picks them, and its labels when it has any.
fn forge_fields(
    detail: &IssueDetail,
    open: Option<&ForgeOpen>,
    editing: bool,
) -> Vec<(&'static str, String)> {
    let assignees = open
        .filter(|_| !editing)
        .map(|open| (words::ASSIGNEE.get(), assignee_names(open)));
    let labels = (!detail.labels.is_empty()).then(|| {
        (
            trackers::KANEO_LABELS.get(),
            detail
                .labels
                .iter()
                .map(|label| label.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        )
    });
    assignees.into_iter().chain(labels).collect()
}

/// Returns the plain fields from `detail`, omitting the three editor-controlled fields while `editing`.
fn kaneo_fields(detail: &IssueDetail, editing: bool) -> Vec<(&'static str, String)> {
    let fields = [
        (
            trackers::KANEO_DUE.get(),
            detail.due_date.as_deref().map_or_else(
                || trackers::KANEO_NO_DUE.to_string(),
                ensemblr_ui::clock::day_of,
            ),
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

#[cfg(test)]
mod tests {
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
}
