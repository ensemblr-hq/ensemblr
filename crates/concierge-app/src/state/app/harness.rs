//! What [`AppState`] knows about the Harness a new Task starts on: which
//! are installed here, and the default (ADR 0087).

use concierge_core::Harness;
use gpui::Context;

use super::AppState;
use crate::model::harness::NewTaskHarness;

impl AppState {
    /// Reads the installed Harnesses and the default Harness from the
    /// daemon again, dropping a read still on its way. It runs on every
    /// connect and when the Main window comes back to the front, since
    /// Settings or `concierge` may have changed the default meanwhile.
    pub(crate) fn load_harnesses(&mut self, cx: &mut Context<'_, Self>) {
        self.loading_harnesses = self.read(
            "Harnesses",
            |client| async move { client.new_task_defaults().await },
            |this| this.loading_harnesses = None,
            |this, read, cx| {
                if let Some(read) = read {
                    this.take_in_default_account(read.defaults.account, cx);
                    this.take_in_harnesses(read.installed_harnesses, read.defaults.harness, cx);
                }
            },
            cx,
        );
    }

    /// Takes in the installed Harnesses and the default, as the daemon
    /// last said. Settings calls it after a save, so the next new Task
    /// follows a changed default without a focus event.
    pub(crate) fn take_in_harnesses(
        &mut self,
        installed: Vec<Harness>,
        default: Option<Harness>,
        cx: &mut Context<'_, Self>,
    ) {
        self.new_task_harness.set(installed, default);
        cx.notify();
    }

    /// The Harness choice for the next new Task.
    pub(crate) const fn new_task_harness(&self) -> &NewTaskHarness {
        &self.new_task_harness
    }
}
