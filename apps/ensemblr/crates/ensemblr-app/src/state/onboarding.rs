//! The first-run wizard in the app (phase 15, Builder C): [`Onboarding`]
//! shows it at the start while `app.onboarding.completedAt` is unset, keeps
//! its step and the start picked on Welcome, sends `FinishOnboarding` on
//! Ready or Skip for now, and opens it again, undoing nothing, from Settings
//! and Help.

use ensemblr_client::settings::ConfigSnapshot;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::setup::SetupReport;
use gpui::{Context, Entity, Subscription};

use crate::model::View;
use crate::model::onboarding::{Start, Step, Wizard};
use crate::state::app::AppState;
use crate::state::config::ConfigModel;
use crate::state::setup::Setup;

/// The wizard's state.
#[derive(Debug)]
pub(crate) struct Onboarding {
    app: Entity<AppState>,
    config: Entity<ConfigModel>,
    setup: Entity<Setup>,
    wizard: Wizard,
    report: SetupReport,
    /// What the start's look at `completedAt` found: whether an earlier run
    /// finished the wizard. `None` until it looked; on its own the wizard
    /// shows once a run at most.
    finished_before: Option<bool>,
    /// The wizard showed in this run, on its own or from Settings and Help.
    shown: bool,
    _subscriptions: Vec<Subscription>,
}

impl Onboarding {
    /// The app, for optional integration steps' actions.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// Follows `config` and `setup`, and shows the wizard through `app`.
    pub(crate) fn new(
        app: Entity<AppState>,
        config: Entity<ConfigModel>,
        setup: Entity<Setup>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.observe(&app, |this, _, cx| {
                this.look(cx);
                cx.notify();
            }),
            cx.observe(&config, |this, _, cx| this.look(cx)),
            cx.observe(&setup, |this, setup, cx| {
                if let Some(report) = setup.read(cx).report().cloned() {
                    this.set_report(report, cx);
                }
            }),
        ];
        Self {
            app,
            config,
            setup,
            wizard: Wizard::default(),
            report: SetupReport::default(),
            finished_before: None,
            shown: false,
            _subscriptions: subscriptions,
        }
    }

    /// Where the wizard is.
    pub(crate) const fn wizard(&self) -> &Wizard {
        &self.wizard
    }

    /// Whether an earlier run of the app finished the wizard and this one
    /// hasn't shown it. False until the start has looked, and from the moment
    /// the wizard shows until the app quits.
    pub(crate) fn done_before_this_run(&self) -> bool {
        self.finished_before == Some(true) && !self.shown
    }

    /// The setup checks the steps' gates read.
    pub(crate) const fn report(&self) -> &SetupReport {
        &self.report
    }

    /// Takes `report` as the setup checks now: B's `Setup` feeds it, and
    /// fixtures.
    pub(crate) fn set_report(&mut self, report: SetupReport, cx: &mut Context<'_, Self>) {
        self.report = report;
        cx.notify();
    }

    /// Opens setup once `cx` observes the local Settings, unless another view
    /// covers the window.
    fn look(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        if self.finished_before.is_some() || app.client().is_none() || app.view().covers_window() {
            return;
        }
        if let Some(snapshot) = self.config.read(cx).snapshot() {
            let unset = completed_at_unset(snapshot);
            self.show_if_unset(unset, cx);
        }
    }

    /// Records the first setup decision and opens the wizard if `unset`.
    fn show_if_unset(&mut self, unset: bool, cx: &mut Context<'_, Self>) {
        if self.finished_before.is_none() {
            self.finished_before = Some(!unset);
            cx.notify();
            if unset {
                self.show(false, cx);
            }
        }
    }

    /// Shows the wizard from its first step, with the checks run again.
    fn show(&mut self, rerun: bool, cx: &mut Context<'_, Self>) {
        self.shown = true;
        self.wizard = Wizard::new(rerun);
        self.setup.update(cx, |setup, cx| setup.recheck(None, cx));
        self.app
            .update(cx, |app, cx| app.show(View::Onboarding, cx));
        self.sync_git_poll(cx);
        cx.notify();
    }

    /// Tells the checks whether the forge step shows, which is what makes
    /// git's check run again by itself.
    fn sync_git_poll(&self, cx: &mut Context<'_, Self>) {
        let on = self.wizard.step == Step::Forge;
        self.setup
            .update(cx, |setup, cx| setup.set_wizard_on_forge(on, cx));
    }

    /// Shows the wizard as the start does, for the tests that have no
    /// daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn first_run(&mut self, cx: &mut Context<'_, Self>) {
        self.show(false, cx);
    }

    /// Shows the wizard again, from Settings and Help; it undoes nothing.
    pub(crate) fn rerun(&mut self, cx: &mut Context<'_, Self>) {
        self.show(true, cx);
    }

    /// Opens `forge`'s quiet rows on the forge step.
    pub(crate) fn open_forge(
        &mut self,
        forge: ensemblr_core::forge::Forge,
        cx: &mut Context<'_, Self>,
    ) {
        self.wizard.open_forge(forge);
        cx.notify();
    }

    /// Picks how to start, on Welcome; `None` decides later. Tells `cx`.
    pub(crate) fn pick(&mut self, start: Option<Start>, cx: &mut Context<'_, Self>) {
        self.wizard.start = start;
        cx.notify();
    }

    /// Continue.
    pub(crate) fn proceed(&mut self, cx: &mut Context<'_, Self>) {
        self.wizard.proceed(&self.report);
        self.sync_git_poll(cx);
        cx.notify();
    }

    /// Do this later.
    pub(crate) fn defer(&mut self, cx: &mut Context<'_, Self>) {
        self.moved(Wizard::defer, cx);
    }

    /// Back.
    pub(crate) fn back(&mut self, cx: &mut Context<'_, Self>) {
        self.moved(Wizard::back, cx);
    }

    /// Moves the wizard with `go`; the git poll follows the step it lands on.
    fn moved(&mut self, go: impl FnOnce(&mut Wizard), cx: &mut Context<'_, Self>) {
        go(&mut self.wizard);
        self.sync_git_poll(cx);
        cx.notify();
    }

    /// Leaves the wizard, marked done: Skip for now, Ready's buttons. A rerun
    /// sends nothing, so `completedAt` stays as it was. Answers the start
    /// to perform, when `perform`.
    pub(crate) fn finish(&mut self, perform: bool, cx: &mut Context<'_, Self>) -> Option<Start> {
        if !self.wizard.rerun {
            self.config.update(cx, ConfigModel::finish_onboarding);
        }
        let start = self.wizard.start.filter(|_| perform);
        if self.app.read(cx).view() == View::Onboarding {
            self.app.update(cx, AppState::back);
        }
        self.sync_git_poll(cx);
        cx.notify();
        start
    }
}

/// Whether the daemon's Settings `snapshot` has no onboarding completion time.
fn completed_at_unset(snapshot: &ConfigSnapshot) -> bool {
    snapshot
        .values
        .iter()
        .find(|resolved| resolved.id == SettingId::OnboardingCompletedAt)
        .is_none_or(|resolved| resolved.value.is_null())
}
