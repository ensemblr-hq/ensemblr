//! The review dialogs (plan §3.3; DL §4: 560 wide): Merge in two steps,
//! its summary and then the merge itself, opening at its summary's size
//! with bars where GitHub's answers go; Discard with its counts and its
//! re-confirm when the files changed meanwhile (`discard`); Reply and
//! Delete comment (`comment`).
//! Escape or Cancel does nothing.

use ensemblr_client::{ClientError, Failure, ReviewFailure};
use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::Forge;
use ensemblr_core::review::merge::{GitlabMergePolicy, MergeMethod, MergePreview, SquashOption};
use ensemblr_core::review::pr::{PrRef, PrSnapshot};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::{self, TypeRamp as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Task, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Disableable as _, Selectable as _, h_flex, v_flex};

use super::parts;
use crate::model::review::checks::tally;
use crate::model::review::merge::{Confirm, confirm, initial_method, method_for, methods, squash};
use crate::state::review::ReviewState;
use crate::state::toast::push as toast;
use ensemblr_ui::dialog::{self as dialog_kit, Dialog, Size};

use crate::strings::failures;
use crate::strings::review::{
    checks as checks_words, closing as closing_words, dialogs as words, surface,
};

mod comment;
mod discard;

pub(crate) use comment::{delete_comment, reply};
pub(crate) use discard::discard;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use discard::{DiscardDialog, show_discard};

/// Where the merge dialog stands.
#[derive(Debug)]
pub(crate) enum MergeStep {
    /// Asking the forge what a merge would do.
    Preparing,
    /// The summary, and the merge's button under it.
    Summary(Box<MergePreview>),
    /// The summary couldn't be made.
    Failed(SharedString),
}

/// The merge dialog's content.
pub(crate) struct MergeDialog {
    review: Entity<ReviewState>,
    /// The Workspace shown as it opened: a switch meanwhile never merges
    /// another Workspace's pull request from this summary.
    workspace: Option<WorkspaceId>,
    step: MergeStep,
    method: MergeMethod,
    ticked: bool,
}

/// Opens the merge dialog: its summary first, from a fresh refresh.
pub(crate) fn merge(review: Entity<ReviewState>, window: &mut Window, cx: &mut App) {
    review.update(cx, |review, cx| review.set_merge_failure(None, cx));
    let view = cx.new(|cx| MergeDialog::new(review, cx));
    show_merge(&view, window, cx);
}

/// Opens `view` as the merge dialog.
pub(crate) fn show_merge(view: &Entity<MergeDialog>, window: &mut Window, cx: &mut App) {
    dialog_kit::open(Size::Medium, view, window, cx);
}

impl MergeDialog {
    /// The dialog for `review`'s pull request, its summary on its way.
    pub(crate) fn new(review: Entity<ReviewState>, cx: &mut Context<'_, Self>) -> Self {
        let workspace = review.read(cx).shown().workspace;
        let mut dialog = Self {
            review,
            workspace,
            step: MergeStep::Preparing,
            method: MergeMethod::default(),
            ticked: false,
        };
        dialog.ask(cx);
        dialog
    }

    /// Asks for the summary, again after a failure.
    fn ask(&mut self, cx: &mut Context<'_, Self>) {
        self.step = MergeStep::Preparing;
        let workspace = self.workspace;
        let asked = self
            .review
            .update(cx, |review, cx| review.preview_merge(workspace, cx));
        cx.spawn(async move |this, cx| {
            let answer = asked.await;
            let _gone = this.update(cx, |dialog, cx| dialog.receive(answer, cx));
        })
        .detach();
        cx.notify();
    }

    /// The dialog showing `preview`: snapshots' and tests' way in.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn showing(review: Entity<ReviewState>, preview: MergePreview) -> Self {
        let method = initial_method(&preview);
        Self {
            review,
            workspace: None,
            step: MergeStep::Summary(Box::new(preview)),
            method,
            ticked: false,
        }
    }

    /// The dialog waiting for its summary, asking nobody: snapshots' and
    /// tests' way in.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn preparing(review: Entity<ReviewState>) -> Self {
        Self {
            review,
            workspace: None,
            step: MergeStep::Preparing,
            method: MergeMethod::default(),
            ticked: false,
        }
    }

    /// Where it stands.
    #[cfg(test)]
    pub(crate) const fn step(&self) -> &MergeStep {
        &self.step
    }

    /// The forge the dialog merges on: a GitLab project's policy in the
    /// summary says so, else the Workspace's, as
    /// [`ReviewState::forge_on`] reads it with `cx`. Returns `None` while
    /// neither says.
    fn forge(&self, cx: &App) -> Option<Forge> {
        match &self.step {
            MergeStep::Summary(preview) if preview.merge_policy.is_some() => Some(Forge::Gitlab),
            _ => self.review.read(cx).forge_on(self.workspace, cx),
        }
    }

    /// The pull request's number: the summary's, and the panel's while the
    /// summary is on its way, so the title never changes as it lands.
    fn number(&self, cx: &App) -> Option<u64> {
        match &self.step {
            MergeStep::Summary(preview) => Some(preview.pr.number),
            MergeStep::Preparing => self.shown_pr(cx).map(|pr| pr.pr.number),
            MergeStep::Failed(_) => None,
        }
    }

    /// The pull request as the panel behind the dialog shows it.
    fn shown_pr<'a>(&self, cx: &'a App) -> Option<&'a PrSnapshot> {
        let shown = self.review.read(cx).shown();
        // A fixture's dialog, pinned to none, shows what the panel shows.
        if self.workspace.is_some() && shown.workspace != self.workspace {
            return None;
        }
        shown.checks.as_ref()?.pr.as_ref()
    }

    /// Takes in GitHub's `answer`: the summary, or why there is none.
    /// `cx` is the dialog's.
    pub(crate) fn receive(
        &mut self,
        answer: Result<Box<MergePreview>, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        self.step = match answer {
            Ok(preview) => {
                self.method = initial_method(&preview);
                MergeStep::Summary(preview)
            }
            Err(error) => {
                let why: SharedString = failures::of_on(&error, self.forge(cx)).into();
                let failure = crate::state::review::MergeFailure {
                    why: why.clone(),
                    command: failures::command(&error),
                };
                self.review.update(cx, |review, cx| {
                    if review.shown().workspace == self.workspace {
                        review.set_merge_failure(Some(failure), cx);
                    }
                });
                MergeStep::Failed(why)
            }
        };
        cx.notify();
    }

    /// Whether one of its Workspace's agents is inside a turn: one
    /// may have begun since the summary opened, and merging waits for it
    /// (ADR 0155).
    fn agents_working(&self, cx: &App) -> bool {
        let state = self.review.read(cx);
        self.workspace
            .is_some_and(|workspace| state.app().read(cx).store().turns_running(workspace))
    }

    /// Ticks the override, or unticks it.
    pub(crate) fn set_ticked(&mut self, ticked: bool, cx: &mut Context<'_, Self>) {
        self.ticked = ticked;
        cx.notify();
    }

    /// The second step: merges, against the head the summary showed. A
    /// push since fails as `head_moved`, and the summary is made again. A
    /// summary that couldn't be made is asked for again instead. Answers that
    /// the dialog is done once it merged.
    ///
    /// The new summary is of the same Workspace, whatever shows by then.
    ///
    /// `window` is where a toast shows, and `cx` is the dialog's context.
    fn merge_shown(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let kept = || Task::ready(Ok(false));
        let preview = match &self.step {
            MergeStep::Summary(preview) => preview,
            MergeStep::Failed(_) => {
                self.ask(cx);
                return kept();
            }
            MergeStep::Preparing => return kept(),
        };
        let check = confirm(preview, self.ticked);
        if !check.allowed() || self.agents_working(cx) {
            return kept();
        }
        let (method, head, override_checks) = (self.method, preview.head, check.danger());
        let workspace = self.workspace;
        let merged = self.review.update(cx, |review, cx| {
            review.merge(workspace, method, override_checks, head, cx)
        });
        let (handle, forge) = (window.window_handle(), self.forge(cx));
        cx.spawn(async move |this, cx| {
            let error = match merged.await {
                Ok(outcome) => {
                    let said = words::merged_on(&outcome, forge);
                    cx.update(|cx| toast(handle, Notification::success(said), cx));
                    return Ok(true);
                }
                Err(error) => error,
            };
            if matches!(
                error,
                ClientError::Daemon(Failure::Review(ReviewFailure::HeadMoved { .. }))
            ) {
                cx.update(|cx| toast(handle, Notification::info(failures::of(&error)), cx));
                let _gone = this.update(cx, |dialog, cx| {
                    dialog.ticked = false;
                    dialog.ask(cx);
                });
            } else {
                let said = crate::state::toast::refusal_on(&error, forge);
                cx.update(|cx| toast(handle, said, cx));
            }
            Ok(false)
        })
    }

    /// The summary's rows.
    fn summary(preview: &MergePreview, forge: Option<Forge>, cx: &App) -> AnyElement {
        let row = |label: &'static str, value: AnyElement| summary_row(label, value, cx);
        let tally = checks_words::tally(tally(&preview.checks));
        let checks = if tally.is_empty() {
            checks_words::empty(crate::model::review::checks::Section::Checks, forge)
        } else {
            tally
        };
        let base = preview
            .after
            .base
            .as_ref()
            .map_or("main", |base| base.as_str());
        let after = v_flex()
            .gap_1()
            .when(preview.after.card_done, |after| {
                after.child(words::CARD_DONE)
            })
            .children(
                preview
                    .after
                    .issue
                    .as_ref()
                    .map(|issue| words::closes(&issue.url)),
            )
            .children(closing_words::planned(&preview.after.further))
            .child(words::base_sync(preview.after.base_sync, base))
            .child(words::archive(preview.after.archive));
        v_flex()
            .gap_1()
            .child(heading(preview.title.clone()))
            .child(row(words::BRANCH.get(), branch(&preview.pr, forge, cx)))
            .child(row(
                words::CHECKS.get(),
                div().child(checks).into_any_element(),
            ))
            .child(row(
                words::COMMENTS.get(),
                div()
                    .child(words::comments(preview.unresolved_comments))
                    .into_any_element(),
            ))
            .child(row(
                words::TODOS.get(),
                div()
                    .child(words::todos(preview.open_todos))
                    .into_any_element(),
            ))
            .child(row(words::AFTER.get(), after.into_any_element()))
            .into_any_element()
    }

    /// The summary's rows while GitHub is asked, laid out as they will be
    /// so the dialog opens at the size it keeps: the pull request the
    /// panel shows, and a bar for each value the summary brings. The card,
    /// the base and the Workspace always say what follows; a linked issue
    /// adds its line.
    fn waiting_summary(&self, cx: &App) -> AnyElement {
        let row = |label: &'static str, value: AnyElement| summary_row(label, value, cx);
        let shown = self
            .shown_pr(cx)
            .map(|pr| (pr.title.clone(), pr.pr.clone()));
        let issue = self.review.read(cx).app().read(cx).linked_issue(cx);
        let after = AFTER_BARS
            .into_iter()
            .take(3 + usize::from(issue.is_some()))
            .map(|width| bar(type_ramp::BODY.line, width, cx));
        v_flex()
            .gap_1()
            .child(shown.as_ref().map_or_else(
                || {
                    div()
                        .pb_2()
                        .child(bar(type_ramp::HEADING.line, 280., cx))
                        .into_any_element()
                },
                |(title, _)| heading(title.clone()),
            ))
            .child(row(
                words::BRANCH.get(),
                shown.as_ref().map_or_else(
                    || bar(type_ramp::SMALL.line, 260., cx),
                    |(_, pr)| branch(pr, self.forge(cx), cx),
                ),
            ))
            .child(row(words::CHECKS.get(), bar(type_ramp::BODY.line, 72., cx)))
            .child(row(
                words::COMMENTS.get(),
                bar(type_ramp::BODY.line, 104., cx),
            ))
            .child(row(words::TODOS.get(), bar(type_ramp::BODY.line, 64., cx)))
            .child(row(
                words::AFTER.get(),
                v_flex().gap_1().children(after).into_any_element(),
            ))
            .into_any_element()
    }

    /// What stands in the way, each one line with the failed mark.
    fn blockers(preview: &MergePreview, forge: Option<Forge>, cx: &App) -> Option<AnyElement> {
        (!preview.blockers.is_empty()).then(|| {
            v_flex()
                .mt_2()
                .p_3()
                .gap_1()
                .rounded_lg()
                .bg(cx.theme().muted)
                .children(preview.blockers.iter().map(|blocker| {
                    h_flex()
                        .gap_2()
                        .items_start()
                        .text_body()
                        .child(div().mt(px(3.)).child(crate::ui::status_mark::status_mark(
                            ensemblr_core::activity::Mark::Failed {
                                failure: ensemblr_core::timeline::TurnFailure::Refusal,
                            },
                            cx,
                        )))
                        .child(div().min_w_0().child(words::blocker(blocker, forge)))
                }))
                .into_any_element()
        })
    }

    /// A GitLab project's method line and the squash toggle its setting
    /// leaves: the toggle is on and locked when the project always
    /// squashes, off and locked when it never does, and free otherwise.
    fn gitlab_methods(
        &self,
        policy: GitlabMergePolicy,
        merging: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let toggle = squash(policy);
        let note = match policy.squash {
            SquashOption::Always => Some(words::SQUASH_ALWAYS),
            SquashOption::Never => Some(words::SQUASH_NEVER),
            SquashOption::DefaultOn | SquashOption::DefaultOff => None,
        };
        v_flex()
            .gap_1()
            .child(div().text_body().child(words::gitlab_method(policy.method)))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Checkbox::new("merge-squash")
                            .checked(self.method == MergeMethod::Squash)
                            .disabled(toggle.locked || merging)
                            .label(words::SQUASH.get())
                            .on_click(cx.listener(|dialog, on: &bool, _, cx| {
                                dialog.method = method_for(*on);
                                cx.notify();
                            })),
                    )
                    .children(note.map(|note| {
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(note)
                    })),
            )
            .into_any_element()
    }

    /// The method picker: the repository's methods, the default first; a
    /// GitLab project's own method and squash toggle instead.
    fn method_picker(
        &self,
        preview: &MergePreview,
        merging: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        if let Some(policy) = preview.merge_policy {
            return self.gitlab_methods(policy, merging, cx);
        }
        let mut row = h_flex().gap_1();
        for method in methods(preview) {
            let chosen = method == self.method;
            row = row.child(
                Button::new(words::method(method))
                    .dense()
                    .when(chosen, |button| button.outline().selected(true))
                    .when(!chosen, Button::ghost)
                    .label(words::method(method))
                    .on_click(cx.listener(move |dialog, _, _, cx| {
                        dialog.method = method;
                        cx.notify();
                    })),
            );
        }
        row.into_any_element()
    }

    /// The checkbox that merges past what stands in the way, when the summary
    /// offers it.
    fn override_box(
        &self,
        preview: &MergePreview,
        cx: &mut Context<'_, Self>,
    ) -> Option<gpui::Div> {
        matches!(confirm(preview, self.ticked), Confirm::Override { .. }).then(|| {
            div().pt_3().child(
                Checkbox::new("merge-override")
                    .checked(self.ticked)
                    .label(words::OVERRIDE.get())
                    .on_click(cx.listener(|dialog, ticked: &bool, _, cx| {
                        dialog.set_ticked(*ticked, cx);
                    })),
            )
        })
    }
}

impl Dialog for MergeDialog {
    /// Read each draw: the number arrives with the summary, and a summary
    /// that couldn't be made retitles the dialog to say so.
    fn title(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(if matches!(self.step, MergeStep::Failed(_)) {
            words::MERGE_FAILED.into()
        } else {
            self.number(cx).map_or_else(
                || words::MERGE.into(),
                |number| words::merge_title(number, self.forge(cx)).into(),
            )
        })
    }

    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(if matches!(self.step, MergeStep::Failed(_)) {
            surface::TRY_AGAIN.into()
        } else if dialog_kit::working(cx.entity_id()) {
            words::MERGING.into()
        } else {
            words::MERGE.into()
        })
    }

    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        match &self.step {
            MergeStep::Preparing => false,
            MergeStep::Failed(_) => true,
            MergeStep::Summary(preview) => {
                confirm(preview, self.ticked).allowed() && !self.agents_working(cx)
            }
        }
    }

    /// `Danger` once the override is ticked.
    fn variant(&self, _: &Context<'_, Self>) -> ButtonVariant {
        match &self.step {
            MergeStep::Summary(preview) if confirm(preview, self.ticked).danger() => {
                ButtonVariant::Danger
            }
            _ => ButtonVariant::Primary,
        }
    }

    /// Merges as the summary stands, or asks for it again after a failure,
    /// and says how it went in a toast in `window`, a refusal in the words of
    /// the Project's forge.
    ///
    /// `cx` is the dialog's. Returns whether the dialog closes.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        self.merge_shown(window, cx)
    }
}

impl Render for MergeDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let preview = match &self.step {
            MergeStep::Preparing => {
                return body()
                    .child(self.waiting_summary(cx))
                    .child(method_row(asking(self.forge(cx), cx), cx))
                    .into_any_element();
            }
            MergeStep::Failed(why) => return unavailable(why.clone(), cx),
            MergeStep::Summary(preview) => preview.clone(),
        };
        let forge = self.forge(cx);
        let merging = dialog_kit::working(cx.entity_id());
        body()
            .child(Self::summary(&preview, forge, cx))
            .children(Self::blockers(&preview, forge, cx))
            .child(method_row(self.method_picker(&preview, merging, cx), cx))
            .children(self.override_box(&preview, cx))
            .when(self.agents_working(cx), |body| {
                body.child(
                    div()
                        .pt_3()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(checks_words::AGENTS_WORKING.get()),
                )
            })
            .into_any_element()
    }
}

/// The debug selector of the merge dialog's body, for tests to measure.
pub(crate) const MERGE_BODY: &str = "merge-dialog-body";

/// The merge dialog's body, in each step that shows its summary.
fn body() -> gpui::Div {
    v_flex().gap_1().debug_selector(|| MERGE_BODY.to_owned())
}

/// The width of the summary's labels.
const LABEL: f32 = 112.;

/// A summary row: `label` on the left, `value` beside it.
fn summary_row(label: &'static str, value: AnyElement, cx: &App) -> gpui::Div {
    h_flex()
        .items_start()
        .gap_3()
        .min_h(px(24.))
        .child(
            div()
                .w(px(LABEL))
                .flex_none()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(div().flex_1().min_w_0().text_body().child(value))
}

/// The Method row: its label, and `picker` beside it.
fn method_row(picker: AnyElement, cx: &App) -> gpui::Div {
    h_flex()
        .pt_2()
        .gap_3()
        .child(
            div()
                .w(px(LABEL))
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words::METHOD),
        )
        .child(picker)
}

/// The pull request's title over the rows.
fn heading(title: impl Into<SharedString>) -> AnyElement {
    div()
        .pb_2()
        .text_heading()
        .child(title.into())
        .into_any_element()
}

/// The Branch row's value: the number and where it merges.
fn branch(pr: &PrRef, forge: Option<Forge>, cx: &App) -> AnyElement {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .child(checks_words::branches(
            pr.number,
            pr.head.as_str(),
            pr.base.as_str(),
            forge,
        ))
        .into_any_element()
}

/// A flat bar `width` wide where a line `line` tall will be (the design
/// language's Loading: no shimmer, no shift).
fn bar(line: f32, width: f32, cx: &App) -> AnyElement {
    h_flex()
        .h(px(line))
        .child(
            div()
                .h(px(10.))
                .w(px(width))
                .rounded_sm()
                .bg(cx.theme().skeleton),
        )
        .into_any_element()
}

/// The widths of the After merging lines' bars, longest line first.
const AFTER_BARS: [f32; 4] = [180., 240., 210., 200.];

/// What Merge waits for, where the methods will be and as tall: the spinner
/// and the line saying GitHub is being asked.
fn asking(forge: Option<Forge>, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .h(px(ensemblr_ui::parts::DENSE_CONTROL))
        .min_w_0()
        .gap_2()
        .text_small()
        .text_color(muted)
        .child(
            div()
                .flex_none()
                .child(ensemblr_ui::status_mark::spinner(12., muted)),
        )
        .child(div().min_w_0().truncate().child(words::preparing(forge)))
        .into_any_element()
}

/// Why a dialog couldn't get what it shows, with the failed mark. Its button
/// asks again.
fn unavailable(why: SharedString, cx: &App) -> AnyElement {
    h_flex()
        .gap_2()
        .items_start()
        .text_body()
        .child(div().pt(px(3.)).child(crate::ui::status_mark::status_mark(
            ensemblr_core::activity::Mark::Failed {
                failure: ensemblr_core::timeline::TurnFailure::Other,
            },
            cx,
        )))
        .child(div().flex_1().min_w_0().child(why))
        .into_any_element()
}
