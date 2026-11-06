//! The Collaborators sheet (phase 16 §2.7, §3): invite an Account on the
//! same Sync server by its address, and the Workspace's Collaborators with
//! their keys' fingerprints, a changed key flagged, and Remove. Concierge's
//! settings parts draw it, as the Account sheet.

use ensemblr_client::CollaboratorView;
use ensemblr_core::WorkspaceId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{alert, group, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::{
    ActiveTheme as _, Disableable as _, IconName, WindowExt as _, h_flex, v_flex,
};

use crate::state::app::AppState;
use crate::state::sync::collaborators::CollaboratorsSheet;
use crate::strings::sync as words;
use crate::ui::setup::{PillTone, pill};

/// Opens `workspace`'s Collaborators sheet.
pub(crate) fn open_collaborators(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    show_collaborators(app, workspace, window, cx);
}

/// Opens it and answers its view, for the scenes.
pub(crate) fn show_collaborators(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) -> Entity<CollaboratorsSheet> {
    let sheet = cx.new(|cx| CollaboratorsSheet::new(app.clone(), workspace, window, cx));
    let shown = sheet.clone();
    let width = ensemblr_ui::dialog::width(ensemblr_ui::dialog::Size::Medium, window);
    window.open_dialog(cx, move |dialog, _, _| {
        let inviting = shown.clone();
        dialog
            .title(words::COLLABORATORS_TITLE)
            .w(width)
            .p(px(ensemblr_ui::dialog::PADDING))
            .on_ok(move |_, window, cx| {
                inviting.update(cx, |sheet, cx| {
                    if !sheet.busy {
                        sheet.invite(window, cx);
                    }
                });
                false
            })
            .child(shown.clone())
    });
    // The address takes the keyboard, so Enter invites. It goes after opening: the dialog takes the keyboard as it opens.
    let email = sheet.read(cx).email.clone();
    email.update(cx, |field, cx| field.focus(window, cx));
    sheet
}

impl CollaboratorsSheet {
    /// One Collaborator's row: their address and fingerprint, a pill when
    /// they were removed or their key changed, and Remove.
    fn collaborator(&self, collaborator: &CollaboratorView, cx: &Context<'_, Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let account = collaborator.account;
        let words_column = v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(
                div()
                    .truncate()
                    .text_body()
                    .when(collaborator.removed, |name| name.text_color(muted))
                    .child(SharedString::from(collaborator.email.as_str().to_owned())),
            )
            .child(
                div()
                    .truncate()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_small()
                    .text_color(muted)
                    .child(SharedString::from(collaborator.fingerprint.clone())),
            );
        let trailing = if collaborator.removed {
            pill(PillTone::Neutral, words::REMOVED, cx).into_any_element()
        } else {
            Button::new(SharedString::from(format!("sync-remove-{account}")))
                .ghost()
                .dense()
                .label(words::REMOVE)
                .disabled(self.busy)
                .on_click({
                    let (sheet, email) = (cx.entity(), collaborator.email.as_str().to_owned());
                    move |_, window, cx| {
                        let sheet = sheet.clone();
                        ensemblr_ui::dialog::confirm(
                            ensemblr_ui::dialog::Question {
                                title: words::remove_collaborator(&email).into(),
                                description: words::REMOVE_COLLABORATOR_LINE.into(),
                                ok: words::REMOVE.into(),
                                variant: gpui_component::button::ButtonVariant::Danger,
                            },
                            move |cx| sheet.update(cx, |this, cx| this.remove(account, cx)),
                            window,
                            cx,
                        );
                    }
                })
                .into_any_element()
        };
        v_flex()
            .px_3()
            .py_2()
            .gap_1()
            .child(
                h_flex()
                    .gap_3()
                    .child(words_column)
                    .when(collaborator.key_changed, |row| {
                        row.child(pill(PillTone::Failed, words::KEY_CHANGED, cx))
                    })
                    .child(trailing),
            )
            .when(collaborator.key_changed, |row| {
                row.child(note(words::KEY_CHANGED_LINE, cx))
            })
            .into_any_element()
    }
}

impl Render for CollaboratorsSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let collaborators: Vec<CollaboratorView> = self
            .app
            .read(cx)
            .sync()
            .workspace(self.workspace)
            .map(|view| view.collaborators.clone())
            .unwrap_or_default();
        let invite = h_flex()
            .w_full()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.email).dense().disabled(self.busy)),
            )
            .child(
                Button::new("sync-invite")
                    .primary()
                    .dense()
                    .label(words::INVITE)
                    .loading(self.busy)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.invite(window, cx))),
            );
        let list = if collaborators.is_empty() {
            note(words::NO_COLLABORATORS, cx)
                .text_body()
                .into_any_element()
        } else {
            group(
                collaborators
                    .iter()
                    .map(|collaborator| self.collaborator(collaborator, cx))
                    .collect(),
                cx,
            )
            .into_any_element()
        };
        v_flex()
            .w_full()
            .gap_4()
            .child(note(words::COLLABORATORS_LINE, cx).text_body())
            .child(invite)
            .children(
                self.failure
                    .clone()
                    .map(|why| alert(IconName::TriangleAlert, cx.theme().danger, why, cx)),
            )
            .child(list)
            .child(
                h_flex().w_full().pt_1().justify_end().child(
                    Button::new("sync-collaborators-done")
                        .ghost()
                        .dense()
                        .label(words::DONE)
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                ),
            )
    }
}
