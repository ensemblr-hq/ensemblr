//! The Discard dialog: the counts of what would go, asked of the daemon
//! as it opens, then the confirm; when the files changed meanwhile, the
//! new counts show and the user confirms again.

use ensemblr_client::{ClientError, DiscardPreview, DiscardScope, Failure, ReviewFailure};
use ensemblr_core::WorkspaceId;
use ensemblr_ui::dialog::{self as dialog_kit, Dialog, Size};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Task, Window, div,
};
use gpui_component::button::ButtonVariant;
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, v_flex};

use super::{parts, unavailable};
use crate::state::review::ReviewState;
use crate::state::toast::push as toast;
use crate::strings::failures;
use crate::strings::review::{dialogs as words, said, surface};

/// The discard dialog's content: the counts, then the confirm.
pub(crate) struct DiscardDialog {
    review: Entity<ReviewState>,
    /// The Workspace it opened for: what shows may change under it.
    workspace: Option<WorkspaceId>,
    scope: DiscardScope,
    preview: Option<Result<DiscardPreview, SharedString>>,
    /// What it asks, set as it opens.
    title: SharedString,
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
    show_discard(&view, title, window, cx);
}

/// Opens `view` as the discard dialog, titled `title`.
pub(crate) fn show_discard(
    view: &Entity<DiscardDialog>,
    title: String,
    window: &mut Window,
    cx: &mut App,
) {
    view.update(cx, |view, _| view.title = title.into());
    dialog_kit::open(Size::Small, view, window, cx);
}

impl DiscardDialog {
    fn new(review: Entity<ReviewState>, scope: DiscardScope, cx: &mut Context<'_, Self>) -> Self {
        let workspace = review.read(cx).shown().workspace;
        let mut dialog = Self {
            review,
            workspace,
            scope,
            preview: None,
            title: SharedString::default(),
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
            title: SharedString::default(),
        }
    }

    /// The dialog still asking `review` what a discard of `scope` would do:
    /// the snapshots' way in.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn asking(review: Entity<ReviewState>, scope: DiscardScope) -> Self {
        Self {
            review,
            workspace: None,
            scope,
            preview: None,
            title: SharedString::new_static(""),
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
                cx.notify();
            });
        })
        .detach();
    }

    /// Discards, against the counts shown; a preview that failed is asked
    /// for again instead. When the files changed since, the new counts show,
    /// with why, and the user confirms again.
    fn discard_shown(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let token = match &self.preview {
            Some(Ok(preview)) => preview.token.clone(),
            Some(Err(_)) => {
                self.preview = None;
                self.ask(cx);
                cx.notify();
                return Task::ready(Ok(false));
            }
            None => return Task::ready(Ok(false)),
        };
        let (workspace, scope) = (self.workspace, self.scope.clone());
        let done = self
            .review
            .update(cx, |review, cx| review.discard(workspace, scope, token, cx));
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let said = match done.await {
                Ok(discarded) => {
                    Notification::info(said::discarded(discarded.tracked, discarded.untracked))
                }
                Err(ClientError::Daemon(Failure::Review(ReviewFailure::DiscardStale))) => {
                    let _gone = this.update(cx, DiscardDialog::ask);
                    return Err(words::STALE.into());
                }
                Err(error) => crate::state::toast::refusal(&error),
            };
            cx.update(|cx| toast(handle, said, cx));
            Ok(true)
        })
    }
}

impl Dialog for DiscardDialog {
    /// A preview that failed, the daemon gone say, can't be acted on: the
    /// dialog says so instead of asking.
    fn title(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        Some(if matches!(self.preview, Some(Err(_))) {
            words::DISCARD_FAILED.into()
        } else {
            self.title.clone()
        })
    }

    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(match &self.preview {
            Some(Err(_)) => surface::TRY_AGAIN.into(),
            _ if dialog_kit::working(cx.entity_id()) => words::DISCARDING.into(),
            Some(Ok(preview)) => words::discard(preview.tracked, preview.untracked).into(),
            None => words::DISCARD.into(),
        })
    }

    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        match &self.preview {
            Some(Ok(preview)) => {
                preview.tracked + preview.untracked > 0 || dialog_kit::working(cx.entity_id())
            }
            Some(Err(_)) => true,
            None => false,
        }
    }

    /// Discarded work can't come back; asking again for the counts can.
    fn variant(&self, _: &Context<'_, Self>) -> ButtonVariant {
        if matches!(self.preview, Some(Err(_))) {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Danger
        }
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        self.discard_shown(window, cx)
    }
}

impl Render for DiscardDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let preview = match &self.preview {
            None => return parts::quiet(surface::LOADING, cx).px_0().into_any_element(),
            Some(Err(why)) => return unavailable(why.clone(), cx),
            Some(Ok(preview)) => preview,
        };
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_2()
            .text_body()
            .child(words::discard_body(preview.tracked, preview.untracked))
            .children(
                words::running(preview.sessions_running)
                    .map(|running| div().text_color(muted).child(running)),
            )
            .into_any_element()
    }
}
