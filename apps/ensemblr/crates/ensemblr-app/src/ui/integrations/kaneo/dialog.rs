//! Retained fields and asynchronous progress for connecting a Kaneo account.
use crate::state::app::AppState;
use crate::strings::integrations::kaneo as words;
use ensemblr_client::integrations::{KaneoAccountInfo, SecretValue};
use ensemblr_ui::parts::Dense as _;
use gpui::Styled as _;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Window,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{
    Disableable as _, WindowExt as _,
    button::Button,
    h_flex,
    input::{Input, InputState},
    v_flex,
};

/// Opens a connect form for `app`, optionally prefilled from `account`, in `window` and `cx`.
pub(crate) fn open(
    app: &Entity<AppState>,
    account: Option<&KaneoAccountInfo>,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| Connect::new(app.clone(), account, window, cx));
    let close = form.clone();
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Form,
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, _| {
            (
                words::CONNECT.into(),
                dialog
                    .on_close({
                        let close = close.clone();
                        move |_, _, cx| close.update(cx, Connect::cancel)
                    })
                    .child(form.clone()),
            )
        },
    );
}

/// Fields retain secrets only until submission; none are included in diagnostics.
pub(super) struct Connect {
    app: Entity<AppState>,
    address: Entity<InputState>,
    api: Entity<InputState>,
    key: Entity<InputState>,
    busy: bool,
    attempt: Option<ensemblr_core::integrations::SignInId>,
    failure: Option<SharedString>,
}

impl Connect {
    /// Creates fields from `account` for `app` using `window` and `cx`; returns the form.
    fn new(
        app: Entity<AppState>,
        account: Option<&KaneoAccountInfo>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            app,
            address: cx.new(|cx| {
                InputState::new(window, cx).default_value(
                    account
                        .as_ref()
                        .map_or("https://cloud.kaneo.app", |a| a.address.as_str()),
                )
            }),
            api: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(account.as_ref().map_or("", |a| a.api_address.as_str()))
            }),
            key: cx.new(|cx| InputState::new(window, cx).masked(true)),
            busy: false,
            attempt: None,
            failure: None,
        }
    }

    /// Submits fields through the daemon; `browser` chooses browser sign-in, `cx` publishes progress.
    fn submit(&mut self, browser: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.busy {
            return;
        }
        let address = self.address.read(cx).value().trim().to_owned();
        let api = self.api.read(cx).value().trim().to_owned();
        if !super::valid_addresses(&address, &api) {
            self.failure = Some(words::ADDRESS_INVALID.into());
            cx.notify();
            return;
        }
        let key = self.key.read(cx).value().to_string();
        if !browser && key.trim().is_empty() {
            self.failure = Some(words::KEY_REQUIRED.into());
            cx.notify();
            return;
        }
        self.key
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.busy = true;
        self.failure = None;
        let api = (!api.is_empty()).then_some(api);
        let this = cx.weak_entity();
        let started = crate::state::ask::ask(
            &self.app,
            move |client| async move {
                if browser {
                    client
                        .kaneo_sign_in(address, api)
                        .await
                        .map(Outcome::Browser)
                } else {
                    client
                        .kaneo_connect(address, api, SecretValue::new(key))
                        .await
                        .map(Outcome::Account)
                }
            },
            cx,
            move |answer, cx| {
                let _ = this.update(cx, |form, cx| form.answer(answer, cx));
            },
        );
        if !started {
            self.busy = false;
            self.failure = Some(words::UNREACHABLE.into());
        }
        cx.notify();
    }

    /// Cancels any pending browser attempt through `cx` when the dialog closes.
    fn cancel(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(attempt) = self.attempt.take() {
            crate::state::ask::ask(
                &self.app,
                move |client| async move { client.cancel_kaneo_sign_in(attempt).await },
                cx,
                |answer, _| {
                    if let Err(error) = answer {
                        tracing::warn!(%error, "could not cancel Kaneo sign-in");
                    }
                },
            );
        }
    }

    /// Applies `answer` from the daemon and publishes the resulting state through `cx`.
    fn answer(
        &mut self,
        answer: Result<Outcome, ensemblr_client::ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        match answer {
            Ok(Outcome::Account(account)) => {
                self.app
                    .update(cx, |app, cx| app.kaneo_connected(account, cx));
                self.attempt = None;
                self.busy = false;
                self.failure = Some(words::CONNECTED.into());
            }
            Ok(Outcome::Browser(start)) => {
                self.attempt = Some(start.attempt);
                cx.open_url(&start.url);
                let this = cx.weak_entity();
                crate::state::ask::ask(
                    &self.app,
                    move |client| async move {
                        client
                            .await_kaneo_sign_in(start.attempt)
                            .await
                            .map(Outcome::Account)
                    },
                    cx,
                    move |answer, cx| {
                        let _ = this.update(cx, |form, cx| form.answer(answer, cx));
                    },
                );
            }
            Err(error) => {
                self.busy = false;
                self.failure = Some(crate::state::ask::said(&error));
            }
        }
        cx.notify();
    }
}

/// An account result or browser handoff; neither is logged.
enum Outcome {
    Account(KaneoAccountInfo),
    Browser(ensemblr_client::integrations::SignIn),
}

impl Render for Connect {
    /// Renders the retained fields and actions in `window` with `cx`; returns the form element.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(words::ADDRESS)
            .child(Input::new(&self.address).disabled(self.busy))
            .child(ensemblr_ui::settings_parts::note(words::ADDRESS_HELP, cx))
            .child(words::API_ADDRESS)
            .child(Input::new(&self.api).disabled(self.busy))
            .child(words::KEY)
            .child(Input::new(&self.key).disabled(self.busy))
            .child(ensemblr_ui::settings_parts::note(words::KEY_HELP, cx))
            .children(self.failure.clone())
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("kaneo-key-submit")
                            .primary()
                            .dense()
                            .label(words::CONNECT_KEY)
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|form, _, window, cx| form.submit(false, window, cx)),
                            ),
                    )
                    .child(
                        Button::new("kaneo-browser-submit")
                            .outline()
                            .dense()
                            .label(words::BROWSER)
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|form, _, window, cx| form.submit(true, window, cx)),
                            ),
                    )
                    .child(
                        Button::new("kaneo-close")
                            .ghost()
                            .dense()
                            .label(crate::strings::copy::CANCEL)
                            .on_click(cx.listener(|form, _, window, cx| {
                                form.cancel(cx);
                                window.close_dialog(cx);
                            })),
                    ),
            )
    }
}

/// Opens the invalid-address scene for `app` in `window` and `cx`.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn invalid_fixture(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let form = cx.new(|cx| {
        let mut form = Connect::new(app.clone(), None, window, cx);
        form.failure = Some(words::ADDRESS_INVALID.into());
        form.address.update(cx, |input, cx| {
            input.set_value("http://kaneo.example", window, cx);
        });
        form
    });
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Form,
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, _| (words::CONNECT.into(), dialog.child(form.clone())),
    );
}

#[cfg(test)]
mod tests;
