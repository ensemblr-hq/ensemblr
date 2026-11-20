//! Which Account a new Automation outside a Project goes in (ADR 0097): the
//! Default Account until the user picks another in its Settings tab. And
//! whose Machines the form offers to run it on.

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
    /// Automation is in, a new one's Project's (the daemon puts it there),
    /// else where a new one goes.
    pub(super) fn machines_account(&self, cx: &App) -> AccountChoice {
        let app = self.app.read(cx);
        if let Some(info) = self.id.and_then(|id| app.automations().get(id)) {
            return info.account;
        }
        if let Some(project) = self.draft.project.and_then(|id| app.projects().get(id)) {
            return project.account;
        }
        self.account(cx)
    }

    /// Picks the Account a new Automation goes in, and reads its Machines.
    pub(crate) fn set_account(&mut self, account: AccountChoice, cx: &mut Context<'_, Self>) {
        let _previous = self.account.replace(account);
        self.account_may_have_changed(cx);
        cx.notify();
    }

    /// After a change that may move the Automation to another Account: the
    /// old roster, and the Machines picked from it, go, and the new
    /// Account's Machines are read. A saved one keeps the Machines the
    /// daemon gave it with the move; a new one has none.
    pub(super) fn account_may_have_changed(&mut self, cx: &mut Context<'_, Self>) {
        if self.machines_account(cx) == self.roster {
            return;
        }
        self.machines.clear();
        self.draft.machines = self.baseline.machines.clone();
        self.sync_unsaved(cx);
        self.read_machines(cx);
        cx.notify();
    }

    /// Takes in the Machines read for `account`, unless the form has moved
    /// to another Account since: a late reply mustn't bring the old roster
    /// back.
    pub(super) fn take_machines(
        &mut self,
        account: AccountChoice,
        accounts: Vec<AccountEntry>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.machines_account(cx) == account {
            self.machines = machines_of(accounts, account);
            cx.notify();
        }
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
    use concierge_client::{
        AccountEntry, AccountMachine, AutomationInfo, ProjectInfo, RunMachinesSpec,
    };
    use concierge_core::{AccountChoice, ProjectId};
    use gpui::{AppContext as _, TestAppContext};

    use super::machines_of;
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;
    use crate::state::automation::AutomationModel;
    use crate::state::automation::tests::{automation_id, receipts};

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

    #[gpui::test]
    fn a_new_automation_in_a_project_offers_the_projects_machines_and_drops_a_late_reply(
        cx: &mut TestAppContext,
    ) {
        let home = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";
        let work = "0190f0e2-6c1e-7b1a-9f00-0000000000a2";
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-000000000301".parse().unwrap();
        let in_work = AccountChoice::Account(work.parse().unwrap());
        app.update(cx, |app, cx| {
            app.projects_loaded(
                vec![ProjectInfo {
                    id: project,
                    name: "Work things".to_owned(),
                    folders: Vec::new(),
                    read_only: Vec::new(),
                    conflicts: Vec::new(),
                    places: Vec::new(),
                    account: in_work,
                    ensemblr_projects: Vec::new(),
                }],
                cx,
            );
        });
        let editor = cx.new(|cx| AutomationModel::new_in(app.clone(), Some(project), cx));

        editor.update(cx, |editor, cx| {
            assert_eq!(editor.machines_account(cx), in_work);
            // A reply for the Default Account, read before, comes late.
            let home_choice = AccountChoice::Account(home.parse().unwrap());
            editor.take_machines(
                home_choice,
                vec![entry(home, "0190f0e2-6c1e-7b1a-9f00-000000000001")],
                cx,
            );
            assert_eq!(editor.account_machines(), []);
            editor.take_machines(
                in_work,
                vec![entry(work, "0190f0e2-6c1e-7b1a-9f00-000000000002")],
                cx,
            );
            assert_eq!(editor.account_machines().len(), 1);

            // Leaving the Project moves it to the Default Account, This
            // Machine only here: the Work roster and its picks go.
            editor.edit(|draft| draft.machines = Some(RunMachinesSpec::Every), cx);
            editor.edit(|draft| draft.set_project(None), cx);
            assert_eq!(editor.machines_account(cx), AccountChoice::ThisMachineOnly);
            assert_eq!(editor.account_machines(), []);
            assert_eq!(editor.draft().machines, None);
        });
    }

    #[gpui::test]
    fn a_new_automations_project_moved_to_another_account_drops_the_old_accounts_machines(
        cx: &mut TestAppContext,
    ) {
        let home = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";
        let work = "0190f0e2-6c1e-7b1a-9f00-0000000000a2";
        let in_home = AccountChoice::Account(home.parse().unwrap());
        let in_work = AccountChoice::Account(work.parse().unwrap());
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-000000000301".parse().unwrap();
        let in_account = |account| ProjectInfo {
            id: project,
            name: "Things".to_owned(),
            folders: Vec::new(),
            read_only: Vec::new(),
            conflicts: Vec::new(),
            places: Vec::new(),
            account,
            ensemblr_projects: Vec::new(),
        };
        app.update(cx, |app, cx| {
            app.projects_loaded(vec![in_account(in_home)], cx);
        });
        let editor = cx.new(|cx| AutomationModel::new_in(app.clone(), Some(project), cx));
        editor.update(cx, |editor, cx| {
            editor.take_machines(
                in_home,
                vec![entry(home, "0190f0e2-6c1e-7b1a-9f00-000000000001")],
                cx,
            );
            // This Machine alone, by its Home Machine id.
            editor.switch_every_machine(false, cx);
            assert!(editor.draft().machines.is_some());
        });

        // The sidebar moves the Project to Work.
        app.update(cx, |app, cx| {
            app.projects_loaded(vec![in_account(in_work)], cx);
        });

        editor.update(cx, |editor, cx| {
            assert_eq!(editor.machines_account(cx), in_work);
            assert_eq!(editor.account_machines(), []);
            assert_eq!(editor.draft().machines, None);
        });
    }

    #[gpui::test]
    fn a_saved_automation_moved_to_another_account_drops_the_old_accounts_machines(
        cx: &mut TestAppContext,
    ) {
        let home = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";
        let work = "0190f0e2-6c1e-7b1a-9f00-0000000000a2";
        let laptop = "0190f0e2-6c1e-7b1a-9f00-000000000001";
        let in_home = AccountChoice::Account(home.parse().unwrap());
        let in_work = AccountChoice::Account(work.parse().unwrap());
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let saved = |account| AutomationInfo {
            account,
            ..receipts()
        };
        app.update(cx, |app, cx| {
            app.automations_loaded(vec![saved(in_home)], cx);
        });
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
        editor.update(cx, |editor, cx| {
            editor.take_machines(in_home, vec![entry(home, laptop)], cx);
            // This Machine alone, by its Home Machine id.
            editor.switch_every_machine(false, cx);
        });

        // The sidebar moves it to Work; the daemon keeps its Machines unset.
        app.update(cx, |app, cx| {
            app.automations_loaded(vec![saved(in_work)], cx);
        });

        editor.update(cx, |editor, cx| {
            assert_eq!(editor.account_machines(), []);
            assert_eq!(editor.draft().machines, None);
            // A late Home reply is dropped; Work's roster comes in.
            editor.take_machines(in_home, vec![entry(home, laptop)], cx);
            assert_eq!(editor.account_machines(), []);
            editor.take_machines(
                in_work,
                vec![entry(work, "0190f0e2-6c1e-7b1a-9f00-000000000002")],
                cx,
            );
            assert_eq!(editor.account_machines().len(), 1);
        });
    }
}
