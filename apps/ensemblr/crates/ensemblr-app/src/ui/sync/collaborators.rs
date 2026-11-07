//! The Collaborators sheet (phase 16 §2.7, §3): invite an Account on the
//! same Sync server by its address, and the Workspace's Collaborators with
//! their keys' fingerprints, a changed key flagged, and Remove. Concierge's
//! settings parts draw it, as the Account sheet.

use ensemblr_client::CollaboratorView;
use ensemblr_core::WorkspaceId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, group, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, div,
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
    // A form with its ×, but while it asks to remove someone, when Cancel
    // answers.
    ensemblr_ui::dialog::open_with(
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, cx| {
            let inviting = shown.clone();
            let backing = shown.clone();
            // Asking to remove someone, the sheet is that question alone.
            let title = shown.read(cx).removing.as_ref().map_or_else(
                || SharedString::from(words::COLLABORATORS_TITLE),
                |(_, email)| words::remove_collaborator(email).into(),
            );
            let dialog = dialog
                .on_cancel(move |_, window, cx| {
                    if backing.read(cx).removing.is_some() {
                        backing.update(cx, |sheet, cx| sheet.keep(window, cx));
                        return false;
                    }
                    true
                })
                .on_ok(move |_, window, cx| {
                    inviting.update(cx, |sheet, cx| {
                        // Enter never removes someone; it invites.
                        if !sheet.busy && sheet.removing.is_none() {
                            sheet.invite(window, cx);
                        }
                    });
                    false
                })
                .child(shown.clone());
            let kind = if shown.read(cx).removing.is_some() {
                ensemblr_ui::dialog::Kind::Confirm
            } else {
                ensemblr_ui::dialog::Kind::Form
            };
            (title, kind, dialog)
        },
    );
    // The address takes the keyboard, so Enter invites. The dialog takes the keyboard as it opens, and the button that opened it
    // may take it back as its click ends: the field takes it once both are done.
    let email = sheet.read(cx).email.clone();
    window.defer(cx, move |window, cx| {
        email.update(cx, |field, cx| field.focus(window, cx));
    });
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
            crate::ui::destructive::ghost(
                Button::new(SharedString::from(format!("sync-remove-{account}")))
                    .probe(format!("sync-remove-{}", collaborator.email.as_str())),
                cx,
            )
            .dense()
            .label(words::REMOVE)
            .disabled(self.busy)
            .on_click({
                let email = collaborator.email.as_str().to_owned();
                cx.listener(move |sheet, _, window, cx| {
                    sheet.ask_remove(account, email.clone(), window, cx);
                })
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

impl CollaboratorsSheet {
    /// Asking to remove someone: what it does, then Cancel and Remove.
    fn removing_view(&self, cx: &Context<'_, Self>) -> AnyElement {
        v_flex()
            .track_focus(&self.asking)
            .w_full()
            .gap_4()
            .child(div().text_body().child(words::REMOVE_COLLABORATOR_LINE))
            .child(
                h_flex()
                    .w_full()
                    .pt_1()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("sync-remove-cancel")
                            .outline()
                            .dense()
                            .label(words::CANCEL)
                            .on_click(cx.listener(|sheet, _, window, cx| sheet.keep(window, cx))),
                    )
                    .child(
                        Button::new("sync-remove-confirm")
                            .danger()
                            .dense()
                            .label(words::REMOVE)
                            .on_click(cx.listener(|sheet, _, _, cx| sheet.confirm_remove(cx))),
                    ),
            )
            .into_any_element()
    }
}

impl Render for CollaboratorsSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if self.removing.is_some() {
            return self.removing_view(cx);
        }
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
            .into_any_element()
    }
}
