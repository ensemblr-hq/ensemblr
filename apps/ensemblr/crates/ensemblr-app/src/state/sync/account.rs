//! The Account sheet's state (phase 16 §3): its fields and its step. Signed
//! out it asks for a server and an address, then for the code the server
//! mailed, and an existing Account's Recovery key once the daemon says
//! it's needed (Concierge ADR 0070, ADR 0098); a new Account's Recovery key
//! shows once, until the user says they kept it. Signed in, the sheet shows
//! the Account from the overview, its Machines, and Sign out.

use ensemblr_client::{ClientError, Failure, SyncFailure};
use ensemblr_core::EmailAddress;
use gpui::{AnyWindowHandle, AppContext as _, Context, Entity, SharedString, Subscription, Window};
use gpui_component::WindowExt as _;
use gpui_component::input::InputState;

use super::{ask, said, toast};
use crate::state::app::AppState;
use crate::strings::sync as words;

/// Where signing in stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    /// The server and the address.
    Start,
    /// The code, and the Recovery key when `needs_key`.
    Code {
        /// The Account exists, so it takes its Recovery key.
        needs_key: bool,
    },
    /// A new Account's Recovery key, shown once.
    Key {
        /// It.
        recovery_key: String,
    },
    /// Signed in, deciding whether to sign out: the sheet's title and
    /// buttons become that question, so no second dialog stacks on it.
    SignOut {
        /// Changes haven't reached the server: signing out leaves them.
        anyway: bool,
    },
}

/// A field of the code step a refusal can be about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Code,
    RecoveryKey,
}

/// The field `error` is about, when it is one field's.
pub(crate) const fn fault_of(error: &ClientError) -> Option<Field> {
    match error {
        ClientError::Daemon(Failure::Sync(SyncFailure::InvalidCode | SyncFailure::CodeRefused)) => {
            Some(Field::Code)
        }
        ClientError::Daemon(Failure::Sync(SyncFailure::RecoveryKeyWrong)) => {
            Some(Field::RecoveryKey)
        }
        _ => None,
    }
}

/// The Account sheet.
pub(crate) struct AccountSheet {
    pub(crate) app: Entity<AppState>,
    pub(crate) step: Step,
    pub(crate) server: Entity<InputState>,
    pub(crate) email: Entity<InputState>,
    pub(crate) code: Entity<InputState>,
    pub(crate) recovery_key: Entity<InputState>,
    /// A request is under way: the buttons wait.
    pub(crate) busy: bool,
    /// Why the last request failed, beside its button.
    pub(crate) failure: Option<SharedString>,
    /// The field the last failure was about, when it was one field's:
    /// the failure shows under that field instead.
    pub(crate) fault: Option<Field>,
    /// The sheet's own focus, which keeps the keyboard in the dialog when a
    /// step's field goes, so Enter still reaches it.
    pub(crate) focus: gpui::FocusHandle,
    /// The window the sheet's dialog is in, closed once signed out.
    window: AnyWindowHandle,
    _app: Subscription,
}

impl AccountSheet {
    /// The sheet over `app`, at its first step.
    pub(crate) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let field = |placeholder: &'static str, window: &mut Window, cx: &mut Context<'_, Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let server = field(words::SERVER_PLACEHOLDER, window, cx);
        let email = field(words::EMAIL_PLACEHOLDER, window, cx);
        let code = field(words::CODE_PLACEHOLDER, window, cx);
        let recovery_key = field(words::RECOVERY_KEY_PLACEHOLDER, window, cx);
        Self {
            _app: cx.observe(&app, |_, _, cx| cx.notify()),
            app,
            step: Step::Start,
            server,
            email,
            code,
            recovery_key,
            busy: false,
            failure: None,
            fault: None,
            focus: cx.focus_handle(),
            window: window.window_handle(),
        }
    }

    /// The server and the address as typed, the address checked.
    fn where_to(&self, cx: &Context<'_, Self>) -> Result<(String, EmailAddress), SharedString> {
        let server = self.server.read(cx).value().trim().to_owned();
        let email = self.email.read(cx).value().trim().to_owned();
        if server.is_empty() {
            return Err(words::failure(&SyncFailure::InvalidServer { server }).into());
        }
        EmailAddress::parse(&email)
            .map(|email| (server, email))
            .map_err(|error| SharedString::from(error.to_string()))
    }

    /// Asks the server to mail a code: the code step once it did.
    pub(crate) fn send_code(&mut self, cx: &mut Context<'_, Self>) {
        let (server, email) = match self.where_to(cx) {
            Ok(to) => to,
            Err(why) => return self.settle(Err(why), cx),
        };
        let sheet = cx.entity().downgrade();
        self.begin(cx);
        let asked = ask(
            &self.app,
            move |client| async move { client.request_sign_in_code(server, email).await },
            cx,
            move |outcome, cx| {
                let _gone = sheet.update(cx, |sheet, cx| match outcome {
                    Ok(()) => sheet.settle(Ok(Step::Code { needs_key: false }), cx),
                    Err(error) => sheet.settle(Err(said(&error)), cx),
                });
            },
        );
        if !asked {
            self.settle(
                Err(words::failure(&SyncFailure::ServerUnreachable).into()),
                cx,
            );
        }
    }

    /// Signs in with the code, and the Recovery key when asked for: the
    /// new Account's Recovery key, or the signed-in sheet.
    pub(crate) fn sign_in(&mut self, cx: &mut Context<'_, Self>) {
        let (server, email) = match self.where_to(cx) {
            Ok(to) => to,
            Err(why) => return self.settle(Err(why), cx),
        };
        let code = self.code.read(cx).value().trim().to_owned();
        let needs_key = matches!(self.step, Step::Code { needs_key: true });
        let key = needs_key.then(|| self.recovery_key.read(cx).value().trim().to_owned());
        let sheet = cx.entity().downgrade();
        self.begin(cx);
        let asked = ask(
            &self.app,
            move |client| async move { client.sign_in(server, email, code, key).await },
            cx,
            move |outcome, cx| {
                let _gone = sheet.update(cx, |sheet, cx| match outcome {
                    Ok(signed) => match signed.recovery_key {
                        Some(recovery_key) => sheet.settle(Ok(Step::Key { recovery_key }), cx),
                        None => sheet.settle(Ok(Step::Start), cx),
                    },
                    Err(ClientError::Daemon(Failure::Sync(SyncFailure::RecoveryKeyNeeded))) => {
                        sheet.settle(Ok(Step::Code { needs_key: true }), cx);
                    }
                    Err(error) => {
                        sheet.settle(Err(said(&error)), cx);
                        sheet.fault = fault_of(&error);
                    }
                });
            },
        );
        if !asked {
            self.settle(
                Err(words::failure(&SyncFailure::ServerUnreachable).into()),
                cx,
            );
        }
    }

    /// Back to the server and the address.
    pub(crate) fn back(&mut self, cx: &mut Context<'_, Self>) {
        self.settle(Ok(Step::Start), cx);
    }

    /// Enter: the step's own button. Signed in, Enter does nothing; Sign
    /// out is never a default, nor leaving the recovery key.
    pub(crate) fn primary(&mut self, cx: &mut Context<'_, Self>) {
        if self.busy {
            return;
        }
        let signed_in = self
            .app
            .read(cx)
            .sync()
            .overview
            .as_ref()
            .is_some_and(|overview| overview.account.is_some());
        match self.step {
            Step::Start if !signed_in => self.send_code(cx),
            Step::Code { .. } => self.sign_in(cx),
            // Enter signs out only when nothing is lost by it.
            Step::SignOut { anyway } if !anyway && !self.last_machine(cx) => self.sign_out(cx),
            // The key shows once: only a click on "I've kept it" leaves it,
            // never a stray Enter.
            Step::Start | Step::SignOut { .. } | Step::Key { .. } => {}
        }
    }

    /// Whether this is the Account's last Machine of either app, so
    /// signing out deletes the Account.
    pub(crate) fn last_machine(&self, cx: &Context<'_, Self>) -> bool {
        self.app
            .read(cx)
            .sync()
            .overview
            .as_ref()
            .and_then(|overview| overview.account.as_ref())
            .is_some_and(|account| account.machines.len() <= 1)
    }

    /// Sign out…: the sheet asks, in place.
    pub(crate) fn ask_sign_out(&mut self, cx: &mut Context<'_, Self>) {
        self.settle(Ok(Step::SignOut { anyway: false }), cx);
    }

    /// Whether the sheet is asking about signing out.
    pub(crate) const fn signing_out(&self) -> bool {
        matches!(self.step, Step::SignOut { .. })
    }

    /// Cancel or Esc while asking: back to the Account.
    pub(crate) fn keep_signed_in(&mut self, cx: &mut Context<'_, Self>) {
        if self.busy {
            return;
        }
        self.settle(Ok(Step::Start), cx);
    }

    /// Signs out: the sheet closes, or asks again to sign out anyway when
    /// changes haven't gone up.
    pub(crate) fn sign_out(&mut self, cx: &mut Context<'_, Self>) {
        let Step::SignOut { anyway } = self.step else {
            return;
        };
        let sheet = cx.entity().downgrade();
        let handle = self.window;
        self.begin(cx);
        let asked = ask(
            &self.app,
            move |client| async move { client.sign_out(anyway).await },
            cx,
            move |outcome, cx| match outcome {
                Ok(deleted) => {
                    let done = if deleted {
                        words::ACCOUNT_DELETED
                    } else {
                        words::SIGNED_OUT
                    };
                    let _closed = handle.update(cx, |_, window, cx| window.close_dialog(cx));
                    toast(handle, done.into(), false, cx);
                }
                Err(error) => {
                    let _gone = sheet.update(cx, |sheet, cx| {
                        if let ClientError::Daemon(Failure::Sync(SyncFailure::UnsentChanges {
                            ..
                        })) = error
                        {
                            sheet.step = Step::SignOut { anyway: true };
                        }
                        sheet.settle(Err(said(&error)), cx);
                    });
                }
            },
        );
        if !asked {
            self.settle(
                Err(crate::strings::failures::of(&ClientError::Disconnected).into()),
                cx,
            );
        }
    }

    /// The Recovery key is on screen, shown once: Esc and the backdrop
    /// mustn't close the sheet before "I've kept it".
    pub(crate) const fn must_stay_open(&self) -> bool {
        matches!(self.step, Step::Key { .. })
    }

    /// The new Account's Recovery key is kept: it never shows again.
    pub(crate) fn kept_it(&mut self, cx: &mut Context<'_, Self>) {
        self.settle(Ok(Step::Start), cx);
    }

    fn begin(&mut self, cx: &mut Context<'_, Self>) {
        self.busy = true;
        self.failure = None;
        self.fault = None;
        cx.notify();
    }

    /// A request ended: at `step` when it moved on, else saying `why`.
    fn settle(&mut self, step: Result<Step, SharedString>, cx: &mut Context<'_, Self>) {
        self.busy = false;
        match step {
            Ok(step) => {
                self.step = step;
                self.failure = None;
                self.fault = None;
            }
            Err(why) => self.failure = Some(why),
        }
        cx.notify();
    }

    /// The sheet at `step`, its fields holding `fields` (server, address,
    /// code): the snapshots' way to show each step.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn showing(
        &mut self,
        step: Step,
        fields: [&str; 3],
        failure: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        for (field, text) in [&self.server, &self.email, &self.code]
            .into_iter()
            .zip(fields)
        {
            field.update(cx, |field, cx| field.set_value(text, window, cx));
        }
        self.step = step;
        self.failure = failure.map(SharedString::from);
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ClientError, Failure, SyncFailure};

    use super::{Field, fault_of};

    #[test]
    fn a_refused_code_or_key_is_that_fields_fault_and_the_rest_the_sheets() {
        let sync = |failure| ClientError::Daemon(Failure::Sync(failure));
        assert_eq!(fault_of(&sync(SyncFailure::CodeRefused)), Some(Field::Code));
        assert_eq!(fault_of(&sync(SyncFailure::InvalidCode)), Some(Field::Code));
        assert_eq!(
            fault_of(&sync(SyncFailure::RecoveryKeyWrong)),
            Some(Field::RecoveryKey)
        );
        assert_eq!(fault_of(&sync(SyncFailure::ServerUnreachable)), None);
        assert_eq!(fault_of(&ClientError::Disconnected), None);
    }
}
