//! What [`AppState`] knows about the user's `claude`, and the Setup screen
//! that helps install it and sign in to it (ADR 0050): checking it again,
//! every few seconds while the screen shows, and signing in.

use concierge_client::{ClaudeCheck, ClaudeStatus, SignInMethod};
use gpui::Context;

use super::AppState;
use crate::model::setup::{POLL, Setup, setup};

/// Why a new Task is refused while the Setup screen shows.
pub(crate) const SETTING_UP: &str =
    "Claude Code isn't set up yet. Finish on the setup screen first.";

impl AppState {
    /// Asks the daemon again whether `claude` is installed and signed in,
    /// unless it is already being asked.
    pub(crate) fn check_claude(&mut self, cx: &mut Context<'_, Self>) {
        if self.checking.is_none() {
            self.recheck_claude(cx);
        }
    }

    /// Asks the daemon about `claude` now. A check still on its way is
    /// dropped: it went out on a connection that may be gone.
    pub(super) fn recheck_claude(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let checked = self.io.run(async move { client.check_claude().await });
        self.checking = Some(cx.spawn(async move |this, cx| {
            let checked = match checked.await {
                Some(Ok(check)) => Ok(check),
                Some(Err(error)) => Err(error.to_string()),
                // The runtime is shutting down with the app.
                None => return,
            };
            // The state is gone when the app is quitting.
            let _gone = this.update(cx, |this, cx| {
                this.checking = None;
                this.claude_checked(checked, cx);
            });
        }));
        cx.notify();
    }

    /// Takes in what the daemon said about `claude`, or why it couldn't be
    /// asked. A failed request keeps the last answer, so a dropped
    /// connection doesn't take the Setup screen away while the daemon
    /// restarts.
    pub(crate) fn claude_checked(
        &mut self,
        checked: Result<ClaudeCheck, String>,
        cx: &mut Context<'_, Self>,
    ) {
        match checked {
            Ok(check) => {
                self.claude = Some(check);
                self.claude_failure = None;
            }
            Err(message) => {
                tracing::warn!(%message, "couldn't ask the daemon about claude");
                self.claude_failure = Some(message);
            }
        }
        self.poll_claude(cx);
        cx.notify();
    }

    /// Starts asking about `claude` every [`POLL`] while the Setup screen
    /// shows in an open Main window, and stops once it doesn't. A tick
    /// that finds a check still on its way leaves it be.
    fn poll_claude(&mut self, cx: &mut Context<'_, Self>) {
        if self.setup().is_none() || self.main_windows == 0 {
            self.polling_claude = None;
            return;
        }
        if self.polling_claude.is_some() {
            return;
        }
        self.polling_claude = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let polled = this.update(cx, |this, cx| {
                    if this.setup().is_some() {
                        this.check_claude(cx);
                    }
                });
                if polled.is_err() {
                    return;
                }
            }
        }));
    }

    /// Notes that a Main window opened, or closed. The Setup screen shows
    /// in one: it checks again when one opens, and polls only while one is
    /// open, since nobody would see it otherwise.
    pub(crate) fn note_main_window(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if open {
            self.main_windows += 1;
            if self.setup().is_some() {
                self.check_claude(cx);
            }
        } else {
            self.main_windows = self.main_windows.saturating_sub(1);
        }
        self.poll_claude(cx);
    }

    /// Checks `claude` again when the Main window comes back to the front,
    /// if the last check left something to fix or couldn't be made: the
    /// user may have installed it, signed in or updated it meanwhile.
    pub(crate) fn check_claude_on_return(&mut self, cx: &mut Context<'_, Self>) {
        let settled = self.claude_failure.is_none()
            && self
                .claude
                .as_ref()
                .is_some_and(|check| check.status == ClaudeStatus::Ready && !check.outdated);
        if !settled {
            self.check_claude(cx);
        }
    }

    /// Starts `claude auth login` for `method`, which opens the browser,
    /// and checks again once the daemon has started it.
    pub(crate) fn sign_in_claude(&mut self, method: SignInMethod, cx: &mut Context<'_, Self>) {
        if self.signing_in {
            return;
        }
        self.signing_in = true;
        self.request(
            "Couldn't start signing in",
            move |client| async move { client.sign_in_claude(method).await },
            |this, (), cx| this.recheck_claude(cx),
            |this| this.signing_in = false,
            cx,
        );
    }

    /// Stops the sign-in waiting for the browser, and checks again.
    pub(crate) fn cancel_sign_in(&mut self, cx: &mut Context<'_, Self>) {
        self.request(
            "Couldn't cancel signing in",
            |client| async move { client.cancel_sign_in().await },
            |this, (), cx| this.recheck_claude(cx),
            |_| {},
            cx,
        );
    }

    /// Says why, and true, while the Setup screen shows: a Task started
    /// from a shortcut behind it couldn't run.
    pub(crate) fn refuse_while_setting_up(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let setting_up = self.setup().is_some();
        if setting_up {
            self.report(SETTING_UP.to_owned(), cx);
        }
        setting_up
    }

    /// What the daemon last said about `claude`, once it has.
    #[cfg(test)]
    pub(crate) const fn claude(&self) -> Option<&ClaudeCheck> {
        self.claude.as_ref()
    }

    /// What the Setup screen shows, or `None` while the Main window shows
    /// the sidebar and the open Task.
    pub(crate) fn setup(&self) -> Option<Setup> {
        setup(&self.connection, self.claude.as_ref())
    }

    /// Whether the daemon is being asked about `claude`.
    pub(crate) const fn is_checking_claude(&self) -> bool {
        self.checking.is_some()
    }

    /// Whether a sign-in request is on its way to the daemon.
    pub(crate) const fn is_signing_in(&self) -> bool {
        self.signing_in
    }
}

#[cfg(test)]
mod tests;
