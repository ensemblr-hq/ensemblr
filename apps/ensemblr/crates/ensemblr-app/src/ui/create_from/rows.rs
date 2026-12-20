//! The Create from… results, with the selected row's actions and feedback.

use std::rc::Rc;

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, TrackerKey};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex, v_flex};

use super::filters::issue_tag;
use super::{Act, CreateFrom, Line, ROW, RowKey, Selection, VISIBLE, ready};
use crate::model::create_from::{self, LinearProject, Pick, Tab};
use crate::model::trackers::{self, AssigneeFilter};
use crate::strings::create_from as words;

impl CreateFrom {
    /// Returns rows for the current tab and filters from the sources in `cx`.
    pub(super) fn lines(&self, cx: &App) -> Vec<Line> {
        let app = self.app.read(cx);
        let (store, project) = (app.store(), self.project);
        match self.tab {
            Tab::PullRequests => ready(&self.pulls)
                .map(|pulls| {
                    create_from::pulls(pulls, &self.text)
                        .into_iter()
                        .filter_map(|at| pulls.get(at))
                        .map(|pull| Line {
                            key: RowKey::Source(format!("pull-{}", pull.number).into()),
                            glyph: Icon::default().path("icons/git-pull-request.svg"),
                            lead: Some(create_from::pull_label(pull).into()),
                            title: pull.title.clone().into(),
                            tag: Some(if pull.draft {
                                words::author_draft(&pull.author).into()
                            } else {
                                pull.author.clone().into()
                            }),
                            act: Act::Source(create_from::pull_pick(store, project, pull)),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            Tab::Branches => ready(&self.branches)
                .map(|branches| {
                    create_from::branches(branches, &self.text)
                        .into_iter()
                        .filter_map(|at| branches.get(at))
                        .map(|branch| Line {
                            key: RowKey::Source(format!("branch-{}", branch.name).into()),
                            glyph: Icon::default().path("icons/git-branch.svg"),
                            lead: None,
                            title: branch.name.clone().into(),
                            tag: (!branch.local).then(|| words::REMOTE.into()),
                            act: Act::Source(create_from::branch_pick(store, project, branch)),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            Tab::Issues => {
                let issues = app.trackers.backlog.issues();
                let (_, _, multiple, organization) = &self.made_at;
                let linear_project = self.linear_project(cx);
                trackers::picker(issues, project, &self.text, &AssigneeFilter::Anyone, &[])
                    .into_iter()
                    .filter_map(|at| issues.get(at))
                    .filter(|issue| {
                        organization.as_ref().is_none_or(|selected| {
                            matches!(&issue.key, TrackerKey::Linear { organization, .. } if organization == selected)
                        }) && linear_project
                            .as_ref()
                            .is_none_or(|selected| LinearProject::of(issue).as_ref() == Some(selected))
                    })
                    .map(|issue| Line {
                        key: RowKey::Issue(issue.key.clone()),
                        glyph: match issue.key.source() {
                            IssueSource::Github => crate::ui::forge_mark::forge_icon(Some(Forge::Github)),
                            IssueSource::Gitlab => crate::ui::forge_mark::forge_icon(Some(Forge::Gitlab)),
                            IssueSource::Kaneo => Icon::new(gpui::assets::IconName::FileText),
                            IssueSource::Linear => Icon::default().path("icons/linear.svg"),
                        },
                        lead: Some(issue.identifier.clone().into()),
                        title: issue.title.clone().into(),
                        tag: issue_tag(issue, *multiple),
                        act: Act::Issue(Box::new(issue.clone())),
                    })
                    .collect()
            }
        }
    }

    /// Builds the scrollable result list in `cx`, or its status when empty.
    pub(super) fn list(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let rows = Rc::clone(&self.rows);
        let count = rows.len();
        if count == 0 {
            return status(self.status(cx), cx);
        }
        let height = ensemblr_ui::dialog::list_height(count, ROW, VISIBLE);
        let selected = self.selected_key().cloned();
        let this = cx.entity().downgrade();
        let (creating, failed) = (
            self.creating.as_ref().map(|(key, _)| key.clone()),
            self.failed.clone(),
        );
        let list = uniform_list("create-from-rows", count, move |range, _, cx| {
            range
                .filter_map(|at| Some((at, rows.get(at)?)))
                .map(|(at, line)| {
                    let shown = Shown {
                        selected: selected.as_ref() == Some(&line.key),
                        creating: creating.as_ref().map(|key| *key == line.key),
                        failed: failed
                            .as_ref()
                            .filter(|(key, _)| *key == line.key)
                            .map(|(_, why)| why.as_str()),
                    };
                    row(at, line, &shown, &this, cx)
                })
                .collect()
        })
        .h(height)
        .track_scroll(&self.scroll);
        div()
            .relative()
            .child(list)
            .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
            .into_any_element()
    }
}

/// Centers the empty-list message `text` in the rows area using the theme in `cx`.
fn status(text: String, cx: &App) -> AnyElement {
    h_flex()
        .h(px(ROW * 2.))
        .justify_center()
        .px_3()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(div().w_full().text_center().child(text))
        .into_any_element()
}

/// How a row shows besides its line.
struct Shown<'a> {
    /// The keyboard's row.
    selected: bool,
    /// While a Workspace is made: whether it is this row's.
    creating: Option<bool>,
    /// Why this row's Workspace couldn't be made.
    failed: Option<&'a str>,
}

/// Row `at`: its glyph, number, title and tag, and, selected, its buttons;
/// its Workspace on its way, "Creating…" whether selected or not; why it
/// couldn't be made under its title, with Try again. `shown` holds the
/// visual state, `this` handles clicks, and `cx` supplies the theme.
fn row(
    at: usize,
    line: &Line,
    shown: &Shown<'_>,
    this: &gpui::WeakEntity<CreateFrom>,
    cx: &App,
) -> AnyElement {
    let selected = shown.selected;
    let muted = cx.theme().muted_foreground;
    let pick = this.clone();
    let key = line.key.clone();
    h_flex()
        .id(SharedString::from(format!("create-from-{key:?}")))
        .debug_selector(move || format!("create-from-row-{at}"))
        .w_full()
        .h(px(ROW))
        .gap_3()
        .px_3()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .when(!selected, |row| {
            row.hover(|row| row.bg(Fill::Hover.color(cx)))
        })
        .on_click(move |event, window, cx| {
            let _gone = pick.update(cx, |this, cx| {
                if event.click_count() >= 2 && this.selected_key() == Some(&key) {
                    this.act(&key, false, window, cx);
                } else if this.rows.iter().any(|row| row.key == key) {
                    this.selected = Selection::Key(key.clone());
                    cx.notify();
                }
            });
        })
        .child(line.glyph.clone().size(px(16.)).text_color(muted))
        .when_some(line.lead.clone(), |row, lead| {
            row.child(
                div()
                    .flex_none()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_small()
                    .text_color(muted)
                    .child(lead),
            )
        })
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().text_body().child(line.title.clone()))
                .when_some(shown.failed, |title, why| {
                    title.child(
                        div()
                            .debug_selector(move || format!("create-from-failed-{at}"))
                            .truncate()
                            .text_small()
                            .text_color(cx.theme().danger)
                            .child(SharedString::from(why.to_owned())),
                    )
                }),
        )
        .when_some(line.tag.clone(), |row, tag| {
            row.child(
                div()
                    .flex_none()
                    .max_w(px(160.))
                    .truncate()
                    .px_2()
                    .py_1()
                    .rounded_full()
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_small()
                    .text_color(muted)
                    .tip(tag.clone())
                    .child(tag),
            )
        })
        .map(|row| match shown.creating {
            Some(true) => row.child(creating()),
            Some(false) if selected => row.child(buttons(line, (true, false), this, cx)),
            _ if selected => {
                let failed = shown.failed.is_some();
                row.child(buttons(line, (false, failed), this, cx))
            }
            _ => row,
        })
        .into_any_element()
}

/// The chosen row's button while its Workspace is made: a spinner and
/// "Creating…". Loading keeps the button's colors while preventing presses.
fn creating() -> AnyElement {
    Button::new("create-from-creating")
        .primary()
        .dense()
        .icon(Icon::default().path("icons/loader-circle.svg"))
        .loading(true)
        .label(words::CREATING)
        .into_any_element()
}

/// The selected row's buttons: what Enter does, with ↵ in it, and New
/// branch beside Open or Continue; none pressable while another row's
/// Workspace is made (`busy`), and Try again on a one-button row whose
/// Workspace couldn't be made (`failed`). The actions for `line` use the
/// theme in `cx` and dispatch to `this`.
fn buttons(
    line: &Line,
    (busy, failed): (bool, bool),
    this: &gpui::WeakEntity<CreateFrom>,
    cx: &App,
) -> AnyElement {
    let act = &line.act;
    let button = |id: &'static str, label: &'static str, enter: bool, duplicate: bool| {
        let this = this.clone();
        let key = line.key.clone();
        let one_button = matches!(act, Act::Source(Pick::New { .. }) | Act::Issue(_));
        let label = if failed && enter && one_button {
            words::TRY_AGAIN.get()
        } else {
            label
        };
        let button = Button::new(id)
            .dense()
            .label(label)
            .disabled(busy)
            .on_click(move |_, window, cx| {
                let _gone = this.update(cx, |this, cx| this.act(&key, duplicate, window, cx));
            });
        if enter {
            button.primary().child(div().ml_1().opacity(0.6).child("↵"))
        } else {
            button.outline()
        }
    };
    let new_branch = || {
        button(
            "create-from-duplicate",
            words::NEW_BRANCH.get(),
            false,
            true,
        )
        .tip(words::NEW_BRANCH_TIP)
    };
    let row = h_flex().flex_none().gap_2();
    match act {
        Act::Source(Pick::Fork) => row
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(words::FROM_A_FORK),
        Act::Source(Pick::Held { .. }) => row.child(new_branch()).child(button(
            "create-from-open",
            words::OPEN.get(),
            true,
            false,
        )),
        Act::Source(Pick::Free { .. }) => row.child(new_branch()).child(
            button("create-from-continue", words::CONTINUE.get(), true, false)
                .tip(words::CONTINUE_TIP),
        ),
        Act::Source(Pick::New { .. }) | Act::Issue(_) => row.child(button(
            "create-from-create",
            words::CREATE.get(),
            true,
            false,
        )),
    }
    .into_any_element()
}
