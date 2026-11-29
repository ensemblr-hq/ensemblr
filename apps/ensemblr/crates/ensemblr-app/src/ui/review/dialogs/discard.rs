//! The Discard dialog: the counts of what would go, asked of the daemon
//! as it opens, then the confirm; when the files changed meanwhile, the
//! new counts show and the user confirms again. Enter never discards.

use ensemblr_client::{ClientError, DiscardPreview, DiscardScope, Failure, ReviewFailure};
use ensemblr_core::WorkspaceId;
use ensemblr_ui::dialog::{self as dialog_kit, Kind, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex, v_flex};

use super::{parts, unavailable};
use crate::state::review::ReviewState;
use crate::state::review::actions::toast;
use crate::strings::failures;
use crate::strings::review::{dialogs as words, said, surface};

/// The discard dialog's content: the counts, then the confirm.
pub(crate) struct DiscardDialog {
    review: Entity<ReviewState>,
    /// The Workspace it opened for: what shows may change under it.
    workspace: Option<WorkspaceId>,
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
                .child(view.clone())
                .probe("discard-dialog"),
            )
        },
    );
}

impl DiscardDialog {
    fn new(review: Entity<ReviewState>, scope: DiscardScope, cx: &mut Context<'_, Self>) -> Self {
        let workspace = review.read(cx).shown().workspace;
        let mut dialog = Self {
            review,
            workspace,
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
            workspace: None,
            scope,
            preview: Some(Ok(preview)),
            stale: false,
            busy: false,
        }
    }

    /// What the discard would do now.
    fn ask(&mut self, cx: &mut Context<'_, Self>) {
        let (workspace, scope) = (self.workspace, self.scope.clone());
        let asked = self.review.update(cx, |review, cx| {
            review.preview_discard(workspace, scope, cx)
        });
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
        let (workspace, scope, token) = (self.workspace, self.scope.clone(), preview.token.clone());
        let done = self
            .review
            .update(cx, |review, cx| review.discard(workspace, scope, token, cx));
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
                                String::from(words::DISCARDING)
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
