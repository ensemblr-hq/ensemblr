//! The Checks tab's rows, one function a kind (ADR 0150): 28 px lines
//! under small muted section headings, no cards.

use ensemblr_client::{ChecksView, ReviewView};
use ensemblr_core::activity::Mark;
use ensemblr_core::forge::Forge;
use ensemblr_core::review::ChangeStatus;
use ensemblr_core::review::pr::{Check, CheckState};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use self::branch::{branch, preview, update_pr};
use self::details::details;
use self::thread::{comment, github};
use super::ChecksTab;
use crate::command::review::ReviewCommand;
use crate::model::review::checks::{ChecksRow, Fold, Section, awaiting, forge_of, tally};
use crate::state::review::ReviewState;
use crate::strings::review::checks as words;
use crate::ui::review::{commands, parts};
use crate::ui::status_mark::status_mark;

mod branch;
mod details;
mod head;
mod thread;

pub(crate) use head::head;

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
    _: &mut Window,
    cx: &mut App,
) -> AnyElement {
    // Borrowed, not cloned: a row reads one entry of each.
    let cx: &App = cx;
    let review = tab.read(cx).review.clone();
    let state = review.read(cx);
    let checks = state.shown().checks.as_deref();
    let view = &*state.shown().review;
    match row {
        ChecksRow::Pull => details(tab, &review, checks, cx),
        ChecksRow::Editor => editor(inputs),
        ChecksRow::Fold(fold) => fold_row(tab, *fold, cx),
        ChecksRow::Heading(section) => heading(&review, *section, checks, view, cx),
        ChecksRow::Check(index) | ChecksRow::Staged(index) => checks
            .and_then(|checks| Some((checks, checks.pr.as_ref()?.checks.get(*index)?)))
            .map_or_else(
                || gpui::Empty.into_any_element(),
                |(shown, check)| {
                    let look = CheckLook {
                        forge: forge_of(Some(shown)),
                        previous: awaiting(shown),
                        staged: matches!(row, ChecksRow::Staged(_)),
                    };
                    check_row(check, look, cx)
                },
            ),
        ChecksRow::Stage(stage) => stage_heading(stage, cx),
        ChecksRow::Previous => parts::quiet(words::PREVIOUS_RUN, cx)
            .text_small()
            .into_any_element(),
        ChecksRow::Comment(index) => comment(tab, &review, view, *index, cx),
        ChecksRow::Github(index) => github(tab, &review, view, *index, cx),
        ChecksRow::Todo(index) => todo(&review, view, *index, cx),
        ChecksRow::NewTodo => div()
            .px_3()
            .py_1()
            .child(Input::new(inputs.todo).dense().w_full())
            .into_any_element(),
        ChecksRow::Branch => branch(&review, checks, cx),
        ChecksRow::Conflict(index) => conflict(&review, checks, *index, cx),
        ChecksRow::Preview => preview(checks, cx),
        ChecksRow::Empty(section) => parts::quiet(words::empty(*section, forge_of(checks)), cx)
            .text_small()
            .into_any_element(),
    }
}

/// A button that runs `command`.
/// It waits while a request to the daemon is on its way, so a double click
/// sends once, and a pull request command waits for the Workspace's turns,
/// as the band does (ADR 0155). Which actions show at all is the Checks
/// view's own call.
pub(super) fn button(
    id: &'static str,
    label: impl Into<SharedString>,
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    cx: &App,
) -> Button {
    let state = review.read(cx);
    let waits = crate::model::review::checks::waits_for_agents(command)
        && state
            .shown()
            .workspace
            .is_some_and(|workspace| state.app().read(cx).store().turns_running(workspace));
    let busy = state.busy();
    let review = review.clone();
    Button::new(id)
        .dense()
        .label(label)
        .probe(id)
        .disabled(busy || waits)
        .when(waits, |button| {
            button.tip(crate::strings::commands::reason(
                crate::command::DisabledReason::TurnsRunning,
            ))
        })
        .on_click(move |_, window, cx| commands::run(command, &review, window, cx))
}

/// The tools for the tab strip's end while Checks shows.
pub(crate) fn tools(tab: &Entity<ChecksTab>, cx: &App) -> Option<AnyElement> {
    head::tools(&tab.read(cx).review, cx)
}

/// The forge's mark before a check or a thread: on GitHub a filled disc in
/// the foreground with a branch cut out of it, on GitLab its own mark in
/// the muted ink, and the neutral git mark where the forge isn't known.
pub(super) fn provider_mark(forge: Option<Forge>, cx: &App) -> AnyElement {
    if forge != Some(Forge::Github) {
        return crate::ui::forge_mark::forge_icon(forge)
            .size_3p5()
            .flex_none()
            .text_color(cx.theme().muted_foreground)
            .into_any_element();
    }
    div()
        .flex_none()
        .size_3p5()
        .rounded_full()
        .bg(cx.theme().foreground)
        .flex()
        .items_center()
        .justify_center()
        .child(
            Icon::default()
                .path("icons/git-branch.svg")
                .size_2p5()
                .text_color(cx.theme().background),
        )
        .into_any_element()
}

/// A fold's count row: its chevron and how many it holds; a click, or
/// Space on it from the keyboard, opens or closes it.
fn fold_row(tab: &Entity<ChecksTab>, fold: Fold, cx: &App) -> AnyElement {
    let open = tab.read(cx).is_open(fold);
    let toggle = tab.clone();
    let id = match fold {
        Fold::Passed(_) => "fold-passed",
        Fold::Resolved(_) => "fold-resolved",
    };
    h_flex()
        .mx_1()
        .h(px(parts::ROW))
        .child(
            Button::new(id)
                .ghost()
                .dense()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .icon(
                    Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .size_3(),
                )
                .label(words::fold(fold))
                .on_click(move |_, _, cx| toggle.update(cx, |tab, cx| tab.toggle_fold(fold, cx))),
        )
        .into_any_element()
}

/// The title and description.
fn editor(inputs: &Inputs<'_>) -> AnyElement {
    v_flex()
        .w_full()
        .px_3()
        .pt_2()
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
    let note = |text: String| {
        div()
            .text_small()
            .font_weight(FontWeight::NORMAL)
            .font_features(parts::tnum())
            .text_color(ensemblr_ui::ink::meta(cx))
            .child(text)
    };
    let subtle = |id, label, command| parts::subtle(button(id, label, command, review, cx), cx);
    let row = parts::heading(words::section(section), cx);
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
                row.child(subtle(
                    "comments-all",
                    words::ADD_ALL.get(),
                    ReviewCommand::AddAllCommentsToChat,
                ))
            })
            .into_any_element(),
        Section::Conflicts => row
            .child(div().flex_1())
            .child(subtle(
                "conflicts-resolve",
                words::RESOLVE.get(),
                ReviewCommand::ResolveConflicts,
            ))
            .into_any_element(),
        Section::Branch => row
            .child(div().flex_1())
            .children(update_pr(review, checks, cx))
            .into_any_element(),
        Section::Todos => row.into_any_element(),
    }
}

/// A GitLab stage's heading over the checks that belong to it.
fn stage_heading(stage: &str, cx: &App) -> AnyElement {
    h_flex()
        .h(px(parts::ROW))
        .px_3()
        .items_center()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(SharedString::from(stage.to_owned()))
        .into_any_element()
}

/// A check's state as a 14 px mark: a tick, a cross, the turning mark
/// while it runs, a warning triangle when it failed and may, a dashed
/// circle while it waits to be started, a slashed circle when skipped.
fn check_state(state: CheckState, cx: &App) -> AnyElement {
    let hues = ensemblr_ui::theme::hues(cx);
    let icon = |icon: Icon, color| icon.size_3p5().flex_none().text_color(color);
    match state {
        CheckState::Pass => icon(Icon::new(IconName::Check), hues.finished).into_any_element(),
        CheckState::Fail | CheckState::Cancelled => {
            icon(Icon::new(IconName::Close), hues.failed).into_any_element()
        }
        CheckState::Pending => div()
            .flex_none()
            .child(status_mark(Mark::Working, cx))
            .into_any_element(),
        CheckState::Warning => {
            icon(Icon::new(IconName::TriangleAlert), hues.attention).into_any_element()
        }
        CheckState::Manual => icon(
            Icon::default().path("icons/circle-dashed.svg"),
            cx.theme().muted_foreground,
        )
        .into_any_element(),
        CheckState::Skipped => icon(
            Icon::default().path("icons/circle-slash.svg"),
            cx.theme().muted_foreground,
        )
        .into_any_element(),
    }
}

/// How a check row is drawn beyond the check itself.
#[derive(Debug, Clone, Copy)]
struct CheckLook {
    /// The forge whose mark the row carries.
    forge: Option<Forge>,
    /// The forge still shows the head from before a push: the row is the
    /// previous run's, dimmed.
    previous: bool,
    /// The row sits under its stage's heading, so it doesn't name it.
    staged: bool,
}

/// One check: its state, the forge's mark, its name and workflow or stage;
/// a click opens its page when it has one.
fn check_row(check: &Check, look: CheckLook, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .id(SharedString::from(format!("check-row-{}", check.name)))
        .aria_label(words::check_label(&check.name, check.state))
        .h(px(parts::ROW))
        .mx_1()
        .px_2()
        .gap_2()
        .rounded_md()
        .text_small()
        .when(look.previous, |row| row.opacity(0.5))
        .child(check_state(check.state, cx))
        .child(provider_mark(look.forge, cx))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(check.name.clone()),
        )
        .children(
            check
                .workflow
                .clone()
                .filter(|_| !look.staged)
                .map(|workflow| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(muted)
                        .child(workflow)
                }),
        )
        .child(div().flex_1())
        .when_some(check.link.clone(), |row, link| {
            row.cursor_pointer()
                .hover(|style| style.bg(parts::hover_fill(cx)))
                .child(
                    Icon::new(IconName::ExternalLink)
                        .size_3p5()
                        .flex_none()
                        .text_color(muted),
                )
                .on_click(move |_, _, cx| cx.open_url(&link))
        })
        .into_any_element()
}

/// A todo: its done toggle, its words, its remove button.
fn todo(review: &Entity<ReviewState>, view: &ReviewView, index: usize, cx: &App) -> AnyElement {
    let Some(todo) = view.todos.get(index) else {
        return gpui::Empty.into_any_element();
    };
    let (tick, remove) = (review.clone(), review.clone());
    let (id, done) = (todo.id, todo.done);
    let group: SharedString = format!("todo-{id}").into();
    let mark = if done {
        Icon::new(IconName::CircleCheck).text_color(ensemblr_ui::theme::hues(cx).finished)
    } else {
        Icon::default()
            .path("icons/circle.svg")
            .text_color(cx.theme().muted_foreground)
    };
    h_flex()
        .id(ElementId::from(group.clone()))
        .group(group.clone())
        .h(px(parts::ROW))
        .px_1()
        .gap_1()
        .text_small()
        .child(
            Button::new(SharedString::from(format!("todo-box-{id}")))
                .ghost()
                .dense()
                .flex_none()
                .icon(mark.size_3p5())
                .tip(if done {
                    words::TODO_UNDONE
                } else {
                    words::TODO_DONE
                })
                .on_click(move |_, window, cx| {
                    let handle = Some(window.window_handle());
                    tick.update(cx, |review, cx| review.set_todo_done(id, !done, handle, cx));
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(done, |text| {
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
    let folder = path.parent().map(|parent| parent.as_str().to_owned());
    let cell = parts::path_cell(folder.as_deref(), path.file_name(), false, cx);
    h_flex()
        .id(ElementId::from(SharedString::from(format!(
            "conflict-{path}"
        ))))
        .h(px(parts::ROW))
        .mx_1()
        .px_2()
        .gap_2()
        .rounded_md()
        .hover(|style| style.bg(parts::hover_fill(cx)))
        .cursor_pointer()
        .child(parts::change_mark(&ChangeStatus::Conflicted, cx))
        .child(cell)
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
                            path: path.clone(),
                        },
                        cx,
                    );
                }
            });
        })
        .into_any_element()
}
