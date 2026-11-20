//! Which Account a new Automation outside a Project goes in (ADR 0097): the
//! Default Account until the user picks another in its Settings tab.

use concierge_client::{AccountEntry, AccountMachine};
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

    /// The Account whose Machines may run the Automation: the one a saved
    /// Automation is in, else where a new one goes.
    pub(super) fn machines_account(&self, cx: &App) -> AccountChoice {
        self.id
            .and_then(|id| self.app.read(cx).automations().get(id))
            .map_or_else(|| self.account(cx), |info| info.account)
    }

    /// Picks the Account a new Automation goes in, and reads its Machines.
    pub(crate) fn set_account(&mut self, account: AccountChoice, cx: &mut Context<'_, Self>) {
        self.account = Some(account);
        self.read_machines(cx);
        cx.notify();
    }
}

/// The Machines of `account` among `accounts`: none for This Machine only,
/// or for an Account this Machine isn't signed in to.
pub(super) fn machines_of(
    accounts: Vec<AccountEntry>,
    account: AccountChoice,
) -> Vec<AccountMachine> {
    let Some(id) = account.account() else {
        return Vec::new();
    };
    accounts
        .into_iter()
        .find(|entry| entry.account == id)
        .map(|entry| entry.machines)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use concierge_client::{AccountEntry, AccountMachine};
    use concierge_core::AccountChoice;

    use super::machines_of;

    fn entry(id: &str, machine: &str) -> AccountEntry {
        AccountEntry {
            account: id.parse().unwrap(),
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
            alias: None,
            machines: vec![AccountMachine {
                id: machine.parse().unwrap(),
                name: machine.to_owned(),
                this: true,
                signed_in: 0,
                last_seen: 0,
            }],
            problem: None,
            sync: None,
            signed_out_elsewhere: false,
        }
    }

    #[test]
    fn the_machines_are_the_automations_own_accounts() {
        let home = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";
        let work = "0190f0e2-6c1e-7b1a-9f00-0000000000a2";
        let laptop = "0190f0e2-6c1e-7b1a-9f00-000000000001";
        let desk = "0190f0e2-6c1e-7b1a-9f00-000000000002";
        let accounts = || vec![entry(home, laptop), entry(work, desk)];

        let machines = machines_of(accounts(), AccountChoice::Account(work.parse().unwrap()));

        assert_eq!(machines.len(), 1);
        assert_eq!(machines[0].id, desk.parse().unwrap());
        assert_eq!(
            machines_of(accounts(), AccountChoice::ThisMachineOnly),
            Vec::<AccountMachine>::new()
        );
    }
}
