//! Machine command output and confirmation selection.

use super::*;
use ensemblr_client::{AutomationHost, MachineRef};
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::fleet::automations::TakesFrom;

/// The Machine `byte` names.
fn machine(byte: u8, name: &str) -> MachineRef {
    MachineRef {
        key: MachineKey([byte; 32]),
        environment: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
        name: name.to_owned(),
    }
}

/// A machine turned away is told by whom and the way out.
#[test]
fn a_machine_turned_away_is_told_by_whom_and_the_way_out() {
    let by = machine(1, "macbook");
    let held = Held::TurnedAway {
        machines: vec![by.key],
    };

    let says = held_text(&held, None, &[&by]);

    assert!(
        says.starts_with("macbook won't let this Machine in"),
        "{says}"
    );
    assert!(says.contains("`ensemblr fleet remove NAME`"), "{says}");
}

/// The state of a machine turned away names who did it.
#[test]
fn the_state_of_a_machine_turned_away_names_who_did_it() {
    let by = machine(1, "macbook");
    let host = AutomationHost {
        repositories: Vec::new(),
        give_up: Vec::new(),
        environment: by.environment,
        fleet: true,
        selected: Some(machine(2, "studio")),
        stopping: Vec::new(),
        held: Some(Held::TurnedAway {
            machines: vec![by.key],
        }),
        turned_away: vec![by],
        limit: None,
        needs_selection: false,
    };

    let says = state(&host);

    assert!(
        says.starts_with("Automations run on studio.\nmacbook won't let this Machine in"),
        "{says}"
    );
    assert!(says.ends_with("`ensemblr fleet remove NAME`.\n"), "{says}");
}

/// A refused choice says why and names who is waited for.
#[test]
fn a_refused_choice_says_why_and_names_who_is_waited_for() {
    let busy = AutomationFailure::Held {
        held: Held::WaitingFor {
            machines: vec![MachineKey([1; 32])],
        },
        selected: Some(Box::new(machine(2, "studio"))),
        machines: vec![machine(1, "macbook"), machine(3, "mini")],
    };
    for (failure, says) in [
        (busy, "waiting for macbook, mini to stop"),
        (
            AutomationFailure::SelectionChanged,
            "the choice changed meanwhile; nothing was done",
        ),
        (AutomationFailure::NotAMember, "no such member of the Fleet"),
    ] {
        let refused = refusal(ClientError::Daemon(Failure::Automation(failure)));

        assert!(matches!(&refused, CliError::Failed(text) if text == says));
    }
}
/// The refusal names both repositories and the shared source.
#[test]
fn the_refusal_names_both_repositories_and_the_shared_source() {
    let error = ClientError::Daemon(Failure::Automation(AutomationFailure::Held {
        held: Held::SharedIssues {
            repository: "git.test/acme/server".into(),
            machine: MachineKey([1; 32]),
            from: Box::new(TakesFrom::LinearTeam {
                organization: "org".to_owned(),
                id: "team".to_owned(),
                name: "Website".to_owned(),
            }),
        },
        selected: None,
        machines: vec![machine(1, "build-box")],
    }));
    let says = scoped_refusal(error, &["git.test/acme/website".to_owned()]).to_string();
    for expected in [
        "git.test/acme/website",
        "git.test/acme/server",
        "build-box",
        "Linear team Website",
    ] {
        assert!(says.contains(expected), "{says}");
    }
}

/// A row only wait is a single machine confirmation.
#[test]
fn a_row_only_wait_is_a_single_machine_confirmation() {
    let by = machine(1, "build-box");
    let owed = MachineGiveUp {
        machine: by,
        scopes: vec![ensemblr_client::GiveUpScope {
            repository: Some("git.test/acme/website".to_owned()),
            stopping: ensemblr_core::fleet::automations::Pick {
                revision: 0,
                by: MachineKey([1; 32]),
            },
            newest: ensemblr_core::fleet::automations::Pick {
                revision: 3,
                by: MachineKey([2; 32]),
            },
        }],
    };
    let waits = vec![owed];
    assert_eq!(waited_for(&waits, "build-box").unwrap().scopes.len(), 1);
}

/// Unreadable clones name the Machine to repair without calling it an absent selection.
#[test]
fn an_unreadable_repository_names_the_machine_and_recovery() {
    let studio = machine(1, "studio");
    let elsewhere = machine(2, "default");
    let text = held_text(&Held::RepositoryUnreadable, Some(&elsewhere), &[&studio]);
    assert_eq!(
        text,
        "studio can't read this repository's git remote. Check the clone there"
    );
}

/// Unknown work names its holder, its Workspace and the ways out.
#[test]
fn unknown_pickup_work_names_its_machine_and_its_workspace() {
    let studio = machine(1, "studio");
    let held = Held::SharedIssues {
        repository: "Fix the login".to_owned(),
        machine: studio.key,
        from: Box::new(TakesFrom::Forge {
            repository: String::new(),
        }),
    };
    assert_eq!(
        held_text(&held, None, &[&studio]),
        "a pickup's Workspace on studio, \"Fix the login\", is still open, and which issues it holds can't be read there; archive that Workspace, or clone its repository again if it is missing"
    );
}
