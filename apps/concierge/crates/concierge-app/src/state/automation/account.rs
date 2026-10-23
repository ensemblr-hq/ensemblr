//! Which Account a new Automation outside a Project goes in (ADR 0097): the
//! Default Account until the user picks another in its Settings tab.

use concierge_core::AccountChoice;
use gpui::{App, Context};

use super::AutomationModel;

impl AutomationModel {
    /// Whether the form asks which Account the Automation goes in: while it
    /// is new, outside a Project, and the Machine has an Account to choose.
    pub(crate) fn asks_account(&self, cx: &App) -> bool {
        self.id.is_none()
            && self.draft.project.is_none()
            && self.app.read(cx).accounts().offers_choice()
    }

    /// Where a new Automation goes: the pick, while the Machine still has
    /// it, else the Default Account.
    pub(crate) fn account(&self, cx: &App) -> AccountChoice {
        let accounts = self.app.read(cx).accounts();
        self.account
            .filter(|picked| accounts.choices().contains(picked))
            .unwrap_or_else(|| accounts.default_choice())
    }

    /// Picks the Account a new Automation goes in.
    pub(crate) fn set_account(&mut self, account: AccountChoice, cx: &mut Context<'_, Self>) {
        self.account = Some(account);
        cx.notify();
    }
}
