//! The review dialogs (plan §3.3; DL §4: 560 wide): Merge in two steps,
//! its summary and then the merge itself, opening at its summary's size
//! with bars where GitHub's answers go; Discard with its counts and its
//! re-confirm when the files changed meanwhile; Reply; Delete comment.
//! Escape or Cancel does nothing; the frame dims the window behind them.

use ensemblr_client::{ClientError, DiscardPreview, DiscardScope, Failure, ReviewFailure};
use ensemblr_core::review::CommentId;
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_core::review::merge::{MergeMethod, MergePreview};
use ensemblr_core::review::pr::{PrRef, PrSnapshot};
use ensemblr_ui::grow::GrowCap;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::{self, TypeRamp as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Selectable as _, WindowExt as _, h_flex, v_flex,
};

use super::parts;
use crate::model::review::checks::tally;
use crate::model::review::merge::{Confirm, confirm, methods};
use crate::state::review::ReviewState;
use crate::state::review::actions::toast;
use ensemblr_ui::dialog::{self as dialog_kit, Kind, Size};

use crate::strings::failures;
use crate::strings::review::{checks as checks_words, dialogs as words, said, surface};

/// Where the merge dialog stands.
#[derive(Debug)]
pub(crate) enum MergeStep {
    /// Asking GitHub what a merge would do.
    Preparing,
    /// The summary: the first step.
    Summary(Box<MergePreview>),
    /// The merge runs: the second step.
    Merging(Box<MergePreview>),
    /// The summary couldn't be made.
    Failed(SharedString),
}

/// The merge dialog's content.
pub(crate) struct MergeDialog {
    review: Entity<ReviewState>,
    /// The window the dialog is open in: a summary that can't be made
    /// closes it and lands under Merge… in Checks instead.
    window: Option<gpui::AnyWindowHandle>,
    step: MergeStep,
    method: MergeMethod,
    ticked: bool,
}

/// Opens the merge dialog: its summary first, from a fresh refresh.
pub(crate) fn merge(review: Entity<ReviewState>, window: &mut Window, cx: &mut App) {
    review.update(cx, |review, cx| review.set_merge_failure(None, cx));
    let handle = window.window_handle();
    let view = cx.new(|cx| MergeDialog::new(review, Some(handle), cx));
    show_merge(view, window, cx);
}

/// Opens `view` as the merge dialog.
pub(crate) fn show_merge(view: Entity<MergeDialog>, window: &mut Window, cx: &mut App) {
    dialog_kit::open(
        Kind::Form,
        Size::Medium,
        window,
        cx,
        move |dialog, _, cx| {
            // Read each draw: the number arrives with the summary, and a summary
            // that couldn't be made retitles the dialog to say so.
            let shown = view.read(cx);
            let title: SharedString = if matches!(shown.step, MergeStep::Failed(_)) {
                words::MERGE_FAILED.into()
            } else {
                shown
                    .number(cx)
                    .map_or_else(|| words::MERGE.to_owned(), words::merge_title)
                    .into()
            };
            let confirming = view.clone();
            (
                title,
                dialog
                // Enter takes the dialog's next step, as its button does.
                .on_ok(move |_, window, cx| {
                    confirming.update(cx, |dialog, cx| dialog.confirm(window, cx));
                    false
                })
                .child(view.clone()),
            )
        },
    );
}

impl MergeDialog {
    /// The dialog for `review`'s pull request, its summary on its way.
    pub(crate) fn new(
        review: Entity<ReviewState>,
        window: Option<gpui::AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut dialog = Self {
            review,
            window,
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
        let asked = self
            .review
            .update(cx, |review, cx| review.preview_merge(cx));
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
        let method = methods(&preview)[0];
        Self {
            review,
            window: None,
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
            window: None,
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

    /// The pull request's number: the summary's, and the panel's while the
    /// summary is on its way, so the title never changes as it lands.
    fn number(&self, cx: &App) -> Option<u64> {
        match &self.step {
            MergeStep::Summary(preview) | MergeStep::Merging(preview) => Some(preview.pr.number),
            MergeStep::Preparing => self.shown_pr(cx).map(|pr| pr.pr.number),
            MergeStep::Failed(_) => None,
        }
    }

    /// The pull request as the panel behind the dialog shows it.
    fn shown_pr<'a>(&self, cx: &'a App) -> Option<&'a PrSnapshot> {
        self.review.read(cx).shown().checks.as_ref()?.pr.as_ref()
    }

    /// Takes in GitHub's `answer`: the summary, or why there is none.
    pub(crate) fn receive(
        &mut self,
        answer: Result<Box<MergePreview>, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        self.step = match answer {
            Ok(preview) => {
                self.method = methods(&preview).first().copied().unwrap_or_default();
                MergeStep::Summary(preview)
            }
            Err(error) => {
                let why: SharedString = failures::of(&error).into();
                let failure = crate::state::review::MergeFailure {
                    why: why.clone(),
                    command: failures::command(&error),
                };
                self.review.update(cx, |review, cx| {
                    review.set_merge_failure(Some(failure), cx);
                });
                if let Some(handle) = self.window {
                    cx.defer(move |cx| {
                        let _closed = handle.update(cx, |_, window, cx| window.close_dialog(cx));
                    });
                }
                MergeStep::Failed(why)
            }
        };
        cx.notify();
    }

    /// Ticks the override, or unticks it.
    pub(crate) fn set_ticked(&mut self, ticked: bool, cx: &mut Context<'_, Self>) {
        self.ticked = ticked;
        cx.notify();
    }

    /// The second step: merges, against the head the summary showed. A
    /// push since fails as `head_moved`, and the summary is made again.
    pub(crate) fn confirm(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let MergeStep::Summary(preview) = &self.step else {
            return;
        };
        let check = confirm(preview, self.ticked);
        if !check.allowed() {
            return;
        }
        let (method, head, override_checks) = (self.method, preview.head, check.danger());
        let merged = self.review.update(cx, |review, cx| {
            review.merge(method, override_checks, head, cx)
        });
        let MergeStep::Summary(preview) = std::mem::replace(&mut self.step, MergeStep::Preparing)
        else {
            return;
        };
        self.step = MergeStep::Merging(preview);
        cx.notify();
        let handle = window.window_handle();
        cx.spawn_in(window, async move |this, cx| {
            let merged = merged.await;
            let _gone = this.update_in(cx, |dialog, window, cx| match merged {
                Ok(outcome) => {
                    window.close_dialog(cx);
                    toast(handle, Notification::success(words::merged(&outcome)), cx);
                }
                Err(
                    error @ ClientError::Daemon(Failure::Review(ReviewFailure::HeadMoved {
                        ..
                    })),
                ) => {
                    toast(handle, Notification::info(failures::of(&error)), cx);
                    *dialog = Self::new(dialog.review.clone(), dialog.window, cx);
                    cx.notify();
                }
                Err(error) => {
                    toast(handle, crate::state::toast::refusal(&error), cx);
                    if let MergeStep::Merging(preview) =
                        std::mem::replace(&mut dialog.step, MergeStep::Preparing)
                    {
                        dialog.step = MergeStep::Summary(preview);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The summary's rows.
    fn summary(preview: &MergePreview, cx: &App) -> AnyElement {
        let row = |label: &'static str, value: AnyElement| summary_row(label, value, cx);
        let tally = checks_words::tally(tally(&preview.checks));
        let checks = if tally.is_empty() {
            checks_words::empty(crate::model::review::checks::Section::Checks).to_owned()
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
            .child(words::base_sync(preview.after.base_sync, base))
            .child(words::archive(preview.after.archive));
        v_flex()
            .gap_1()
            .child(heading(preview.title.clone()))
            .child(row(words::BRANCH, branch(&preview.pr, cx)))
            .child(row(words::CHECKS, div().child(checks).into_any_element()))
            .child(row(
                words::COMMENTS,
                div()
                    .child(words::comments(preview.unresolved_comments))
                    .into_any_element(),
            ))
            .child(row(
                words::TODOS,
                div()
                    .child(words::todos(preview.open_todos))
                    .into_any_element(),
            ))
            .child(row(words::AFTER, after.into_any_element()))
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
                words::BRANCH,
                shown.as_ref().map_or_else(
                    || bar(type_ramp::SMALL.line, 260., cx),
                    |(_, pr)| branch(pr, cx),
                ),
            ))
            .child(row(words::CHECKS, bar(type_ramp::BODY.line, 72., cx)))
            .child(row(words::COMMENTS, bar(type_ramp::BODY.line, 104., cx)))
            .child(row(words::TODOS, bar(type_ramp::BODY.line, 64., cx)))
            .child(row(
                words::AFTER,
                v_flex().gap_1().children(after).into_any_element(),
            ))
            .into_any_element()
    }

    /// What stands in the way, each one line with the failed mark.
    fn blockers(preview: &MergePreview, cx: &App) -> Option<AnyElement> {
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
                        .child(div().min_w_0().child(words::blocker(blocker)))
                }))
                .into_any_element()
        })
    }

    /// The method picker: the repository's methods, the default first.
    fn method_picker(&self, preview: &MergePreview, cx: &mut Context<'_, Self>) -> AnyElement {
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

    /// Cancel and Merge, on the right; with blockers, the override first.
    /// With no summary yet, Merge waits and what it waits for shows first.
    fn footer(
        &self,
        preview: Option<&MergePreview>,
        merging: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let check = preview.map(|preview| confirm(preview, self.ticked));
        let allowed = check.as_ref().is_some_and(Confirm::allowed);
        let ok = Button::new("merge-confirm")
            .dense()
            .label(if merging {
                words::MERGING
            } else {
                words::MERGE
            })
            .disabled(merging || !allowed)
            .map(|button| {
                if check.as_ref().is_some_and(Confirm::danger) {
                    button.with_variant(ButtonVariant::Danger)
                } else {
                    button.primary_action(!merging && allowed, cx)
                }
            })
            .on_click(cx.listener(|dialog, _, window, cx| dialog.confirm(window, cx)));
        let ok = match &check {
            Some(Confirm::Refused(blocker)) => ok.tip(words::blocker(blocker)),
            _ => ok,
        };
        h_flex()
            .pt_3()
            .gap_2()
            .when(check.is_none(), |row| row.child(asking(cx)))
            .when(matches!(check, Some(Confirm::Override { .. })), |row| {
                row.child(
                    Checkbox::new("merge-override")
                        .checked(self.ticked)
                        .label(words::OVERRIDE)
                        .on_click(cx.listener(|dialog, ticked: &bool, _, cx| {
                            dialog.set_ticked(*ticked, cx);
                        })),
                )
            })
            .child(div().flex_1())
            .child(
                Button::new("merge-cancel")
                    .dense()
                    .outline()
                    .label(words::CANCEL)
                    // A merge sent can't be called back.
                    .disabled(merging)
                    .on_click(|_, window, cx| window.close_dialog(cx)),
            )
            .child(ok)
            .into_any_element()
    }
}

impl Render for MergeDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let (preview, merging) = match &self.step {
            MergeStep::Preparing => {
                return body()
                    .child(self.waiting_summary(cx))
                    .child(method_row(waiting_picker(cx), cx))
                    .child(self.footer(None, false, cx))
                    .into_any_element();
            }
            MergeStep::Failed(why) => {
                return unavailable(
                    why.clone(),
                    cx.listener(|dialog, _, _, cx| dialog.ask(cx)),
                    cx,
                );
            }
            MergeStep::Summary(preview) => (preview.clone(), false),
            MergeStep::Merging(preview) => (preview.clone(), true),
        };
        body()
            .child(Self::summary(&preview, cx))
            .children(Self::blockers(&preview, cx))
            .child(method_row(self.method_picker(&preview, cx), cx))
            .child(self.footer(Some(&preview), merging, cx))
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
fn branch(pr: &PrRef, cx: &App) -> AnyElement {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .child(checks_words::branches(
            pr.number,
            pr.head.as_str(),
            pr.base.as_str(),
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

/// The methods' place while the repository's are on their way: a bar
/// where each button's label will be, at the buttons' height.
fn waiting_picker(cx: &App) -> AnyElement {
    h_flex()
        .h(px(ensemblr_ui::parts::DENSE_CONTROL))
        .gap_6()
        .px_3()
        .children([48., 88., 48.].map(|width| bar(DENSE_LABEL, width, cx)))
        .into_any_element()
}

/// A dense button's label line.
const DENSE_LABEL: f32 = type_ramp::SMALL.line;

/// What Merge waits for, where the override would sit: the spinner and
/// the line saying GitHub is being asked.
fn asking(cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .min_w_0()
        .gap_2()
        .text_small()
        .text_color(muted)
        .child(
            div()
                .flex_none()
                .child(ensemblr_ui::status_mark::spinner(12., muted)),
        )
        .child(div().min_w_0().truncate().child(words::PREPARING))
        .into_any_element()
}

/// A dialog that couldn't get what it shows: why, with the failed mark, and
/// Close beside Try again, which asks again (and, once it answers, asks
/// the user's question afresh).
fn unavailable(
    why: SharedString,
    again: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_3()
        .child(
            h_flex()
                .gap_2()
                .items_start()
                .text_size(px(13.))
                .child(div().pt(px(3.)).child(crate::ui::status_mark::status_mark(
                    ensemblr_core::activity::Mark::Failed {
                        failure: ensemblr_core::timeline::TurnFailure::Other,
                    },
                    cx,
                )))
                .child(div().flex_1().min_w_0().child(why)),
        )
        .child(
            h_flex()
                .gap_2()
                .justify_end()
                .child(
                    Button::new("dialog-close")
                        .dense()
                        .outline()
                        .label(surface::CLOSE)
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .child(
                    Button::new("dialog-try-again")
                        .dense()
                        .primary()
                        .label(surface::TRY_AGAIN)
                        .on_click(again),
                ),
        )
        .into_any_element()
}

/// The discard dialog's content: the counts, then the confirm.
pub(crate) struct DiscardDialog {
    review: Entity<ReviewState>,
    scope: DiscardScope,
    preview: Option<Result<DiscardPreview, SharedString>>,
    /// The files changed since the dialog opened: these are the new counts.
    stale: bool,
    busy: bool,
}

/// Opens the discard dialog for `scope`, `file` naming one file.
pub(crate) fn discard(
    review: Entity<ReviewState>,
    scope: DiscardScope,
    file: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) {
    let title = words::discard_title(file);
    let view = cx.new(|cx| DiscardDialog::new(review, scope, cx));
    show_discard(view, title, window, cx);
}

/// Opens `view` as the discard dialog, titled `title`.
pub(crate) fn show_discard(
    view: Entity<DiscardDialog>,
    title: String,
    window: &mut Window,
    cx: &mut App,
) {
    dialog_kit::open(
        Kind::Confirm,
        Size::Small,
        window,
        cx,
        move |dialog, _, cx| {
            // A preview that failed, the daemon gone say, can't be acted on:
            // the dialog says so instead of asking.
            let failed = matches!(view.read(cx).preview, Some(Err(_)));
            let title: SharedString = if failed {
                words::DISCARD_FAILED.into()
            } else {
                title.clone().into()
            };
            (
                title,
                dialog
                // Enter never discards: what goes can't come back, so only
                // the dialog's button does it.
                .on_ok(|_, _, _| false)
                .child(view.clone()),
            )
        },
    );
}

impl DiscardDialog {
    fn new(review: Entity<ReviewState>, scope: DiscardScope, cx: &mut Context<'_, Self>) -> Self {
        let mut dialog = Self {
            review,
            scope,
            preview: None,
            stale: false,
            busy: false,
        };
        dialog.ask(cx);
        dialog
    }

    /// The dialog showing `preview`: the snapshots' way in.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn showing(
        review: Entity<ReviewState>,
        scope: DiscardScope,
        preview: DiscardPreview,
    ) -> Self {
        Self {
            review,
            scope,
            preview: Some(Ok(preview)),
            stale: false,
            busy: false,
        }
    }

    /// What the discard would do now.
    fn ask(&mut self, cx: &mut Context<'_, Self>) {
        let scope = self.scope.clone();
        let asked = self
            .review
            .update(cx, |review, cx| review.preview_discard(scope, cx));
        cx.spawn(async move |this, cx| {
            let answer = asked.await;
            let _gone = this.update(cx, |dialog, cx| {
                dialog.preview = Some(answer.map_err(|error| failures::of(&error).into()));
                dialog.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Discards, against the counts shown; when the files changed since,
    /// the new counts show and the user confirms again.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        // One discard at a time: a second Enter or click waits for it.
        if self.busy {
            return;
        }
        let Some(Ok(preview)) = &self.preview else {
            return;
        };
        let (scope, token) = (self.scope.clone(), preview.token.clone());
        let done = self
            .review
            .update(cx, |review, cx| review.discard(scope, token, cx));
        self.busy = true;
        cx.notify();
        let handle = window.window_handle();
        cx.spawn_in(window, async move |this, cx| {
            let done = done.await;
            let _gone = this.update_in(cx, |dialog, window, cx| match done {
                Ok(discarded) => {
                    window.close_dialog(cx);
                    toast(
                        handle,
                        Notification::info(said::discarded(discarded.tracked, discarded.untracked)),
                        cx,
                    );
                }
                Err(ClientError::Daemon(Failure::Review(ReviewFailure::DiscardStale))) => {
                    dialog.stale = true;
                    dialog.ask(cx);
                }
                Err(error) => {
                    window.close_dialog(cx);
                    toast(handle, crate::state::toast::refusal(&error), cx);
                }
            });
        })
        .detach();
    }
}

impl Render for DiscardDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let preview = match &self.preview {
            None => return parts::quiet(surface::LOADING, cx).px_0().into_any_element(),
            Some(Err(why)) => {
                return unavailable(
                    why.clone(),
                    cx.listener(|dialog, _, _, cx| {
                        dialog.preview = None;
                        dialog.ask(cx);
                        cx.notify();
                    }),
                    cx,
                );
            }
            Some(Ok(preview)) => preview.clone(),
        };
        let nothing = preview.tracked + preview.untracked == 0;
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_2()
            .text_body()
            .when(self.stale, |body| {
                body.child(div().font_weight(FontWeight::MEDIUM).child(words::STALE))
            })
            .child(words::discard_body(preview.tracked, preview.untracked))
            .children(
                words::running(preview.sessions_running)
                    .map(|running| div().text_color(muted).child(running)),
            )
            .child(
                h_flex()
                    .pt_2()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("discard-cancel")
                            .dense()
                            .outline()
                            .label(words::CANCEL)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("discard-confirm")
                            .dense()
                            .with_variant(ButtonVariant::Danger)
                            .label(if self.busy {
                                words::DISCARDING.to_owned()
                            } else {
                                words::discard(preview.tracked, preview.untracked)
                            })
                            .disabled(nothing || self.busy)
                            .on_click(
                                cx.listener(|dialog, _, window, cx| dialog.confirm(window, cx)),
                            ),
                    ),
            )
            .into_any_element()
    }
}

/// A line of the Reply field: 14 px text at the windows' 1.45 line height.
const REPLY_LINE: f32 = 14. * 1.45;

/// Opens a reply to `comment`.
pub(crate) fn reply(
    review: Entity<ReviewState>,
    comment: CommentId,
    window: &mut Window,
    cx: &mut App,
) {
    let cap = std::rc::Rc::new(std::cell::Cell::new(GrowCap::for_window(
        window, REPLY_LINE,
    )));
    let input = cx.new(|cx| {
        TextareaState::new(window, cx)
            .placeholder(surface::REPLY_PLACEHOLDER)
            .submit_on_enter(false)
            .auto_grow(REPLY_ROWS, cap.get().rows().max(REPLY_ROWS))
    });
    let quoted = quote(&review, comment, cx);
    let title: SharedString = author_of(&review, comment, cx)
        .map_or_else(
            || surface::REPLY.to_owned(),
            |author| surface::reply_to(&author),
        )
        .into();
    // ⌘↵ sends from the field; Enter alone starts a new line.
    {
        // The callback gets its field as the emitter: holding a handle of
        // its own would keep the field alive after the dialog closes.
        let review = review.clone();
        window
            .subscribe(&input, cx, move |field, event: &InputEvent, window, cx| {
                if matches!(
                    event,
                    InputEvent::PressEnter {
                        secondary: true,
                        ..
                    }
                ) {
                    send_reply(&review, comment, &field, window, cx);
                }
            })
            .detach();
    }
    let (field, shown) = (input.clone(), input.clone());
    dialog_kit::open(
        Kind::Form,
        Size::Medium,
        window,
        cx,
        move |dialog, window, cx| {
            let (review, input) = (review.clone(), input.clone());
            // It grows with the reply to two fifths of the window, then scrolls.
            let mut grow = cap.get();
            grow.fit(&input, REPLY_LINE, window, cx);
            cap.set(grow);
            let send = Button::new("reply-send")
                .dense()
                .primary()
                .label(surface::REPLY)
                .on_click(move |_, window, cx| {
                    send_reply(&review, comment, &input, window, cx);
                });
            let field = Textarea::new(&shown);
            (
                title.clone(),
                dialog
                    .children(
                        quoted
                            .as_ref()
                            .map(|(place, body)| quote_block(place, body, cx)),
                    )
                    .child(div().text_reading().child(field))
                    .footer(dialog_kit::footer(surface::CANCEL, send, false)),
            )
        },
    );
    // The dialog takes the keyboard as it opens, and a menu it came from
    // gives it back as it closes: the field takes it once both are done.
    window.defer(cx, move |window, cx| {
        field.update(cx, |field, cx| field.focus(window, cx));
    });
}

/// The least the reply field shows, in lines: room to write more than one.
const REPLY_ROWS: usize = 3;

/// The comment a reply answers: where it sits, and its words.
fn quote(
    review: &Entity<ReviewState>,
    comment: CommentId,
    cx: &App,
) -> Option<(SharedString, SharedString)> {
    let state = review.read(cx);
    let view = state
        .shown()
        .review
        .comments
        .iter()
        .find(|view| view.comment.id == comment)?;
    let path = view.comment.path.as_str();
    let place = view
        .comment
        .anchor
        .line
        .map_or_else(|| path.to_owned(), |line| format!("{path}:{line}"));
    Some((place.into(), view.comment.body.clone().into()))
}

/// Who wrote `comment`, as its thread names them.
fn author_of(review: &Entity<ReviewState>, comment: CommentId, cx: &App) -> Option<String> {
    let state = review.read(cx);
    let author = &state
        .shown()
        .review
        .comments
        .iter()
        .find(|view| view.comment.id == comment)?
        .comment
        .author;
    let session = match author {
        CommentAuthor::Agent { session } => state
            .app()
            .read(cx)
            .store()
            .sessions
            .get(session)
            .and_then(|summary| summary.name.clone()),
        _ => None,
    };
    Some(checks_words::author(author, session.as_deref()))
}

/// The quoted comment over the reply field, its words cut at four lines.
fn quote_block(place: &SharedString, body: &SharedString, cx: &App) -> gpui::Div {
    v_flex()
        .gap_1()
        .pl_3()
        .border_l_2()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().muted_foreground)
                .child(place.clone()),
        )
        .child(
            div()
                .text_body()
                .line_clamp(4)
                .text_ellipsis()
                .child(body.clone()),
        )
}

/// Sends the Reply dialog's text, when it has any, and closes it.
fn send_reply(
    review: &Entity<ReviewState>,
    comment: CommentId,
    input: &Entity<TextareaState>,
    window: &mut Window,
    cx: &mut App,
) {
    let body = input.read(cx).value().trim().to_owned();
    if body.is_empty() {
        return;
    }
    let handle = window.window_handle();
    let sent = review.update(cx, |review, cx| review.reply(comment, body, cx));
    window.close_dialog(cx);
    cx.spawn(async move |cx| {
        if let Err(error) = sent.await {
            cx.update(|cx| toast(handle, crate::state::toast::refusal(&error), cx));
        }
    })
    .detach();
}

/// Asks before deleting `comment` with its replies.
pub(crate) fn delete_comment(
    review: Entity<ReviewState>,
    comment: CommentId,
    window: &mut Window,
    cx: &mut App,
) {
    dialog_kit::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let review = review.clone();
        alert
            .confirm()
            .title(words::DELETE_COMMENT_TITLE)
            .description(words::DELETE_COMMENT_BODY)
            .ok_text(surface::DELETE)
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(surface::CANCEL)
            .on_ok(move |_, window, cx| {
                let handle = Some(window.window_handle());
                review.update(cx, |review, cx| review.delete_comment(comment, handle, cx));
                true
            })
    });
}
