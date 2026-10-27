//! An Automation's Run machines in words, so every client says the same
//! (ADR 0092).

use concierge_protocol::{AutomationInfo, RunMachinesSpec};

/// `names` as a person lists them: `desktop`, `desktop and laptop`,
/// `desktop, laptop and studio`.
#[must_use]
pub fn list_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Where `automation`'s Runs happen, as a line saying so: `Runs on every
/// Machine`, `Runs on desktop and laptop`. `None` when it runs on this
/// Machine alone, as a new Automation does.
#[must_use]
pub fn run_machines_note(automation: &AutomationInfo) -> Option<String> {
    match &automation.spec.machines {
        Some(RunMachinesSpec::Every) => Some("Runs on every Machine".to_owned()),
        _ if automation.runs_here && automation.machine_names.len() <= 1 => None,
        _ => Some(format!("Runs on {}", list_names(&automation.machine_names))),
    }
}

/// What "Run now" says when it asked `machines` to start the Run.
#[must_use]
pub fn run_now_asked(machines: &[String]) -> String {
    format!("Asked {} to run it.", list_names(machines))
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ApprovalMode};
    use concierge_protocol::{AutomationSpec, TriggerSpec};

    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    fn automation(machines: Option<RunMachinesSpec>, named: &[&str], here: bool) -> AutomationInfo {
        AutomationInfo {
            id: "0190f0e2-6c1e-7b1a-9f00-0000000000a1".parse().unwrap(),
            slug: "receipts".to_owned(),
            spec: AutomationSpec {
                name: "Receipts".to_owned(),
                prompt: "Sort them".to_owned(),
                project: None,
                folders: Vec::new(),
                read_only: Vec::new(),
                access: AccessLevel::FolderAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Ask,
                trigger: TriggerSpec::TerminalCommand,
                machines,
            },
            machine_names: names(named),
            runs_here: here,
            enabled: true,
            armed: true,
            problem: None,
            next_run: None,
            last_run: None,
            webhook: None,
            account: concierge_core::AccountChoice::ThisMachineOnly,
        }
    }

    fn only() -> RunMachinesSpec {
        RunMachinesSpec::Only {
            machines: vec!["0190f0e2-6c1e-7b1a-9f00-0000000000aa".parse().unwrap()],
        }
    }

    #[test]
    fn names_are_listed_with_commas_and_a_last_and() {
        assert_eq!(list_names(&names(&["desktop"])), "desktop");
        assert_eq!(
            list_names(&names(&["desktop", "laptop"])),
            "desktop and laptop"
        );
        assert_eq!(
            list_names(&names(&["desktop", "laptop", "studio"])),
            "desktop, laptop and studio"
        );
    }

    #[test]
    fn an_automation_on_this_machine_alone_says_nothing_about_machines() {
        assert_eq!(
            run_machines_note(&automation(Some(only()), &["desktop"], true)),
            None
        );
    }

    #[test]
    fn an_automation_elsewhere_or_on_several_machines_names_them() {
        assert_eq!(
            run_machines_note(&automation(Some(only()), &["laptop"], false)).as_deref(),
            Some("Runs on laptop")
        );
        assert_eq!(
            run_machines_note(&automation(Some(only()), &["desktop", "laptop"], true)).as_deref(),
            Some("Runs on desktop and laptop")
        );
        assert_eq!(
            run_machines_note(&automation(Some(RunMachinesSpec::Every), &[], true)).as_deref(),
            Some("Runs on every Machine")
        );
    }

    #[test]
    fn run_now_elsewhere_names_the_machines_it_asked() {
        assert_eq!(
            run_now_asked(&names(&["desktop", "laptop"])),
            "Asked desktop and laptop to run it."
        );
    }
}
