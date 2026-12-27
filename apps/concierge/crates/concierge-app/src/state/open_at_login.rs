//! [`OpenAtLoginModel`]: whether the app opens at login, for Settings'
//! General pane (ADR 0081). It reads the system's list each time the pane
//! is shown, since the user may have changed it in System Settings or
//! their desktop meanwhile, and changes it on the background executor.

use std::sync::Arc;

use gpui::{AppContext as _, Context};

use crate::model::open_at_login::{OpenAtLogin, switched};
use crate::open_at_login::LoginItems;
use crate::words::tr_with;

/// Whether the app opens at login, as the system last said.
pub(crate) struct OpenAtLoginModel {
    items: Arc<dyn LoginItems>,
    /// What the system said, or the switch's new position while a change is
    /// on its way. `None` until the first read answers.
    shown: Option<OpenAtLogin>,
    /// A change is on its way.
    changing: bool,
    /// Why the last read or change failed, as the pane says it.
    problem: Option<String>,
    /// Counts reads and changes, so an answer a later one overtook is
    /// dropped.
    asked: u64,
}

impl OpenAtLoginModel {
    /// Reads `items` at once.
    pub(crate) fn new(items: Arc<dyn LoginItems>, cx: &mut Context<'_, Self>) -> Self {
        let mut model = Self {
            items,
            shown: None,
            changing: false,
            problem: None,
            asked: 0,
        };
        model.load(cx);
        model
    }

    pub(crate) const fn shown(&self) -> Option<OpenAtLogin> {
        self.shown
    }

    pub(crate) const fn changing(&self) -> bool {
        self.changing
    }

    pub(crate) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Reads the system's list again, forgetting what failed before. A change
    /// on its way answers with the list itself, so it isn't read past it: a
    /// read would overtake the change and drop its refusal.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.problem = None;
        if !self.changing {
            self.read(cx);
        }
    }

    fn read(&mut self, cx: &mut Context<'_, Self>) {
        let items = Arc::clone(&self.items);
        self.ask(cx, move || items.read());
    }

    /// Turns opening at login on or off. The switch moves at once; a
    /// refusal moves it back to what the system says and shows why.
    pub(crate) fn set(&mut self, on: bool, cx: &mut Context<'_, Self>) {
        let Some(shown) = self.shown.filter(|shown| shown.switchable()) else {
            return;
        };
        self.shown = Some(switched(shown, on));
        self.changing = true;
        self.problem = None;
        let items = Arc::clone(&self.items);
        self.ask(cx, move || items.set(on));
    }

    /// Runs `call` on the background executor and shows its answer, unless
    /// a later call overtook it.
    fn ask(
        &mut self,
        cx: &mut Context<'_, Self>,
        call: impl FnOnce() -> Result<OpenAtLogin, String> + Send + 'static,
    ) {
        self.asked += 1;
        let asked = self.asked;
        cx.notify();
        let answer = cx.background_spawn(async move { call() });
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _gone = this.update(cx, |this, cx| this.answered(asked, answer, cx));
        })
        .detach();
    }

    fn answered(
        &mut self,
        asked: u64,
        answer: Result<OpenAtLogin, String>,
        cx: &mut Context<'_, Self>,
    ) {
        if asked != self.asked {
            return;
        }
        let changed = std::mem::take(&mut self.changing);
        match answer {
            Ok(state) => self.shown = Some(state),
            Err(error) => {
                tracing::warn!(%error, "couldn't read or change whether Concierge opens at login");
                self.problem = Some(if changed {
                    tr_with(
                        "settings-m-open-at-login-change-failed",
                        &[("error", error.clone().into())],
                    )
                } else {
                    tr_with(
                        "settings-m-open-at-login-read-failed",
                        &[("error", error.clone().into())],
                    )
                });
                if changed {
                    // The switch moved before the system refused; read where
                    // the system left it.
                    self.read(cx);
                    return;
                }
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex, PoisonError};

    use gpui::{AppContext as _, TestAppContext};

    use super::OpenAtLoginModel;
    use crate::model::open_at_login::{DecidedBy, OFF, ON, OpenAtLogin};
    use crate::open_at_login::LoginItems;

    /// A list that holds one switch, and refuses changes when told to.
    #[derive(Default)]
    struct Fake {
        on: Mutex<bool>,
        refuse: bool,
        decided_by: Option<DecidedBy>,
    }

    impl Fake {
        /// Returns the state the fake's fields describe.
        fn state(&self) -> OpenAtLogin {
            OpenAtLogin {
                on: *self.on.lock().unwrap_or_else(PoisonError::into_inner),
                decided_by: self.decided_by.unwrap_or(DecidedBy::App),
            }
        }
    }

    impl LoginItems for Fake {
        fn read(&self) -> Result<OpenAtLogin, String> {
            Ok(self.state())
        }

        fn set(&self, on: bool) -> Result<OpenAtLogin, String> {
            if self.refuse {
                return Err("Operation not permitted".to_owned());
            }
            *self.on.lock().unwrap_or_else(PoisonError::into_inner) = on;
            Ok(self.state())
        }
    }

    #[gpui::test]
    fn it_shows_what_the_system_says_and_changes_it(cx: &mut TestAppContext) {
        let items = Arc::new(Fake::default());
        let model = cx.new(|cx| OpenAtLoginModel::new(items.clone(), cx));
        cx.run_until_parked();
        model.read_with(cx, |model, _| {
            assert_eq!(model.shown(), Some(OFF));
        });

        model.update(cx, |model, cx| model.set(true, cx));
        model.read_with(cx, |model, _| {
            assert_eq!(model.shown(), Some(ON));
            assert!(model.changing());
        });
        cx.run_until_parked();

        model.read_with(cx, |model, _| {
            assert_eq!(model.shown(), Some(ON));
            assert!(!model.changing());
            assert_eq!(model.problem(), None);
        });
        assert!(items.state().on);
    }

    #[gpui::test]
    fn a_refused_change_moves_the_switch_back_and_says_why(cx: &mut TestAppContext) {
        let items = Arc::new(Fake {
            refuse: true,
            ..Fake::default()
        });
        let model = cx.new(|cx| OpenAtLoginModel::new(items, cx));
        cx.run_until_parked();

        model.update(cx, |model, cx| model.set(true, cx));
        cx.run_until_parked();

        model.read_with(cx, |model, _| {
            assert_eq!(model.shown(), Some(OFF));
            assert_eq!(
                model.problem(),
                Some(
                    "Couldn't change whether Concierge opens at login. Try again. (Operation not \
                     permitted)"
                )
            );
            assert!(!model.changing());
        });
    }

    #[gpui::test]
    fn showing_the_pane_again_while_a_change_runs_keeps_its_refusal(cx: &mut TestAppContext) {
        let items = Arc::new(Fake {
            refuse: true,
            ..Fake::default()
        });
        let model = cx.new(|cx| OpenAtLoginModel::new(items, cx));
        cx.run_until_parked();

        model.update(cx, |model, cx| {
            model.set(true, cx);
            model.load(cx);
        });
        cx.run_until_parked();

        model.read_with(cx, |model, _| {
            assert_eq!(model.shown(), Some(OFF));
            assert!(model.problem().is_some());
        });
    }

    #[gpui::test]
    fn the_switch_doesnt_move_where_something_else_decides(cx: &mut TestAppContext) {
        let items = Arc::new(Fake {
            decided_by: Some(DecidedBy::Nix),
            ..Fake::default()
        });
        let model = cx.new(|cx| OpenAtLoginModel::new(items.clone(), cx));
        cx.run_until_parked();

        model.update(cx, |model, cx| model.set(true, cx));
        cx.run_until_parked();

        assert!(!items.state().on);
        model.read_with(cx, |model, _| {
            assert_eq!(model.shown().map(|shown| shown.on), Some(false));
        });
    }
}
