//! Retained fields and asynchronous progress for connecting a Kaneo account.
use crate::state::app::AppState;
use crate::strings::integrations::kaneo as words;
use ensemblr_client::integrations::{KaneoAccountInfo, SecretValue};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{alert, note};
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Window,
};
use gpui::{Focusable as _, Styled as _};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, IconName, WindowExt as _,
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
    show(&form, window, cx);
}

/// Installs `form` in the standard dialog, with Enter submission and initial focus.
fn show(form: &Entity<Connect>, window: &mut Window, cx: &mut App) {
    let shown = form.clone();
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Form,
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, _| {
            let submit = shown.clone();
            let close = shown.clone();
            (
                words::CONNECT.into(),
                dialog
                    .on_ok(move |_, window, cx| {
                        submit.update(cx, |form, cx| form.submit(false, window, cx));
                        false
                    })
                    .on_close(move |_, _, cx| close.update(cx, Connect::cancel))
                    .child(shown.clone()),
            )
        },
    );
    let focus = form.read(cx).address.clone();
    window.defer(cx, move |window, cx| {
        focus.read(cx).focus_handle(cx).focus(window, cx);
    });
}

/// The field whose input was refused; the message stays beside that field.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Address,
    Api,
    Key,
}

/// Fields retain secrets only until submission; none are included in diagnostics.
pub(super) struct Connect {
    app: Entity<AppState>,
    address: Entity<InputState>,
    api: Entity<InputState>,
    key: Entity<InputState>,
    busy: bool,
    refused: Option<Field>,
    window: gpui::AnyWindowHandle,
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
            refused: None,
            window: window.window_handle(),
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
        let field = if !super::valid_address(&address) {
            Some(Field::Address)
        } else if !super::valid_addresses(&address, &api) {
            Some(Field::Api)
        } else {
            None
        };
        if let Some(field) = field {
            self.refuse(field, window, cx);
            return;
        }
        let key = self.key.read(cx).value().to_string();
        if !browser && key.trim().is_empty() {
            self.refuse(Field::Key, window, cx);
            return;
        }
        self.refused = None;
        self.key
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.busy = true;
        self.failure = None;
        self.app.update(cx, AppState::forget_kaneo_notice);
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

    /// Marks `field` invalid and focuses it in `window`; `cx` publishes the local refusal.
    fn refuse(&mut self, field: Field, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.refused = Some(field);
        self.failure = None;
        let input = match field {
            Field::Address => &self.address,
            Field::Api => &self.api,
            Field::Key => &self.key,
        };
        input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Returns the field-local refusal for `field` in `cx`, when this field was refused.
    fn why(&self, field: Field, cx: &App) -> Option<gpui::AnyElement> {
        (self.refused == Some(field)).then(|| {
            crate::ui::field_fault::message(
                if field == Field::Key {
                    words::KEY_REQUIRED
                } else {
                    words::ADDRESS_INVALID
                },
                cx,
            )
        })
    }

    /// Cancels any pending browser attempt through `cx` when the dialog closes.
    fn cancel(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(attempt) = self.attempt.take() {
            crate::state::ask::ask(
                &self.app,
                move |client| async move { client.cancel_kaneo_sign_in(attempt).await },
                cx,
                |answer, _| {
                    if let Err(error) = answer
                        && !matches!(&error, ensemblr_client::ClientError::Daemon(
                            ensemblr_client::Failure::Integrations(
                                ensemblr_client::integrations::IntegrationsFailure::UnknownSignIn { .. }
                            )
                        ))
                    {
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
                self.busy = true;
                self.failure = None;
                let window = self.window;
                cx.defer(move |cx| {
                    let _closed = window.update(cx, |_, window, cx| window.close_dialog(cx));
                });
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
                self.attempt = None;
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
        let field =
            |label: ensemblr_lang::Msg, id: &'static str, state: &Entity<InputState>, at: Field| {
                let input = crate::ui::field_fault::field(
                    Input::new(state).id(id).disabled(self.busy),
                    self.refused == Some(at),
                    cx,
                );
                crate::ui::field_fault::labelled(label.get(), input, cx).children(self.why(at, cx))
            };
        let address = field(
            words::ADDRESS,
            "kaneo-address",
            &self.address,
            Field::Address,
        )
        .child(note(words::ADDRESS_HELP, cx));
        let api = field(
            words::API_ADDRESS,
            "kaneo-api-address",
            &self.api,
            Field::Api,
        );
        let key = field(words::KEY, "kaneo-api-key", &self.key, Field::Key)
            .child(note(words::KEY_HELP, cx));
        let failure = self
            .failure
            .clone()
            .map(|failure| alert(IconName::CircleX, cx.theme().danger, failure, cx));
        v_flex()
            .gap_4()
            .child(address)
            .child(api)
            .child(key)
            .children(failure)
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("kaneo-close")
                            .outline()
                            .dense()
                            .label(crate::strings::copy::CANCEL)
                            .on_click(cx.listener(|form, _, window, cx| {
                                form.cancel(cx);
                                window.close_dialog(cx);
                            })),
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
                        Button::new("kaneo-key-submit")
                            .primary()
                            .dense()
                            .label(words::CONNECT_KEY)
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|form, _, window, cx| form.submit(false, window, cx)),
                            ),
                    )
                    .children(ensemblr_ui::dialog::footer_mark()),
            )
    }
}

/// Opens the invalid-address scene for `app` in `window` and `cx`.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn invalid_fixture(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let form = cx.new(|cx| {
        let mut form = Connect::new(app.clone(), None, window, cx);
        form.refused = Some(Field::Address);
        form.address.update(cx, |input, cx| {
            input.set_value("http://kaneo.example", window, cx);
        });
        form
    });
    show(&form, window, cx);
}

#[cfg(test)]
mod tests;
