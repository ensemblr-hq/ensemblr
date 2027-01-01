//! What [`AppState`] knows about the user's Harnesses, and the Setup screen
//! that helps set one up (ADR 0050, ADR 0199, ADR 0200): checking them
//! again, every few seconds while the screen shows or a fix runs, and
//! installing and signing in to them.

use concierge_client::{
    ClaudeStatus, FixAction, HarnessCheck, HarnessFix, HarnessStatus, InstallProgress, InstallWay,
    SetupCheck, SignInMethod, SignInProgress,
};
use concierge_core::Harness;
use ensemblr_lang::Msg;
use gpui::Context;

use super::AppState;
use crate::model::failure::SignIn;
use crate::model::fix::Fix;
use crate::model::harness::ready_among;
use crate::model::setup::{POLL, POLL_WHILE_RUNNING, Setup, setup};
use crate::state::now_ms;
use crate::words::{msg, tr};

/// Why a new Task is refused while the Setup screen shows.
pub(crate) const SETTING_UP: Msg = msg("app-concierge-isnt-set-up-yet-finish-on");

impl AppState {
    /// Asks the daemon again whether each Harness is installed and signed
    /// in, unless it is already being asked.
    pub(crate) fn check_setup(&mut self, cx: &mut Context<'_, Self>) {
        if self.checking.is_none() {
            self.recheck_setup(cx);
        }
    }

    /// Asks the daemon about the Harnesses now. A check still on its way is
    /// dropped: it went out on a connection that may be gone.
    pub(super) fn recheck_setup(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let checked = self.io.run(async move { client.check_setup().await });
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
                this.setup_checked(checked, cx);
            });
        }));
        cx.notify();
    }

    /// Takes in what the daemon said about the Harnesses, or why it couldn't be
    /// asked. A failed request keeps the last answer, so a dropped
    /// connection doesn't take the Setup screen away while the daemon
    /// restarts.
    pub(crate) fn setup_checked(
        &mut self,
        checked: Result<SetupCheck, String>,
        cx: &mut Context<'_, Self>,
    ) {
        match checked {
            Ok(check) => {
                let ready = ready_among(&check.claude, &check.harnesses);
                self.new_task_harness.set_ready(ready.clone());
                self.claude = Some(check.claude);
                self.harnesses = check.harnesses;
                self.claude_failure = None;
                self.note_signed_in(&ready);
                self.showed_setup |= self.setup().is_some();
            }
            Err(message) => {
                tracing::warn!(%message, "couldn't ask the daemon about the Harnesses");
                self.claude_failure = Some(message);
            }
        }
        self.poll_setup(cx);
        cx.notify();
    }

    /// Notes which of the sign-ins started here this check shows done: the
    /// Harness is among `ready`, and nothing is left to fix. One that failed is
    /// over too. While the Harness can't say, neither is known.
    fn note_signed_in(&mut self, ready: &[Harness]) {
        let asked: Vec<Harness> = self.asked_sign_ins.iter().copied().collect();
        for harness in asked {
            let fix = self.fix_for(harness);
            let is_done = fix.is_none() && ready.contains(&harness);
            if is_done {
                self.signed_in.insert(harness, now_ms());
            }
            if is_done || matches!(fix, Some(Fix::SignIn { .. })) {
                self.asked_sign_ins.remove(&harness);
            }
        }
    }

    /// Where the sign-in of `harness` stands for something that failed for want
    /// of one at `failed_at`, in milliseconds since the Unix epoch.
    pub(crate) fn sign_in_after(&self, harness: Harness, failed_at: u64) -> SignIn {
        let signs_in = matches!(
            self.fix_for(harness),
            Some(Fix::SignIn { .. } | Fix::SigningIn { .. })
        );
        if self.lacks(harness) {
            SignIn::Unavailable
        } else if signs_in {
            SignIn::Shown
        } else if self
            .signed_in
            .get(&harness)
            .is_some_and(|at| *at >= failed_at)
        {
            SignIn::Done
        } else {
            SignIn::Needed
        }
    }

    /// Starts asking about the Harnesses every [`POLL`] while the Setup screen
    /// shows in an open Main window, and stops once it doesn't. A tick
    /// that finds a check still on its way leaves it be.
    fn poll_setup(&mut self, cx: &mut Context<'_, Self>) {
        if (self.setup().is_none() && !self.fix_running()) || self.main_windows == 0 {
            self.polling_setup = None;
            return;
        }
        if self.polling_setup.is_some() {
            return;
        }
        self.polling_setup = Some(cx.spawn(async move |this, cx| {
            loop {
                let every = this
                    .read_with(cx, |this, _| {
                        if this.fix_running() {
                            POLL_WHILE_RUNNING
                        } else {
                            POLL
                        }
                    })
                    .unwrap_or(POLL);
                cx.background_executor().timer(every).await;
                let polled = this.update(cx, |this, cx| {
                    if this.setup().is_some() || this.fix_running() {
                        this.check_setup(cx);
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
                self.check_setup(cx);
            }
        } else {
            self.main_windows = self.main_windows.saturating_sub(1);
        }
        self.poll_setup(cx);
    }

    /// Checks the Harnesses again when the Main window comes back to the
    /// front, if the last check left something to fix or couldn't be made:
    /// the user may have installed one, signed in or updated it meanwhile.
    pub(crate) fn check_setup_on_return(&mut self, cx: &mut Context<'_, Self>) {
        let settled = self.claude_failure.is_none()
            && self
                .claude
                .as_ref()
                .is_some_and(|check| check.status == ClaudeStatus::Ready && !check.outdated)
            && self.harnesses.iter().all(|check| !check.restarting);
        if !settled {
            self.check_setup(cx);
        }
    }

    /// Has the daemon run `action` for `harness`, and checks again once it
    /// has started or stopped it. `failure` starts the notice if it
    /// refuses.
    fn fix_harness(
        &mut self,
        harness: Harness,
        action: FixAction,
        failure: &'static str,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.fixing.insert(harness) {
            return;
        }
        let signs_in = matches!(action, FixAction::SignIn { .. });
        self.request(
            failure,
            move |client| async move { client.fix_harness(HarnessFix { harness, action }).await },
            move |this, (), cx| {
                if signs_in {
                    this.asked_sign_ins.insert(harness);
                }
                this.recheck_setup(cx);
            },
            move |this| {
                this.fixing.remove(&harness);
            },
            cx,
        );
    }

    /// Runs the vendor's installer for `harness` the way `way` says.
    pub(crate) fn install_harness(
        &mut self,
        harness: Harness,
        way: InstallWay,
        cx: &mut Context<'_, Self>,
    ) {
        self.fix_harness(
            harness,
            FixAction::Install { way },
            tr("app-couldnt-start-installing"),
            cx,
        );
    }

    /// Stops the Install of `harness`, or forgets how it failed.
    pub(crate) fn stop_install(&mut self, harness: Harness, cx: &mut Context<'_, Self>) {
        self.fix_harness(
            harness,
            FixAction::StopInstall,
            tr("app-couldnt-stop-installing"),
            cx,
        );
    }

    /// Starts the sign-in of `harness`, which opens the browser or gets
    /// a code to type on its page.
    pub(crate) fn sign_in_harness(
        &mut self,
        harness: Harness,
        method: SignInMethod,
        cx: &mut Context<'_, Self>,
    ) {
        self.fix_harness(
            harness,
            FixAction::SignIn { method },
            tr("app-couldnt-start-signing-in"),
            cx,
        );
    }

    /// Stops the sign-in waiting for the browser, or forgets how it failed.
    pub(crate) fn stop_sign_in(&mut self, harness: Harness, cx: &mut Context<'_, Self>) {
        self.asked_sign_ins.remove(&harness);
        self.fix_harness(
            harness,
            FixAction::StopSignIn,
            tr("app-couldnt-cancel-signing-in"),
            cx,
        );
    }

    /// Opens or closes "Show details" for `harness`.
    pub(crate) fn toggle_details(&mut self, harness: Harness, cx: &mut Context<'_, Self>) {
        if !self.details_open.remove(&harness) {
            self.details_open.insert(harness);
        }
        cx.notify();
    }

    /// Whether "Show details" is open for `harness`.
    pub(crate) fn details_open(&self, harness: Harness) -> bool {
        self.details_open.contains(&harness)
    }

    /// Whether a request to run or stop a fix for `harness` is on its way.
    pub(crate) fn is_fixing(&self, harness: Harness) -> bool {
        self.fixing.contains(&harness)
    }

    /// Whether an Install or a Sign-in the daemon started runs, so its
    /// output and its end are asked for every few seconds.
    pub(crate) fn fix_running(&self) -> bool {
        let claude = self.claude.as_ref().is_some_and(|check| {
            matches!(check.fixes.install, Some(InstallProgress::Running { .. }))
                || matches!(check.sign_in, Some(SignInProgress::Waiting { .. }))
        });
        claude
            || self.harnesses.iter().any(|check| {
                matches!(check.fixes.install, Some(InstallProgress::Running { .. }))
                    || matches!(check.sign_in, Some(SignInProgress::Waiting { .. }))
            })
    }

    /// What `harness` offers to fix, for Settings' Diagnostics: the same
    /// fix its Setup card offers. `None` for Pi, and for a Harness that
    /// needs nothing.
    pub(crate) fn fix_for(&self, harness: Harness) -> Option<Fix> {
        crate::model::setup::fix_of(harness, self.claude.as_ref(), &self.harnesses)
    }

    /// Says why, and true, while the Setup screen shows: a Task started
    /// from a shortcut behind it couldn't run.
    pub(crate) fn refuse_while_setting_up(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let setting_up = self.setup().is_some();
        if setting_up {
            self.report(SETTING_UP.to_string(), cx);
        }
        setting_up
    }

    /// What the daemon last said about Codex, Pi and Muse Code: none before
    /// it has.
    pub(crate) fn harnesses(&self) -> &[HarnessCheck] {
        &self.harnesses
    }

    /// What the daemon last said about `claude`, once it has.
    #[cfg(test)]
    pub(crate) const fn claude(&self) -> Option<&concierge_client::ClaudeCheck> {
        self.claude.as_ref()
    }

    /// What the Setup screen shows, or `None` while the Main window shows
    /// the sidebar and the open Task.
    pub(crate) fn setup(&self) -> Option<Setup> {
        setup(&self.connection, self.claude.as_ref(), &self.harnesses)
    }

    /// Whether the daemon says Claude Code isn't on this Machine, so what
    /// only it can do, such as its own MCP servers as Connectors, is off.
    pub(crate) fn lacks_claude_code(&self) -> bool {
        self.lacks(Harness::ClaudeCode)
    }

    /// Whether the daemon says `harness` isn't on this Machine.
    fn lacks(&self, harness: Harness) -> bool {
        if harness == Harness::ClaudeCode {
            return self
                .claude
                .as_ref()
                .is_some_and(|check| check.status == ClaudeStatus::Missing && !check.restarting);
        }
        self.harnesses.iter().any(|check| {
            check.harness == harness && check.status == HarnessStatus::Missing && !check.restarting
        })
    }

    /// Whether the daemon is being asked about the Harnesses.
    pub(crate) const fn is_checking_setup(&self) -> bool {
        self.checking.is_some()
    }
}

#[cfg(test)]
mod tests;
