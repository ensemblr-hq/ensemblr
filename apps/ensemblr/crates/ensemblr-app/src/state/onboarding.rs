//! The first-run wizard in the app (phase 15, Builder C): [`Onboarding`]
//! shows it at the start while `app.onboarding.completedAt` is unset, keeps
//! its step and the start picked on Welcome, sends `FinishOnboarding` on
//! Ready or Skip setup, and opens it again, undoing nothing, from Settings
//! and Help.

use ensemblr_core::config::spec::SettingId;
use ensemblr_core::setup::SetupReport;
use gpui::{Context, Entity, Subscription};

use crate::model::View;
use crate::model::onboarding::{Start, Wizard};
use crate::state::app::AppState;
use crate::state::config::ConfigModel;
use crate::state::setup::Setup;

/// The wizard's state.
#[derive(Debug)]
pub(crate) struct Onboarding {
    app: Entity<AppState>,
    config: Entity<ConfigModel>,
    wizard: Wizard,
    report: SetupReport,
    /// The start's look at `completedAt` happened: on its own the wizard
    /// shows once a run at most.
    looked: bool,
    /// The start Ready performed, if it did one.
    performed: Option<Start>,
    _subscriptions: Vec<Subscription>,
}

/// The setup report B's [`Setup`] holds.
// shortcut: B's Setup has no accessor in this tree; at the merge this becomes setup.report().cloned(), when B lands.
const fn report_of(setup: &Setup) -> Option<SetupReport> {
    let _ = setup;
    None
}

impl Onboarding {
    /// Follows `config` and `setup`, and shows the wizard through `app`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the contract's signature takes every entity by value; setup is only followed"
    )]
    pub(crate) fn new(
        app: Entity<AppState>,
        config: Entity<ConfigModel>,
        setup: Entity<Setup>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.observe(&config, |this, _, cx| this.look(cx)),
            cx.observe(&setup, |this, setup, cx| {
                if let Some(report) = report_of(setup.read(cx)) {
                    this.set_report(report, cx);
                }
            }),
        ];
        Self {
            app,
            config,
            wizard: Wizard::default(),
            report: SetupReport::default(),
            looked: false,
            performed: None,
            _subscriptions: subscriptions,
        }
    }

    /// Where the wizard is.
    pub(crate) const fn wizard(&self) -> &Wizard {
        &self.wizard
    }

    /// The setup checks the steps' gates read.
    pub(crate) const fn report(&self) -> &SetupReport {
        &self.report
    }

    /// What Ready performed, for the tests.
    #[cfg(test)]
    pub(crate) const fn performed(&self) -> Option<Start> {
        self.performed
    }

    /// Takes `report` as the setup checks now: B's `Setup` feeds it, and
    /// fixtures.
    pub(crate) fn set_report(&mut self, report: SetupReport, cx: &mut Context<'_, Self>) {
        self.report = report;
        cx.notify();
    }

    /// At the start, once the daemon has said: shows the wizard while
    /// `completedAt` is unset. Fixtures, which have no client, never see it
    /// on their own.
    fn look(&mut self, cx: &mut Context<'_, Self>) {
        if self.looked || self.app.read(cx).client().is_none() {
            return;
        }
        let Some(snapshot) = self.config.read(cx).snapshot() else {
            return;
        };
        self.looked = true;
        let unset = snapshot
            .values
            .iter()
            .find(|resolved| resolved.id == SettingId::OnboardingCompletedAt)
            .is_none_or(|resolved| resolved.value.is_null());
        if unset {
            self.show(false, cx);
        }
    }

    /// Shows the wizard from its first step.
    fn show(&mut self, rerun: bool, cx: &mut Context<'_, Self>) {
        self.wizard = Wizard::new(rerun);
        self.performed = None;
        self.app
            .update(cx, |app, cx| app.show(View::Onboarding, cx));
        cx.notify();
    }

    /// Shows the wizard as the start does, for the tests that have no
    /// daemon.
    #[cfg(test)]
    pub(crate) fn first_run(&mut self, cx: &mut Context<'_, Self>) {
        self.show(false, cx);
    }

    /// Shows the wizard again, from Settings and Help; it undoes nothing.
    pub(crate) fn rerun(&mut self, cx: &mut Context<'_, Self>) {
        self.show(true, cx);
    }

    /// Picks how to start, on Welcome; `None` decides later.
    pub(crate) fn pick(&mut self, start: Option<Start>, cx: &mut Context<'_, Self>) {
        self.wizard.pick(start);
        cx.notify();
    }

    /// Continue.
    pub(crate) fn proceed(&mut self, cx: &mut Context<'_, Self>) {
        self.wizard.proceed(&self.report);
        cx.notify();
    }

    /// Do this later.
    pub(crate) fn defer(&mut self, cx: &mut Context<'_, Self>) {
        self.wizard.defer();
        cx.notify();
    }

    /// Back.
    pub(crate) fn back(&mut self, cx: &mut Context<'_, Self>) {
        self.wizard.back();
        cx.notify();
    }

    /// Leaves the wizard, marked done: Skip setup, Ready's buttons. A rerun
    /// sends nothing, so `completedAt` stays as it was. Answers the start
    /// to perform, when `perform`.
    pub(crate) fn finish(&mut self, perform: bool, cx: &mut Context<'_, Self>) -> Option<Start> {
        if !self.wizard.rerun {
            self.config.update(cx, ConfigModel::finish_onboarding);
        }
        let start = self.wizard.start.filter(|_| perform);
        self.performed = start;
        if self.app.read(cx).view() == View::Onboarding {
            self.app.update(cx, AppState::back);
        }
        cx.notify();
        start
    }
}
