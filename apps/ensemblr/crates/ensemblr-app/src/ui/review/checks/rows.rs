//! The Checks tab's rows, one function a kind.

use ensemblr_client::{ChecksView, RefreshProblem, ReviewView};
use ensemblr_core::activity::Mark;
use ensemblr_core::review::pr::PrState;
use ensemblr_core::review::pr::{CheckState, PrSnapshot};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use self::branch::{branch, local_work};
use self::thread::{comment, github};
use super::ChecksTab;
use crate::command::review::ReviewCommand;
use crate::model::review::checks::{ChecksRow, Fold, Next, Section, next, tally};
use crate::state::review::ReviewState;
use crate::strings::review::{self as review_words, checks as words};
use crate::ui::review::{commands, parts};
use crate::ui::status_mark::status_mark;

mod branch;
mod thread;

/// The fields rows draw.
pub(super) struct Inputs<'a> {
    pub(super) title: &'a Entity<InputState>,
    pub(super) body: &'a Entity<TextareaState>,
    pub(super) todo: &'a Entity<InputState>,
}

/// Row `row` of `tab`.
pub(super) fn row(
    tab: &Entity<ChecksTab>,
    row: &ChecksRow,
    inputs: &Inputs<'_>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let review = tab.read(cx).review.clone();
    let state = review.read(cx);
    let checks = state.shown().checks.clone();
    let view = state.shown().review.clone();
    match row {
        // The pull request is pinned over the list; in its place the list
        // leads with what stays on this Machine.
        ChecksRow::Pull => checks
            .as_deref()
            .and_then(|checks| local_work(&review, checks, cx))
            .map_or_else(
                || gpui::Empty.into_any_element(),
                |local| div().px_3().pb_2().child(local).into_any_element(),
            ),
        ChecksRow::Editor => editor(inputs),
        ChecksRow::Fold(fold) => fold_row(tab, *fold, cx),
        ChecksRow::Heading(section) => heading(&review, *section, checks.as_deref(), &view, cx),
        ChecksRow::Check(index) => checks
            .as_deref()
            .and_then(|checks| checks.pr.as_ref())
            .and_then(|pr| pr.checks.get(*index))
            .map_or_else(
                || gpui::Empty.into_any_element(),
                |check| check_row(check, cx),
            ),
        ChecksRow::Comment(index) => comment(tab, &review, &view, *index, cx),
        ChecksRow::Github(index) => github(tab, &review, &view, *index, cx),
        ChecksRow::Todo(index) => todo(&review, &view, *index, cx),
        ChecksRow::NewTodo => div()
            .px_3()
            .py_1()
            .child(Input::new(inputs.todo).dense().w_full())
            .into_any_element(),
        ChecksRow::Branch => branch(&review, checks.as_deref(), window, cx),
        ChecksRow::Conflict(index) => conflict(&review, checks.as_deref(), *index, cx),
        ChecksRow::Preview => preview(checks.as_deref(), cx),
        ChecksRow::Empty(section) => parts::quiet(words::empty(*section), cx).into_any_element(),
    }
}

/// A button that runs `command`.
/// It waits while a request to the daemon is on its way, so a double click
/// sends once. Which actions show at all is the Checks view's own call.
pub(super) fn button(
    id: &'static str,
    label: &'static str,
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    cx: &App,
) -> Button {
    let busy = review.read(cx).busy();
    let review = review.clone();
    Button::new(id)
        .dense()
        .label(label)
        .probe(id)
        .disabled(busy)
        .on_click(move |_, window, cx| commands::run(command, &review, window, cx))
}

/// A fold's count row: its chevron and how many it holds; a click opens or
/// closes it.
fn fold_row(tab: &Entity<ChecksTab>, fold: Fold, cx: &App) -> AnyElement {
    let open = tab.read(cx).is_open(fold);
    let toggle = tab.clone();
    h_flex()
        .id(match fold {
            Fold::Passed(_) => "fold-passed",
            Fold::Resolved(_) => "fold-resolved",
            Fold::Details { .. } => "fold-details",
        })
        .mx_3()
        .h(px(28.))
        .gap_2()
        .rounded_md()
        .px_1()
        .cursor_pointer()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .hover(|style| style.bg(Fill::Quiet.color(cx)))
        .child(
            Icon::new(if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .size(px(14.)),
        )
        .child(words::fold(fold))
        .on_click(move |_, _, cx| toggle.update(cx, |tab, cx| tab.toggle_fold(fold, cx)))
        .into_any_element()
}

/// The pull request and its next action, or why there is none: the tab's
/// pinned head, so a scroll never cuts the title.
pub(super) fn pull(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
    cx: &App,
) -> AnyElement {
    let Some(checks) = checks else {
        return parts::quiet(words::LOADING, cx).pt_3().into_any_element();
    };
    if !checks.github {
        return parts::quiet(words::NOT_GITHUB, cx)
            .pt_3()
            .into_any_element();
    }
    let muted = cx.theme().muted_foreground;
    let head = match &checks.pr {
        None => v_flex()
            .gap_1()
            .child(div().text_heading().child(words::NO_PR))
            .child(div().text_body().text_color(muted).child(words::NO_PR_NEXT)),
        Some(pr) => pr_head(tab, pr, checks, cx),
    };
    v_flex()
        .px_3()
        .pt_3()
        .pb_2()
        .gap_3()
        .child(head)
        .children(merge_summary(review, checks, cx))
        .child(actions(review, checks, cx))
        .children(merge_failed(review, cx))
        .children(checks.failure.map(|failure| {
            let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
            h_flex()
                .gap_2()
                .items_start()
                .text_small()
                .text_color(muted)
                .child(div().mt(px(2.)).child(status_mark(
                    Mark::Failed {
                        failure: TurnFailure::Refusal,
                    },
                    cx,
                )))
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_1()
                        .child(words::refresh_failed(
                            failure.problem,
                            &review_words::ago(failure.since, now),
                        ))
                        // gh's sign-in, ready to copy.
                        .when(
                            failure.problem == RefreshProblem::GhNotAuthenticated,
                            |line| {
                                line.child(ensemblr_ui::parts::command_chip(
                                    "refresh-failed-command",
                                    crate::strings::review::GH_SIGN_IN,
                                    cx,
                                ))
                            },
                        ),
                )
        }))
        .into_any_element()
}

/// Why the merge couldn't be prepared, right under Merge…, with Try again,
/// which opens the merge again.
fn merge_failed(review: &Entity<ReviewState>, cx: &App) -> Option<AnyElement> {
    let failure = review.read(cx).merge_failure()?.clone();
    let retry = review.clone();
    let body = h_flex()
        .w_full()
        .items_start()
        .justify_between()
        .gap_2()
        .child(
            v_flex()
                .min_w_0()
                .gap_1()
                .child(format!(
                    "{} {}",
                    crate::strings::review::dialogs::MERGE_FAILED_LINE,
                    failure.why
                ))
                .children(failure.command.map(|command| {
                    ensemblr_ui::parts::command_chip("merge-failed-command", command, cx)
                })),
        )
        .child(
            Button::new("merge-try-again")
                .outline()
                .dense()
                .label(crate::strings::review::surface::TRY_AGAIN)
                .on_click(move |_, window, cx| {
                    crate::ui::review::dialogs::merge(retry.clone(), window, cx);
                }),
        );
    Some(ensemblr_ui::settings_parts::alert_of(
        IconName::CircleX,
        ensemblr_ui::theme::hues(cx).failed,
        body,
        cx,
    ))
}

/// What blocks the merge or what it merges, then what it leaves open,
/// over an open pull request: one place for the decision, the sections
/// below for the details.
fn merge_summary(
    review: &Entity<ReviewState>,
    checks: &ChecksView,
    cx: &App,
) -> Option<AnyElement> {
    let pr = checks.pr.as_ref()?;
    if !matches!(pr.state, PrState::Draft | PrState::Open) {
        return None;
    }
    let shown = &review.read(cx).shown().review;
    let conflicts = &checks.conflicts;
    let facts = words::MergeFacts {
        ahead: checks.git.ahead,
        base: pr.pr.base.as_str(),
        checks: tally(&pr.checks),
        conflicts: conflicts.in_progress.len() + conflicts.against_base.len(),
        open_todos: shown.todos.iter().filter(|todo| !todo.done).count(),
        unresolved: crate::model::review::checks::unresolved(shown),
    };
    let (verdict, details) = words::merge_summary(&facts);
    Some(
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .child(verdict),
            )
            .children(details.map(|details| {
                div()
                    .text_small()
                    .text_color(ensemblr_ui::ink::meta(cx))
                    .child(details)
            }))
            .into_any_element(),
    )
}

/// The pull request's title, Edit beside it while it can change, then
/// its pill and branches. Refresh and Open sit on the tab line
/// ([`tools`]), which has no room for a third at the narrowest window.
fn pr_head(tab: &Entity<ChecksTab>, pr: &PrSnapshot, checks: &ChecksView, cx: &App) -> gpui::Div {
    let editable = matches!(pr.state, PrState::Draft | PrState::Open);
    let edit = tab.clone();
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .w_full()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_heading()
                        .line_clamp(TITLE_LINES)
                        .text_ellipsis()
                        .child(pr.title.clone()),
                )
                .when(editable, |row| {
                    row.child(
                        Button::new("pr-edit")
                            .ghost()
                            .dense()
                            .flex_none()
                            .icon(Icon::default().path("icons/pencil.svg"))
                            .tip(words::EDIT_PR)
                            .on_click(move |_, _, cx| edit.update(cx, ChecksTab::toggle_editing)),
                    )
                }),
        )
        .child(
            h_flex()
                .min_w_0()
                .gap_2()
                .children(checks.pill.map(|pill| parts::pr_pill(pill, cx)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_small()
                        .text_color(ensemblr_ui::ink::meta(cx))
                        .child(words::branches(
                            pr.pr.number,
                            pr.pr.head.as_str(),
                            pr.pr.base.as_str(),
                        )),
                ),
        )
}

/// How many lines the pinned title takes before its ellipsis.
const TITLE_LINES: usize = 3;

/// The pull request's tools for the tab line: Edit, Refresh and Open on
/// GitHub over a pull request; Refresh and Create manually before one.
pub(crate) fn tools(tab: &Entity<ChecksTab>, cx: &App) -> Option<AnyElement> {
    let review = tab.read(cx).review.clone();
    let checks = review.read(cx).shown().checks.clone()?;
    if !checks.github {
        return None;
    }
    let icon = |id: &'static str, icon: Icon, tip: &'static str| {
        Button::new(id).ghost().dense().icon(icon).tip(tip)
    };
    let refresh = {
        let review = review.clone();
        icon("pr-refresh", IconName::RefreshCw.into(), words::REFRESH).on_click(
            move |_, window, cx| {
                commands::run(ReviewCommand::RefreshChecks, &review, window, cx);
            },
        )
    };
    let row = h_flex().flex_none().gap_1();
    let row = match &checks.pr {
        None => row.child(refresh).child(
            icon(
                "pr-manual",
                IconName::ExternalLink.into(),
                words::CREATE_MANUALLY,
            )
            .on_click(move |_, window, cx| {
                commands::run(ReviewCommand::CreatePrManually, &review, window, cx);
            }),
        ),
        Some(pr) => {
            let url = pr.pr.url.clone();
            row.child(refresh).child(
                icon(
                    "pr-open",
                    IconName::ExternalLink.into(),
                    words::OPEN_ON_GITHUB,
                )
                .on_click(move |_, _, cx| cx.open_url(&url)),
            )
        }
    };
    Some(row.into_any_element())
}

/// The one next action, primary, then the rest.
fn actions(review: &Entity<ReviewState>, checks: &ChecksView, cx: &App) -> AnyElement {
    let next = next(checks);
    let primary = match next {
        Next::NotGithub | Next::Wait => None,
        Next::Create => Some(button(
            "pr-create",
            words::CREATE_PR,
            ReviewCommand::CreateOrUpdatePr,
            review,
            cx,
        )),
        Next::MarkReady => Some(button(
            "pr-ready",
            words::MARK_READY,
            ReviewCommand::MarkPrReady,
            review,
            cx,
        )),
        Next::Fix => Some(button(
            "pr-fix",
            words::FIX,
            ReviewCommand::FixErrors,
            review,
            cx,
        )),
        Next::Resolve => Some(button(
            "pr-resolve",
            words::RESOLVE,
            ReviewCommand::ResolveConflicts,
            review,
            cx,
        )),
        Next::Merge => Some(button(
            "pr-merge",
            words::MERGE,
            ReviewCommand::MergePr,
            review,
            cx,
        )),
    };
    let open = !matches!(next, Next::Create | Next::NotGithub);
    h_flex()
        .gap_2()
        .flex_wrap()
        .children(primary.map(gpui_component::button::ButtonVariants::primary))
        .when(next == Next::Wait, |row| {
            row.child(
                button("pr-merge", words::MERGE, ReviewCommand::MergePr, review, cx).outline(),
            )
        })
        .when(next == Next::Create, |row| {
            row.child(
                button(
                    "pr-draft",
                    words::CREATE_DRAFT,
                    ReviewCommand::CreateDraftPr,
                    review,
                    cx,
                )
                .outline(),
            )
        })
        .when(open, |row| {
            row.child(
                button(
                    "pr-update",
                    words::UPDATE_PR,
                    ReviewCommand::CreateOrUpdatePr,
                    review,
                    cx,
                )
                .outline(),
            )
            .child(
                button(
                    "pr-review",
                    words::REVIEW,
                    ReviewCommand::ReviewChanges,
                    review,
                    cx,
                )
                .outline(),
            )
        })
        .into_any_element()
}

/// The title and description.
fn editor(inputs: &Inputs<'_>) -> AnyElement {
    v_flex()
        .w_full()
        .px_3()
        .pb_2()
        .gap_1()
        .child(Input::new(inputs.title).dense().w_full())
        .child(Textarea::new(inputs.body).small().w_full().h(px(92.)))
        .into_any_element()
}

/// A section's heading, with what sits at its right.
fn heading(
    review: &Entity<ReviewState>,
    section: Section,
    checks: Option<&ChecksView>,
    view: &ReviewView,
    cx: &App,
) -> AnyElement {
    let muted = ensemblr_ui::ink::meta(cx);
    let note = |text: String| {
        div()
            .text_small()
            .font_weight(FontWeight::NORMAL)
            .font_features(parts::tnum())
            .text_color(muted)
            .child(text)
    };
    let row = parts::heading(words::section(section), cx);
    // The heading's weight stays on its words, off its buttons.
    let plain = |button: Button| div().font_weight(FontWeight::NORMAL).child(button);
    match section {
        Section::Checks => row
            .child(div().flex_1())
            .child(note(words::tally(tally(
                checks
                    .and_then(|checks| checks.pr.as_ref())
                    .map_or(&[][..], |pr| &pr.checks),
            ))))
            .into_any_element(),
        Section::Comments => row
            .child(note(words::unresolved(view)))
            .child(div().flex_1())
            .when(crate::model::review::checks::unresolved(view) > 0, |row| {
                row.child(plain(
                    button(
                        "comments-all",
                        words::ADD_ALL,
                        ReviewCommand::AddAllCommentsToChat,
                        review,
                        cx,
                    )
                    .ghost(),
                ))
            })
            .into_any_element(),
        Section::Conflicts => row
            .child(div().flex_1())
            .child(plain(
                button(
                    "conflicts-resolve",
                    words::RESOLVE,
                    ReviewCommand::ResolveConflicts,
                    review,
                    cx,
                )
                .outline(),
            ))
            .into_any_element(),
        Section::Todos | Section::Branch => row.into_any_element(),
    }
}

/// One check: its mark, name, workflow and details link.
fn check_row(check: &ensemblr_core::review::pr::Check, cx: &App) -> AnyElement {
    let mark = match check.state {
        CheckState::Pass => Mark::Finished,
        CheckState::Fail | CheckState::Cancelled => Mark::Failed {
            failure: TurnFailure::Refusal,
        },
        CheckState::Pending => Mark::Working,
        CheckState::Skipped => Mark::Idle,
    };
    let link = check.link.clone();
    h_flex()
        .id(SharedString::from(format!("check-row-{}", check.name)))
        .aria_label(words::check_label(&check.name, check.state))
        .h(px(parts::ROW))
        .px_3()
        .gap_2()
        .text_body()
        .child(div().flex_none().child(status_mark(mark, cx)))
        .child(
            div()
                .flex_none()
                .max_w(px(220.))
                .truncate()
                .child(check.name.clone()),
        )
        .children(check.workflow.clone().map(|workflow| {
            div()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .child(workflow)
        }))
        .child(div().flex_1())
        .children(link.map(|link| {
            Button::new(SharedString::from(format!("check-{}", check.name)))
                .ghost()
                .dense()
                .label(words::DETAILS)
                .on_click(move |_, _, cx| cx.open_url(&link))
        }))
        .into_any_element()
}

/// A todo: its box, its words, its remove button.
fn todo(review: &Entity<ReviewState>, view: &ReviewView, index: usize, cx: &App) -> AnyElement {
    let Some(todo) = view.todos.get(index) else {
        return gpui::Empty.into_any_element();
    };
    let (tick, remove) = (review.clone(), review.clone());
    let id = todo.id;
    let group: SharedString = format!("todo-{id}").into();
    h_flex()
        .id(ElementId::from(group.clone()))
        .group(group.clone())
        .h(px(parts::ROW))
        .px_3()
        .gap_2()
        .text_body()
        .child(
            Checkbox::new(SharedString::from(format!("todo-box-{id}")))
                .checked(todo.done)
                .on_click(move |done: &bool, window, cx| {
                    let handle = Some(window.window_handle());
                    tick.update(cx, |review, cx| review.set_todo_done(id, *done, handle, cx));
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(todo.done, |text| {
                    text.line_through().text_color(cx.theme().muted_foreground)
                })
                .child(todo.text.clone()),
        )
        .child(crate::ui::reveal::Reveal::new(
            SharedString::from(format!("todo-remove-slot-{id}")),
            group,
            Button::new(SharedString::from(format!("todo-remove-{id}")))
                .ghost()
                .dense()
                .icon(IconName::Close)
                .tip(words::REMOVE_TODO)
                .on_click(move |_, window, cx| {
                    let handle = Some(window.window_handle());
                    remove.update(cx, |review, cx| review.remove_todo(id, handle, cx));
                }),
        ))
        .into_any_element()
}

/// One conflicted file: a click opens ours against theirs.
fn conflict(
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
    index: usize,
    cx: &App,
) -> AnyElement {
    let Some(checks) = checks else {
        return gpui::Empty.into_any_element();
    };
    let listed = &checks.conflicts;
    let in_progress = index < listed.in_progress.len();
    let path = if in_progress {
        listed.in_progress.get(index)
    } else {
        listed.against_base.get(index - listed.in_progress.len())
    };
    let Some(path) = path.cloned() else {
        return gpui::Empty.into_any_element();
    };
    let open = review.clone();
    let clicked = path.clone();
    h_flex()
        .id(ElementId::from(SharedString::from(format!(
            "conflict-{path}"
        ))))
        .h(px(parts::ROW))
        .w_full()
        .px_2()
        .gap_2()
        .rounded_md()
        .text_body()
        .hover(|style| style.bg(parts::hover_fill(cx)))
        .cursor_pointer()
        .child(parts::status_letter(
            &ensemblr_core::review::ChangeStatus::Conflicted,
            cx,
        ))
        .child(div().min_w_0().truncate().child(path.to_string()))
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::conflict(in_progress)),
        )
        .on_click(move |_, _, cx| {
            open.update(cx, |review, cx| {
                if let Some(workspace) = review.shown().workspace {
                    review.open(
                        crate::state::review::Preview::Conflict {
                            workspace,
                            path: clicked.clone(),
                        },
                        cx,
                    );
                }
            });
        })
        .into_any_element()
}

/// The deployment preview's link.
fn preview(checks: Option<&ChecksView>, cx: &App) -> AnyElement {
    let Some(url) = checks.and_then(|checks| checks.deployment.clone()) else {
        return gpui::Empty.into_any_element();
    };
    let shown = url.clone();
    h_flex()
        .px_3()
        .pt_2()
        .gap_2()
        .text_body()
        .child(div().flex_none().child(words::PREVIEW))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .child(shown),
        )
        .child(div().flex_1())
        .child(
            Button::new("preview-open")
                .ghost()
                .dense()
                .icon(Icon::new(IconName::ExternalLink))
                .label(words::OPEN_PREVIEW)
                .on_click(move |_, _, cx| cx.open_url(&url)),
        )
        .into_any_element()
}
