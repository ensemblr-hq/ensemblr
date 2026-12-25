//! Retained fields and asynchronous progress for connecting a Kaneo account.
use crate::state::app::AppState;
use crate::strings::integrations::kaneo as words;
use ensemblr_client::integrations::{KaneoAccountInfo, SecretValue};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::note;
use gpui::base::actions::Confirm;
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Task, Window,
};
use gpui_component::{
    Disableable as _,
    button::Button,
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use tokio::sync::oneshot;

/// Opens a connect form for `app`, optionally prefilled from `account`, in `window` and `cx`.
pub(crate) fn open(
    app: &Entity<AppState>,
    account: Option<&KaneoAccountInfo>,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| Connect::new(app.clone(), account, window, cx));
    dialog::open_view(Size::Medium, &form, window, cx);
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
    refused: Option<Field>,
    /// The next press signs in through the browser.
    browser: bool,
    attempt: Option<ensemblr_core::integrations::SignInId>,
    /// Takes the answer of the press under way.
    answered: Option<oneshot::Sender<Result<bool, SharedString>>>,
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
            refused: None,
            browser: false,
            attempt: None,
            answered: None,
        }
    }

    /// Has the next press sign in through the browser, and presses, unless
    /// one is under way.
    fn sign_in(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !dialog::working(cx.entity_id()) {
            self.browser = true;
            dialog::submit(window, cx);
        }
    }

    /// Marks `field` invalid and focuses it in `window`; `cx` publishes the local refusal.
    fn refuse(&mut self, field: Field, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.refused = Some(field);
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

    /// Applies `answer` from the daemon, and answers the press under way once
    /// the account is in or refused.
    fn answer(
        &mut self,
        answer: Result<Outcome, ensemblr_client::ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        let done = match answer {
            Ok(Outcome::Account(account)) => {
                self.app
                    .update(cx, |app, cx| app.kaneo_connected(account, cx));
                self.attempt = None;
                Ok(true)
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
                return;
            }
            Err(error) => {
                self.attempt = None;
                Err(crate::state::ask::said(&error))
            }
        };
        if let Some(answered) = self.answered.take() {
            let _gone = answered.send(done);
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
    /// Renders the fields and the way in through the browser in `window` with
    /// `cx`; returns the form element.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let working = dialog::working(cx.entity_id());
        let field =
            |label: ensemblr_lang::Msg, id: &'static str, state: &Entity<InputState>, at: Field| {
                let input = crate::ui::field_fault::field(
                    Input::new(state).id(id).disabled(working),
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
        v_flex()
            .gap_4()
            .child(address)
            .child(api)
            .child(key)
            .child(
                h_flex().w_full().justify_end().child(
                    Button::new("kaneo-browser-submit")
                        .outline()
                        .dense()
                        .label(words::BROWSER)
                        .disabled(working)
                        .on_click(cx.listener(|form, _, window, cx| form.sign_in(window, cx)))
                        // Enter on it signs in through the browser too, not
                        // with the key.
                        .on_action(cx.listener(|form, _: &Confirm, window, cx| {
                            form.sign_in(window, cx);
                        })),
                ),
            )
    }
}

impl Dialog for Connect {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::CONNECT.into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::CONNECT_KEY.into())
    }

    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.address.focus_handle(cx))
    }

    fn dismissed(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel(cx);
    }

    /// Submits the fields through the daemon: with the key, or through the
    /// browser when its button asked. Refused fields keep the dialog.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let browser = std::mem::take(&mut self.browser);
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
            return Task::ready(Ok(false));
        }
        let key = self.key.read(cx).value().to_string();
        if !browser && key.trim().is_empty() {
            self.refuse(Field::Key, window, cx);
            return Task::ready(Ok(false));
        }
        self.refused = None;
        self.key
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.app.update(cx, AppState::forget_kaneo_notice);
        let api = (!api.is_empty()).then_some(api);
        let (answered, answer) = oneshot::channel();
        self.answered = Some(answered);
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
        cx.notify();
        if !started {
            return Task::ready(Err(words::UNREACHABLE.into()));
        }
        cx.spawn(async move |_, _| answer.await.unwrap_or(Ok(false)))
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
    dialog::open_view(Size::Medium, &form, window, cx);
}

#[cfg(test)]
mod tests;
