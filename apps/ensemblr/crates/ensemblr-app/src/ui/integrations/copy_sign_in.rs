//! "Copy sign-in to…" (phase 19 §7.3, §7.4): pick `gh`, an Infisical Machine
//! Identity or Linear, and the Environment that gets it. Linear signs the
//! target in itself through the browser here, so no token is copied; the
//! others pass a secret through the app once. A target that keeps secrets in
//! a file says so before the copy.

use std::rc::Rc;

use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{alert, note};
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, WindowExt as _, h_flex, v_flex,
};

use crate::state::app::AppState;
use crate::state::environments::Slot;
use crate::state::environments::copy::{self, What};
use crate::state::environments::list::Choice;
use crate::strings::copy as words;
use crate::ui::environments::targets::{self, Route};
use crate::ui::settings::header::{self, Editing};

/// Opens the dialog for the Environment Settings names, or this computer's.
/// `None` while there is nowhere to copy to.
pub(crate) fn open(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<SignInView>> {
    let editing = cx.try_global::<Editing>().and_then(|editing| editing.0);
    let choices = app.read(cx).environment_choices();
    let from = header::editing(&choices, editing)?.clone();
    let targets = app.read(cx).copy_targets(from.id);
    if targets.is_empty() {
        return None;
    }
    let view = cx.new(|cx| SignInView::new(Route::new(app.clone(), from, targets), cx));
    let shown = view.clone();
    dialog::open(Kind::Form, Size::Medium, window, cx, move |dialog, _, _| {
        (words::SIGN_IN_TITLE.into(), dialog.child(shown.clone()))
    });
    Some(view)
}

/// What the dialog holds.
pub(crate) struct SignInView {
    route: Route,
    what: Vec<What>,
    chosen: usize,
    /// Whether the chosen target keeps secrets in a file; `None` while the
    /// check is pending, when nothing may be copied yet.
    file_store: Option<bool>,
}

impl SignInView {
    pub(crate) fn new(route: Route, cx: &mut Context<'_, Self>) -> Self {
        let view = Self {
            route,
            what: vec![What::Gh, What::Linear],
            chosen: 0,
            file_store: None,
        };
        view.ask_sign_ins(cx);
        view.ask_store(cx);
        view
    }

    fn ask_sign_ins(&self, cx: &mut Context<'_, Self>) {
        let app = self.route.app.read(cx);
        let (Some(client), Some(ssh)) = (
            app.client_for(self.route.from.id).cloned(),
            app.ssh_places(),
        ) else {
            return;
        };
        let running = ssh.io.run(async move { copy::sign_ins(&client).await });
        cx.spawn(async move |this, cx| {
            if let Some(Ok(found)) = running.await {
                let _gone = this.update(cx, |this, cx| {
                    this.what = found.what;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn ask_store(&self, cx: &mut Context<'_, Self>) {
        let app = self.route.app.read(cx);
        let Some(target) = self.route.selected else {
            return;
        };
        let (Some(client), Some(ssh)) = (app.client_for(target).cloned(), app.ssh_places()) else {
            return;
        };
        let running = ssh
            .io
            .run(async move { copy::keeps_in_file(&client).await });
        cx.spawn(async move |this, cx| {
            // A check that failed warns, as a weak store does.
            let file = !matches!(running.await, Some(Ok(false)));
            let _gone = this.update(cx, |this, cx| {
                if this.route.selected == Some(target) {
                    this.file_store = Some(file);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Shows what a Linear or `gh` copy would say, for fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fixture(
        &mut self,
        what: Vec<What>,
        chosen: usize,
        file_store: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.what = what;
        self.chosen = chosen;
        self.file_store = Some(file_store);
        cx.notify();
    }

    fn target(&self) -> Option<&Choice> {
        self.route
            .targets
            .iter()
            .find(|target| Some(target.id) == self.route.selected)
    }

    fn what_name(what: &What) -> String {
        match what {
            What::Gh => words::GITHUB.to_owned(),
            What::Linear => words::LINEAR.to_owned(),
            What::Infisical { label, .. } => words::infisical(label),
        }
    }

    fn note_of(what: &What) -> &'static str {
        match what {
            What::Gh => words::GITHUB_NOTE,
            What::Linear => words::LINEAR_NOTE,
            What::Infisical { .. } => words::INFISICAL_NOTE,
        }
    }

    fn copy(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (Some(target), Some(what), false) = (
            self.target().cloned(),
            self.what.get(self.chosen).cloned(),
            self.route.busy || self.file_store.is_none(),
        ) else {
            return;
        };
        let (own, from, to, ssh) = {
            let app = self.route.app.read(cx);
            (
                app.client_in(Slot::Own),
                app.client_for(self.route.from.id).cloned(),
                app.client_for(target.id).cloned(),
                app.ssh_places(),
            )
        };
        let (Some(own), Some(from), Some(to), Some(ssh)) = (own, from, to, ssh) else {
            return;
        };
        self.route.busy = true;
        self.route.error = None;
        // Linear's page opens in the browser here: the request runs on the
        // I/O runtime, so the address comes back over a channel.
        let (url_sender, url) = tokio::sync::oneshot::channel::<String>();
        let name = Self::what_name(&what);
        let linear = what == What::Linear;
        let running = ssh.io.run({
            let what = what.clone();
            async move {
                copy::copy_sign_in(&own, &from, &what, &to, move |address| {
                    let _gone = url_sender.send(address.to_owned());
                })
                .await
            }
        });
        let handle = window.window_handle();
        if linear {
            cx.spawn(async move |_, cx| {
                if let Ok(address) = url.await {
                    cx.update(|cx| cx.open_url(&address));
                }
            })
            .detach();
        }
        cx.spawn(async move |this, cx| {
            let result = running.await;
            let _gone = this.update(cx, |this, cx| {
                this.route.busy = false;
                match result {
                    Some(Ok(())) => {
                        let text = if linear {
                            words::linear_connected(&target.name)
                        } else {
                            words::sign_in_copied(&name, &target.name)
                        };
                        let _closed = handle.update(cx, |_, window, cx| {
                            window.close_dialog(cx);
                            window.push_notification(Notification::info(text), cx);
                        });
                    }
                    Some(Err(error)) => this.route.error = Some(error.to_string()),
                    None => this.route.error = Some(words::NO_SIGN_INS.to_owned()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn what_rows(&self, cx: &mut Context<'_, Self>) -> gpui::Div {
        v_flex()
            .gap_1()
            .children(self.what.iter().enumerate().map(|(index, what)| {
                let chosen = index == self.chosen;
                h_flex()
                    .id(SharedString::from(format!("copy-sign-in-what-{index}")))
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if chosen {
                        cx.theme().primary
                    } else {
                        cx.theme().border
                    })
                    .hover(|row| row.bg(Fill::Hover.color(cx)))
                    .child(div().w(gpui::px(16.)).children(
                        chosen.then(|| Icon::new(IconName::Check).text_color(cx.theme().primary)),
                    ))
                    .child(div().text_body().child(Self::what_name(what)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.chosen = index;
                        cx.notify();
                    }))
            }))
    }
}

impl Render for SignInView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let pick: targets::OnPick = Rc::new(move |id, cx| {
            let _gone = this.update(cx, |this, cx| {
                this.route.selected = Some(id);
                this.file_store = None;
                this.ask_store(cx);
                cx.notify();
            });
        });
        let chosen_note = self.what.get(self.chosen).map(Self::note_of);
        let warning = (self.file_store == Some(true))
            .then(|| self.target().map(|target| words::file_store(&target.name)))
            .flatten();
        let what_rows = self.what_rows(cx);
        let heading = |text: &'static str| {
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(text)
        };
        v_flex()
            .debug_selector(|| "environment-copy-sign-in".to_owned())
            .gap_4()
            .child(
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::sign_in_body(&self.route.from.name)),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(heading(words::WHAT))
                    .child(what_rows),
            )
            .children(chosen_note.map(|text| note(text, cx)))
            .child(
                v_flex()
                    .gap_2()
                    .child(heading(words::COPY_TO))
                    .child(targets::list(
                        "copy-sign-in-to",
                        &self.route.targets,
                        self.route.selected,
                        &pick,
                        cx,
                    )),
            )
            .children(warning.map(|text| {
                alert(
                    IconName::TriangleAlert,
                    ensemblr_ui::theme::hues(cx).attention,
                    text,
                    cx,
                )
            }))
            .children(self.route.error.as_ref().map(|error| {
                alert(
                    IconName::TriangleAlert,
                    ensemblr_ui::theme::hues(cx).failed,
                    error.clone(),
                    cx,
                )
            }))
            .when(
                self.route.busy && self.what.get(self.chosen) == Some(&What::Linear),
                |column| column.child(note(words::WAITING_BROWSER, cx)),
            )
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("copy-sign-in-cancel")
                            .dense()
                            .outline()
                            .label(words::CANCEL)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("copy-sign-in-ok")
                            .dense()
                            .primary()
                            .label(if self.route.busy {
                                words::COPYING
                            } else {
                                words::SIGN_IN_OK
                            })
                            .disabled(
                                self.route.busy
                                    || self.route.selected.is_none()
                                    || self.file_store.is_none(),
                            )
                            .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx))),
                    )
                    .children(dialog::footer_mark()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sign_in_is_named_and_explained_by_what_it_is() {
        let infisical = What::Infisical {
            account: ensemblr_core::integrations::InfisicalAccountId::from_uuid(
                uuid::Uuid::from_u128(1),
            ),
            label: "Acme".to_owned(),
        };
        assert_eq!(SignInView::what_name(&What::Gh), "GitHub");
        assert_eq!(SignInView::what_name(&infisical), "Infisical: Acme");
        assert!(SignInView::note_of(&What::Linear).contains("Tokens are never copied"));
        assert!(SignInView::note_of(&What::Gh).contains("never saved"));
    }
}
