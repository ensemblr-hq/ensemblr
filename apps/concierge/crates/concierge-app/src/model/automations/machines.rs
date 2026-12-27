//! Where the form says an Automation's Runs happen: every Machine of the
//! Account, or the ones picked (ADR 0092). Plain data; the Settings tab
//! draws a switch for each row.

use concierge_client::{AccountMachine, AutomationInfo, RunMachinesSpec};
use concierge_core::MachineId;

use super::AutomationDraft;
use super::words::joined;
use crate::words::{tr, tr_with};

/// How much of its id names a Machine that isn't signed in to the Account
/// any more, as the daemon names one it never heard named.
const SHORT_ID: usize = 8;

/// One Machine the form can switch on or off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MachineRow {
    pub(crate) id: MachineId,
    pub(crate) name: String,
    /// The line under its name.
    pub(crate) note: Option<&'static str>,
    /// Whether it runs the Automation.
    pub(crate) on: bool,
}

impl AutomationDraft {
    /// Whether every Machine of the Account runs it.
    pub(crate) fn on_every_machine(&self) -> bool {
        matches!(self.machines, Some(RunMachinesSpec::Every))
    }

    /// The Machines picked to run it: `this` alone until the form says
    /// otherwise, as a new Automation runs, and none while every Machine
    /// does.
    pub(crate) fn picked_machines(&self, this: Option<MachineId>) -> Vec<MachineId> {
        match &self.machines {
            None => this.into_iter().collect(),
            Some(RunMachinesSpec::Only { machines }) => machines.clone(),
            Some(RunMachinesSpec::Every) => Vec::new(),
        }
    }

    /// Runs it on every Machine or, switched off, on `this` alone.
    pub(crate) fn set_every_machine(&mut self, on: bool, this: Option<MachineId>) {
        self.machines = Some(if on {
            RunMachinesSpec::Every
        } else {
            RunMachinesSpec::Only {
                machines: this.into_iter().collect(),
            }
        });
    }

    /// Switches `machine` on or off among the picked ones, which keep the
    /// order they were picked in.
    pub(crate) fn set_machine(&mut self, machine: MachineId, on: bool, this: Option<MachineId>) {
        let picked = self.picked_machines(this);
        let machines = if !on {
            picked
                .into_iter()
                .filter(|known| *known != machine)
                .collect()
        } else if picked.contains(&machine) {
            picked
        } else {
            [picked, vec![machine]].concat()
        };
        self.machines = Some(RunMachinesSpec::Only { machines });
    }
}

/// What the switch for every Machine says under it. Switched on, it names
/// the Machines that run the Automation, so the user sees what it does;
/// off, the Machines are picked below it.
pub(crate) fn every_note(every: bool, account: &[AccountMachine]) -> String {
    if !every {
        return tr("automations-every-note-off").to_owned();
    }
    let names: Vec<String> = account.iter().map(|machine| machine.name.clone()).collect();
    tr_with(
        "automations-every-note-on",
        &[("machines", joined(&names).into())],
    )
}

/// Returns where `info`'s Runs happen, as a line saying so, or `None` when it
/// runs on this Machine alone, as a new Automation does.
pub(crate) fn run_machines_note(info: &AutomationInfo) -> Option<String> {
    match &info.spec.machines {
        Some(RunMachinesSpec::Every) => Some(tr("automations-header-runs-every").to_owned()),
        _ if info.runs_here && info.machine_names.len() <= 1 => None,
        _ => Some(tr_with(
            "automations-header-runs-on",
            &[("machines", joined(&info.machine_names).into())],
        )),
    }
}

/// The Machine the app runs on, among the Account's.
pub(crate) fn this_machine(account: &[AccountMachine]) -> Option<MachineId> {
    account
        .iter()
        .find(|machine| machine.this)
        .map(|machine| machine.id)
}

/// A row for each Machine of the Account, in the Account's order, then one
/// for each Machine picked that isn't signed in to it any more, so the user
/// can switch it off. Every row is on while every Machine runs it.
pub(crate) fn machine_rows(draft: &AutomationDraft, account: &[AccountMachine]) -> Vec<MachineRow> {
    let every = draft.on_every_machine();
    let picked = draft.picked_machines(this_machine(account));
    let signed_in = account.iter().map(|machine| MachineRow {
        id: machine.id,
        name: machine.name.clone(),
        note: machine.this.then(|| tr("automations-machine-this")),
        on: every || picked.contains(&machine.id),
    });
    let gone = picked
        .iter()
        .filter(|id| !account.iter().any(|machine| machine.id == **id))
        .map(|id| MachineRow {
            id: *id,
            name: id.to_string().chars().take(SHORT_ID).collect(),
            note: Some(tr("automations-machine-signed-out")),
            on: true,
        });
    signed_in.chain(gone).collect()
}

#[cfg(test)]
mod tests {
    use concierge_client::{AccountMachine, RunMachinesSpec};
    use concierge_core::MachineId;

    use super::{MachineRow, every_note, machine_rows, this_machine};
    use crate::model::automations::{AutomationDraft, DraftError};

    fn id(n: u8) -> MachineId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02x}")
            .parse()
            .unwrap()
    }

    fn account() -> Vec<AccountMachine> {
        [(1, "desktop", true), (2, "laptop", false)]
            .into_iter()
            .map(|(n, name, this)| AccountMachine {
                id: id(n),
                name: name.to_owned(),
                this,
                signed_in: 0,
                last_seen: 0,
            })
            .collect()
    }

    fn on(rows: &[MachineRow]) -> Vec<(&str, bool)> {
        rows.iter().map(|row| (row.name.as_str(), row.on)).collect()
    }

    #[test]
    fn a_new_automation_runs_on_this_machine_alone() {
        let draft = AutomationDraft::default();

        let rows = machine_rows(&draft, &account());

        assert_eq!(on(&rows), [("desktop", true), ("laptop", false)]);
        assert_eq!(rows[0].note, Some("This Machine."));
        assert_eq!(draft.machines, None, "the daemon picks this Machine itself");
    }

    #[test]
    fn switching_another_machine_on_keeps_this_one() {
        let mut draft = AutomationDraft::default();

        draft.set_machine(id(2), true, this_machine(&account()));

        assert_eq!(
            draft.machines,
            Some(RunMachinesSpec::Only {
                machines: vec![id(1), id(2)]
            })
        );
    }

    #[test]
    fn every_machine_switches_every_row_on_and_off_again_leaves_this_one() {
        let mut draft = AutomationDraft::default();
        let this = this_machine(&account());

        draft.set_every_machine(true, this);
        assert!(draft.on_every_machine());
        assert_eq!(
            on(&machine_rows(&draft, &account())),
            [("desktop", true), ("laptop", true)]
        );

        draft.set_every_machine(false, this);
        assert_eq!(
            on(&machine_rows(&draft, &account())),
            [("desktop", true), ("laptop", false)]
        );
    }

    #[test]
    fn every_machine_names_the_machines_it_runs_on() {
        assert_eq!(
            every_note(true, &account()),
            "Runs on desktop and laptop, and on any Machine that signs in later. Each fires the \
             Trigger on its own."
        );
        assert!(every_note(false, &account()).contains("switched on below"));
    }

    #[test]
    fn a_picked_machine_that_signed_out_stays_listed_to_switch_off() {
        let draft = AutomationDraft {
            machines: Some(RunMachinesSpec::Only {
                machines: vec![id(9)],
            }),
            ..AutomationDraft::default()
        };

        let rows = machine_rows(&draft, &account());

        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].name, "0190f0e2");
        assert!(rows[2].on);
        assert!(rows[2].note.is_some());
    }

    #[test]
    fn a_draft_with_no_machine_picked_cant_be_saved() {
        let mut draft = AutomationDraft::default();

        draft.set_machine(id(1), false, this_machine(&account()));

        assert!(draft.problems().contains(&DraftError::NoMachines));
    }

    #[test]
    fn the_machine_lines_are_said_in_the_apps_language() {
        let _serial = ensemblr_lang::serial();
        ensemblr_lang::set(ensemblr_lang::Language::German);

        let note = every_note(true, &account());

        assert!(note.contains("desktop und laptop"), "{note}");
    }
}
