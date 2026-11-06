//! The Checks tab's rows, one function a kind.

use ensemblr_client::{ChecksView, GitStatusView, ReviewView};
use ensemblr_core::activity::Mark;
use ensemblr_core::review::anchor::Placement;
use ensemblr_core::review::pr::PrState;
use ensemblr_core::review::pr::{CheckState, PrSnapshot};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::ChecksTab;
use crate::command::review::ReviewCommand;
use crate::model::review::checks::{ChecksRow, Fold, Next, Section, next, tally};
use crate::state::review::{ReviewState, ThreadRef};
use crate::strings::review::{self as review_words, checks as words};
use crate::ui::review::{commands, parts};
use crate::ui::status_mark::status_mark;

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
        ChecksRow::Pull => pull(tab, &review, checks.as_deref(), cx),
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
fn button(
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
        })
        .mx_3()
        .h(px(28.))
        .gap_2()
        .rounded_md()
        .px_1()
        .cursor_pointer()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .hover(|style| style.bg(cx.theme().secondary))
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

/// Local work a merge of the open pull request won't carry, said beside the
/// merge controls with the way to bring it in.
fn local_work(review: &Entity<ReviewState>, checks: &ChecksView, cx: &App) -> Option<AnyElement> {
    checks.pr.as_ref()?;
    let said = words::excluded(checks.git.uncommitted, checks.git.unpushed)?;
    Some(
        h_flex()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(cx.theme().muted)
            .text_body()
            .child(div().flex_1().min_w_0().child(said))
            .child(
                button(
                    "pull-commit-push",
                    words::COMMIT_PUSH,
                    ReviewCommand::CommitAndPush,
                    review,
                    cx,
                )
                .outline(),
            )
            .into_any_element(),
    )
}

/// The pull request and its next action, or why there is none.
fn pull(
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
        None => {
            let (manual, refresh) = (review.clone(), review.clone());
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().flex_1().text_heading().child(words::NO_PR))
                        // A pull request opened elsewhere, or a failed read,
                        // needs a way to look again.
                        .child(
                            Button::new("pr-refresh")
                                .ghost()
                                .dense()
                                .icon(IconName::RefreshCw)
                                .tip(words::REFRESH)
                                .on_click(move |_, window, cx| {
                                    commands::run(
                                        ReviewCommand::RefreshChecks,
                                        &refresh,
                                        window,
                                        cx,
                                    );
                                }),
                        )
                        .child(
                            Button::new("pr-manual")
                                .ghost()
                                .dense()
                                .icon(IconName::ExternalLink)
                                .tip(words::CREATE_MANUALLY)
                                .on_click(move |_, window, cx| {
                                    commands::run(
                                        ReviewCommand::CreatePrManually,
                                        &manual,
                                        window,
                                        cx,
                                    );
                                }),
                        ),
                )
                .child(div().text_body().text_color(muted).child(words::NO_PR_NEXT))
        }
        Some(pr) => pr_head(tab, review, pr, checks, cx),
    };
    v_flex()
        .px_3()
        .pt_3()
        .pb_2()
        .gap_3()
        .child(head)
        .child(actions(review, checks, cx))
        .children(local_work(review, checks, cx))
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
                .child(div().min_w_0().child(words::refresh_failed(
                    failure.problem,
                    &review_words::ago(failure.since, now),
                )))
        }))
        .into_any_element()
}

/// The pull request's title, its branches and its pill.
fn pr_head(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    pr: &PrSnapshot,
    checks: &ChecksView,
    cx: &App,
) -> gpui::Div {
    let url = pr.pr.url.clone();
    let refresh = review.clone();
    let edit = tab.clone();
    let editable = matches!(pr.state, PrState::Draft | PrState::Open);
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_heading()
                        .line_clamp(2)
                        .child(pr.title.clone()),
                )
                .when(editable, |row| {
                    row.child(
                        Button::new("pr-edit")
                            .ghost()
                            .dense()
                            .icon(Icon::default().path("icons/pencil.svg"))
                            .tip(words::EDIT_PR)
                            .on_click(move |_, _, cx| {
                                edit.update(cx, ChecksTab::toggle_editing);
                            }),
                    )
                })
                .child(
                    Button::new("pr-refresh")
                        .ghost()
                        .dense()
                        .icon(IconName::RefreshCw)
                        .tip(words::REFRESH)
                        .on_click(move |_, window, cx| {
                            commands::run(ReviewCommand::RefreshChecks, &refresh, window, cx);
                        }),
                )
                .child(
                    Button::new("pr-open")
                        .ghost()
                        .dense()
                        .icon(IconName::ExternalLink)
                        .tip(words::OPEN_ON_GITHUB)
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                ),
        )
        .child(
            h_flex()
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
                .ghost(),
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

/// One of Ensemblr's comments: author, place, its first line.
fn comment(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    view: &ReviewView,
    index: usize,
    cx: &App,
) -> AnyElement {
    let Some(comment) = view.comments.get(index) else {
        return gpui::Empty.into_any_element();
    };
    let line = match comment.placement {
        Placement::At { line } => Some(line),
        Placement::File | Placement::Outdated => comment.comment.anchor.line,
    };
    let session = match &comment.comment.author {
        ensemblr_core::review::comment::CommentAuthor::Agent { session } => review
            .read(cx)
            .app()
            .read(cx)
            .store()
            .sessions
            .get(session)
            .and_then(|summary| summary.name.clone()),
        _ => None,
    };
    let note = Note {
        id: format!("comment-{}", comment.comment.id),
        author: words::author(&comment.comment.author, session.as_deref()),
        place: words::place(comment.comment.path.as_str(), line),
        body: comment.comment.body.clone(),
        resolved: comment.comment.resolved.is_some(),
        outdated: comment.placement == Placement::Outdated,
        thread: ThreadRef::Local(comment.comment.id),
        path: Some(comment.comment.path.clone()),
    };
    note_row(tab, review, note, cx)
}

/// One of GitHub's threads.
fn github(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    view: &ReviewView,
    index: usize,
    cx: &App,
) -> AnyElement {
    let Some(thread) = view.github.threads.get(index) else {
        return gpui::Empty.into_any_element();
    };
    let Some(first) = thread.comments.first() else {
        return gpui::Empty.into_any_element();
    };
    let note = Note {
        id: format!("github-{}", first.url),
        author: format!("@{}", first.login),
        place: thread
            .path
            .as_ref()
            .map_or_else(String::new, |path| words::place(path.as_str(), thread.line)),
        body: first.body.clone(),
        resolved: thread.resolved,
        outdated: thread.outdated,
        thread: ThreadRef::Github(first.url.clone()),
        path: thread.path.clone(),
    };
    note_row(tab, review, note, cx)
}

/// What a comment row shows.
struct Note {
    id: String,
    author: String,
    place: String,
    body: String,
    resolved: bool,
    outdated: bool,
    thread: ThreadRef,
    path: Option<ensemblr_core::RepoPath>,
}

/// A comment row: two lines, its menu on a right click, its file's diff
/// on a click.
fn note_row(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    note: Note,
    cx: &App,
) -> AnyElement {
    let muted = ensemblr_ui::ink::meta(cx);
    let first = note.body.lines().next().unwrap_or_default().to_owned();
    let (open, menu, hover) = (review.clone(), tab.clone(), review.clone());
    let (thread, hovered) = (note.thread.clone(), note.thread.clone());
    let path = note.path.clone();
    let opens = note.path.is_some();
    let row = v_flex()
        .id(ElementId::from(SharedString::from(note.id)))
        .probe(format!("thread-{}", note.author))
        .mx_1()
        .mb_1()
        .px_2()
        .py_2()
        .gap_1()
        .rounded_md()
        // A thread with no file opens nothing on a click: no pointer then.
        .when(note.path.is_some(), |row| {
            row.hover(|style| style.bg(parts::hover_fill(cx)))
                .cursor_pointer()
        })
        .child(
            // Who and where, as a caption over the words.
            h_flex()
                .gap_2()
                .text_small()
                .text_color(muted)
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .child(note.author),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(muted)
                        .child(note.place),
                )
                .child(div().flex_1())
                .when(note.outdated, |row| {
                    row.child(parts::pill(parts::Tone::Neutral, words::OUTDATED, cx))
                })
                .when(note.resolved, |row| {
                    row.child(parts::pill(parts::Tone::Finished, words::RESOLVED, cx))
                }),
        )
        .child(
            div()
                // Two lines of the comment, enough to judge it from here.
                .line_clamp(2)
                .text_body()
                .when(note.resolved, |body| body.line_through().text_color(muted))
                .child(first),
        )
        .on_hover(move |hovering, _, cx| {
            if *hovering {
                hover.update(cx, |review, _| review.set_thread(hovered.clone()));
            }
        })
        .on_click(move |_, window, cx| {
            if let Some(path) = path.clone() {
                commands::on_file(ReviewCommand::OpenDiff, &open, path, window, cx);
            }
        })
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            let thread = thread.clone();
            menu.update(cx, |tab, cx| {
                tab.open_menu(thread, event.position, window, cx);
            });
        });
    // A thread with a file opens it: the keyboard reaches it too.
    if opens {
        row.reachable().into_any_element()
    } else {
        row.into_any_element()
    }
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

/// The branch against its upstream and base, with Push and Commit and
/// push.
fn branch(
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
    _: &mut Window,
    cx: &App,
) -> AnyElement {
    let git = checks.map(|checks| checks.git.clone()).unwrap_or_default();
    let base = checks
        .and_then(|checks| checks.pr.as_ref())
        .map(|pr| pr.pr.base.as_str().to_owned())
        .or_else(|| {
            let state = review.read(cx);
            let workspace = state.shown().workspace?;
            let summary = state.app().read(cx).store().workspace(workspace)?;
            summary.base.as_ref().map(|base| base.as_str().to_owned())
        });
    v_flex()
        .px_3()
        .pb_2()
        .gap_1()
        .text_body()
        .children(facts(&git, base.as_deref(), cx))
        .child(
            h_flex()
                .pt_1()
                .gap_2()
                .child(
                    button(
                        "branch-push",
                        words::PUSH,
                        ReviewCommand::PushBranch,
                        review,
                        cx,
                    )
                    .outline(),
                )
                .child(
                    button(
                        "branch-commit",
                        words::COMMIT_PUSH,
                        ReviewCommand::CommitAndPush,
                        review,
                        cx,
                    )
                    .ghost(),
                ),
        )
        .into_any_element()
}

/// The branch's facts, a line each.
fn facts(git: &GitStatusView, base: Option<&str>, cx: &App) -> Vec<AnyElement> {
    let line = |text: String| {
        h_flex()
            .gap_2()
            .child(
                div()
                    .size(px(4.))
                    .rounded_full()
                    .bg(cx.theme().muted_foreground),
            )
            .child(div().font_features(parts::tnum()).child(text))
            .into_any_element()
    };
    let mut lines = vec![
        line(words::uncommitted(git.uncommitted)),
        line(words::unpushed(git.unpushed, git.upstream.as_deref())),
    ];
    if let Some(base) = base {
        lines.push(line(words::against(base, git.ahead, git.behind)));
    }
    lines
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
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(words::PREVIEW),
        )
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
