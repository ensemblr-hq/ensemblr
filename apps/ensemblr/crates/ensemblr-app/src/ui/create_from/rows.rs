//! The Create from… results, with the selected row's actions and feedback.

use std::rc::Rc;

use ensemblr_client::{PullRequestInfo, SourceRequest};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, TrackerIssue};
use ensemblr_ui::dialog;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::{DISABLED_OPACITY, Fill};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Div, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, StyledText, TextLayout,
    canvas, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex, v_flex};

use super::filters::issue_tag;
use super::{Act, CreateFrom, Line, ROW, RowKey, VISIBLE, empty_view, ready};
use crate::model::create_from::{self, Pick, Tab};
use crate::model::trackers::{self, AssigneeFilter};
use crate::strings::create_from as words;

impl CreateFrom {
    /// Returns rows for the current tab, the search `text` and the filters
    /// from the sources in `cx`.
    ///
    /// A Workspace made in another clone than the one listed can only start
    /// from a branch the remote has, which then needs no Remote tag, and only
    /// that clone's Workspaces hold one.
    pub(super) fn lines(&self, text: &str, cx: &App) -> Vec<Line> {
        let app = self.app.read(cx);
        let (store, project) = (app.store(), self.project);
        let destination = self.destination(app);
        let elsewhere = app.project_key(project).env != destination;
        let holder = app.clone_on(project, destination);
        match self.tab {
            Tab::PullRequests => ready(&self.pulls)
                .map(|pulls| {
                    create_from::pulls(pulls, text)
                        .into_iter()
                        .filter_map(|at| pulls.get(at))
                        .map(|pull| Line {
                            key: RowKey::Source(format!("pull-{}", pull.number).into()),
                            glyph: Icon::default().path("icons/git-pull-request.svg"),
                            lead: Some(create_from::pull_label(pull).into()),
                            title: pull.title.clone().into(),
                            tag: Some(pull_tag(pull).into()),
                            act: Act::Source(create_from::pull_pick(store, holder, pull)),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            Tab::Branches => ready(&self.branches)
                .map(|branches| {
                    create_from::branches(branches, text)
                        .into_iter()
                        .filter_map(|at| branches.get(at))
                        .filter(|branch| !elsewhere || branch.remote)
                        .map(|branch| Line {
                            key: RowKey::Source(format!("branch-{}", branch.name).into()),
                            glyph: Icon::default().path("icons/git-branch.svg"),
                            lead: None,
                            title: branch.name.clone().into(),
                            tag: (!branch.local && !elsewhere).then(|| words::REMOTE.into()),
                            act: Act::Source(create_from::branch_pick(
                                store,
                                (holder, elsewhere),
                                branch,
                            )),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            Tab::Issues => {
                let issues = app.backlog_issues_for(project);
                let (_, _, multiple, organization) = &self.made_at;
                let chosen = self.issue_project(cx);
                trackers::picker(issues, project, text, &AssigneeFilter::Anyone)
                    .into_iter()
                    .filter_map(|at| issues.get(at))
                    .filter(|issue| {
                        create_from::keeps(issue, organization.as_ref(), chosen.as_ref())
                    })
                    .map(|issue| Line {
                        key: RowKey::Issue(issue.key.clone()),
                        glyph: issue_glyph(issue),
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
            let note = self.status(cx);
            return empty_view(note, ROW * 2., &self.app, Some(self.project), cx);
        }
        let height = ensemblr_ui::result_list::list_height(count, ROW, VISIBLE);
        let selected = self.selected_key().cloned();
        let this = cx.entity().downgrade();
        let widest = (self.tab == Tab::Issues)
            .then(|| widest(rows.iter().filter_map(|line| line.lead.as_ref())))
            .flatten();
        let (creating, failed) = (
            self.creating.as_ref().map(|(key, _)| key.clone()),
            self.failed.clone(),
        );
        let cloning = self
            .cloning
            .map(|env| crate::strings::picker::cloning(&self.app.read(cx).machine_name(env)));
        let cut = self.cut;
        let list = uniform_list("create-from-rows", count, move |range, _, cx| {
            range
                .filter_map(|at| Some((at, rows.get(at)?)))
                .map(|(at, line)| {
                    let shown = Shown {
                        widest: widest.clone(),
                        selected: selected.as_ref() == Some(&line.key),
                        creating: creating.as_ref().map(|key| *key == line.key),
                        cloning: cloning.as_deref(),
                        failed: failed
                            .as_ref()
                            .filter(|(key, _)| *key == line.key)
                            .map(|(_, why)| why.as_str()),
                        cut,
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

impl CreateFrom {
    /// Why the selected row's Workspace couldn't be made, in full under the
    /// list, when its row cut it.
    pub(super) fn cut_failure(&self, cx: &App) -> Option<Div> {
        let (_, why) = self
            .failed
            .as_ref()
            .filter(|(key, _)| self.cut && Some(key) == self.selected_key())?;
        Some(
            div()
                .debug_selector(|| "create-from-failed-below".to_owned())
                .text_small()
                .text_color(cx.theme().danger)
                .pb_2()
                .child(SharedString::from(why.clone())),
        )
    }
}

/// The glyph of the service `issue` is read from.
pub(crate) fn issue_glyph(issue: &TrackerIssue) -> Icon {
    match issue.key.source() {
        IssueSource::Github => crate::ui::forge_mark::forge_icon(Some(Forge::Github)),
        IssueSource::Gitlab => crate::ui::forge_mark::forge_icon(Some(Forge::Gitlab)),
        IssueSource::Kaneo => Icon::default().path("icons/kaneo.svg"),
        IssueSource::Linear => Icon::default().path("icons/linear.svg"),
    }
}

/// The longest of `leads`, which the lead column of a list is as wide as.
pub(crate) fn widest<'a>(
    leads: impl IntoIterator<Item = &'a SharedString>,
) -> Option<SharedString> {
    leads
        .into_iter()
        .max_by_key(|lead| lead.chars().count())
        .cloned()
}

/// What a row's columns say, in Create from… and the Issues view's picker.
pub(crate) struct Columns {
    /// Its mark.
    pub(crate) glyph: Icon,
    /// Its number or identifier, in the code face.
    pub(crate) lead: Option<SharedString>,
    /// The longest lead of the list, when titles are to start at one place.
    pub(crate) widest: Option<SharedString>,
    /// Its title or name.
    pub(crate) title: SharedString,
    /// The pill after the title.
    pub(crate) tag: Option<SharedString>,
}

/// The row `id` showing `columns`, `selected` or not, with `below` under its
/// title; the caller adds what it does and what ends it. While `busy`, with a
/// Workspace being made, it can't be picked: it shows no hover and no hand
/// cursor, and is dimmed unless it is the row picked. `cx` supplies the theme.
pub(crate) fn columns(
    id: SharedString,
    columns: Columns,
    (selected, busy): (bool, bool),
    below: Option<AnyElement>,
    cx: &App,
) -> Stateful<Div> {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .id(id)
        .w_full()
        .h(px(ROW))
        .gap_3()
        .px_3()
        .rounded(cx.theme().radius)
        .when(!busy, gpui::Styled::cursor_pointer)
        .when(busy && !selected, |row| row.opacity(DISABLED_OPACITY))
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .when(!selected && !busy, |row| {
            row.hover(|row| row.bg(Fill::Hover.color(cx)))
        })
        .child(columns.glyph.size(px(16.)).text_color(muted))
        .when_some(columns.lead, |row, lead| {
            row.child(
                v_flex()
                    .flex_none()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_small()
                    .text_color(muted)
                    .when_some(columns.widest, |column, widest| {
                        column.child(div().h_0().invisible().child(widest))
                    })
                    .child(lead),
            )
        })
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().text_body().child(columns.title))
                .children(below),
        )
        .when_some(columns.tag, |row, tag| {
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
}

/// How a row shows besides its line.
struct Shown<'a> {
    /// The longest lead of the list, on a list whose titles line up.
    widest: Option<SharedString>,
    /// The keyboard's row.
    selected: bool,
    /// While a Workspace is made: whether it is this row's.
    creating: Option<bool>,
    /// While the repository is cloned for it, what says so.
    cloning: Option<&'a str>,
    /// Why this row's Workspace couldn't be made.
    failed: Option<&'a str>,
    /// The failure didn't fit its row, so the selected row leaves it to the
    /// line under the list.
    cut: bool,
}

/// Row `at`: its glyph, number, title and tag, and, selected, its buttons;
/// its Workspace on its way, "Creating…" whether selected or not, with the
/// clone it waits for under its title; why it couldn't be made there, with
/// Try again. `shown` holds the
/// visual state, `this` handles clicks, and `cx` supplies the theme.
fn row(
    at: usize,
    line: &Line,
    shown: &Shown<'_>,
    this: &gpui::WeakEntity<CreateFrom>,
    cx: &App,
) -> AnyElement {
    let selected = shown.selected;
    let pick = this.clone();
    let key = line.key.clone();
    let cloning = shown.cloning.filter(|_| shown.creating == Some(true));
    let below = cloning
        .map(|line| ("cloning", line, cx.theme().muted_foreground))
        .or_else(|| {
            shown
                .failed
                .filter(|_| !(selected && shown.cut))
                .map(|why| ("failed", why, cx.theme().danger))
        })
        .map(|(state, words, color)| {
            let words = SharedString::from(words.to_owned());
            let text = StyledText::new(words.clone());
            let watch = (state == "failed" && selected)
                .then(|| watch_cut(text.layout().clone(), words.clone(), this.clone()));
            div()
                .id(SharedString::from(format!("create-from-{state}-{at}")))
                .debug_selector(move || format!("create-from-{state}-{at}"))
                .truncate()
                .text_small()
                .text_color(color)
                .tip(words)
                .child(text)
                .children(watch)
                .into_any_element()
        });
    let contents = Columns {
        glyph: line.glyph.clone(),
        lead: line.lead.clone(),
        widest: shown.widest.clone(),
        title: line.title.clone(),
        tag: line.tag.clone(),
    };
    let id = SharedString::from(format!("create-from-{key:?}"));
    columns(
        id,
        contents,
        (selected, shown.creating.is_some()),
        below,
        cx,
    )
    .debug_selector(move || format!("create-from-row-{at}"))
    .on_click(move |event, window, cx| {
        let _gone = pick.update(cx, |this, cx| {
            if event.click_count() >= 2 && this.selected_key() == Some(&key) {
                dialog::submit(window, cx);
            } else if this.creating.is_none() && this.rows.iter().any(|row| row.key == key) {
                this.selected = Some(key.clone());
                cx.notify();
            }
        });
    })
    .map(|row| match shown.creating {
        Some(true) => row
            .children(cloning.map(|_| cancel()))
            .child(creating("create-from-creating")),
        Some(false) if selected => row.child(buttons(line, (true, false), this)),
        _ if selected => {
            let failed = shown.failed.is_some();
            row.child(buttons(line, (false, failed), this))
        }
        _ => row,
    })
    .into_any_element()
}

/// Tells `dialog` that the failure `words`, laid out by `layout`, didn't fit
/// its row's one line.
///
/// # Remarks
///
/// The text is measured before anything paints, and a truncating line's
/// layout then holds what it kept, so this compares the two.
fn watch_cut(
    layout: TextLayout,
    words: SharedString,
    dialog: gpui::WeakEntity<CreateFrom>,
) -> impl IntoElement {
    canvas(
        move |_, _, cx| {
            if layout.text() == words.as_ref() {
                return;
            }
            cx.defer(move |cx| {
                let _gone = dialog.update(cx, |dialog, cx| {
                    dialog.cut = true;
                    cx.notify();
                });
            });
        },
        |_, (), _, _| {},
    )
    .absolute()
}

/// The tag of `pull`'s row: its author, the repository another repository's
/// head is in, and that it is a draft.
fn pull_tag(pull: &PullRequestInfo) -> String {
    let from = if pull.cross_repository {
        words::author_from(&pull.author, pull.head_repository.as_deref())
    } else {
        pull.author.clone()
    };
    if pull.draft {
        words::author_draft(&from)
    } else {
        from
    }
}

/// Cancel beside "Creating…" while the repository is cloned: it leaves the
/// dialog as Escape does, so no Workspace is made.
fn cancel() -> Button {
    Button::new("create-from-cancel")
        .debug_selector(|| "create-from-cancel".to_owned())
        .ghost()
        .dense()
        .label(crate::strings::integrations::trackers::PICKER_CANCEL)
        .on_click(|_, window, cx| {
            cx.stop_propagation();
            dialog::dismiss(window, cx);
        })
}

/// The button of a New Workspace dialog, `id`, while its Workspace is made:
/// a spinner and "Creating…". Loading keeps the button's colors while
/// preventing presses.
pub(crate) fn creating(id: &'static str) -> AnyElement {
    Button::new(id)
        .primary()
        .dense()
        .icon(Icon::default().path("icons/loader-circle.svg"))
        .loading(true)
        .label(words::CREATING)
        .into_any_element()
}

/// The ↵ that says Enter presses a New Workspace dialog's primary button.
pub(crate) fn enter_mark() -> Div {
    div().ml_1().opacity(0.6).child("↵")
}

/// The selected row's buttons: what Enter does, with ↵ in it, and New
/// branch beside Open or Continue; none pressable while another row's
/// Workspace is made (`busy`), and Try again on a one-button row whose
/// Workspace couldn't be made (`failed`). The actions for `line` dispatch to
/// `this`.
fn buttons(
    line: &Line,
    (busy, failed): (bool, bool),
    this: &gpui::WeakEntity<CreateFrom>,
) -> AnyElement {
    let act = &line.act;
    let button = |id: &'static str, label: &'static str, enter: bool, duplicate: bool| {
        let this = this.clone();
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
                let _gone = this.update(cx, |this, _| this.new_branch = duplicate);
                dialog::submit(window, cx);
            });
        if enter {
            button.primary().child(enter_mark())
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
        Act::Source(Pick::New { source }) => {
            let create = button("create-from-create", words::CREATE.get(), true, false);
            row.child(match source {
                SourceRequest::PullRequest { .. } => create.tip(words::FORK_TIP),
                _ => create,
            })
        }
        Act::Issue(_) => row.child(button(
            "create-from-create",
            words::CREATE.get(),
            true,
            false,
        )),
    }
    .into_any_element()
}
