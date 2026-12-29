use ensemblr_client::{AutomationList, AutomationRunView, RepositoryHost, RunOutcome, Stopping};
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::TakesFrom;
use ensemblr_core::integrations::LinkKind;
use ensemblr_core::integrations::LinkTracker;

use super::*;
use crate::model::Connection;
use crate::model::automation_machines::testing::{env, fleet, key, named, pick, project};
use crate::model::automations::status::Hold;
use crate::model::automations::testing::{command, declared, link, list, picked, pickup};

/// The time the cases are judged at.
const NOW: i64 = 1_000_000_000;

/// A list of Project `n` declaring `implement` in `state`, with a Linear
/// project linked.
fn implement(n: u8, state: AutomationState) -> AutomationList {
    let block = pickup("Ready for agent", "/go", "15m");
    let mut list = list(vec![declared("implement", &block, state)], false);
    list.project = project(n);
    list.links = vec![picked(
        LinkTracker::Linear,
        vec![link(LinkKind::Project, "Website relaunch", &[])],
    )];
    list
}

/// The repository `website` of a Fleet, as `lists` have it; Studio (2) is the
/// default Machine and this Mac (1) holds the pane.
fn website(lists: Vec<(EnvironmentId, &AutomationList)>) -> Group<'_> {
    Group {
        key: Some("github.com/studio/website".to_owned()),
        pane: env(1),
        machines: fleet(),
        lists: lists
            .into_iter()
            .map(|(env, list)| Listed {
                env,
                name: "website".to_owned(),
                list,
                at_work: 0,
            })
            .collect(),
    }
}

/// The only line of `group` at [`NOW`].
fn only(group: &Group<'_>) -> Repository {
    let mut lines = repositories(group, NOW);
    assert_eq!(lines.len(), 1);
    lines.remove(0)
}

/// `website` on build-box alone, which has it on, after `change` of each
/// Machine's word of it.
fn held_on_build_box(build: &AutomationList, change: impl Fn(&mut RepositoryHost)) -> Group<'_> {
    let mut group = website(vec![(env(3), build)]);
    for machine in &mut group.machines {
        let host = machine.host.as_mut().expect("a host");
        let mut row = RepositoryHost {
            repository: "github.com/studio/website".to_owned(),
            selected: Some(named(3, "build-box")),
            follows: false,
            stopping: Vec::new(),
            held: None,
        };
        change(&mut row);
        host.repositories = vec![row];
    }
    group
}

/// `list` with its latest run `ago` ms ago with `outcome`.
fn ran(mut list: AutomationList, outcome: RunOutcome, ago: i64) -> AutomationList {
    let view = &mut list.automations[0];
    view.latest = Some(AutomationRunView {
        id: ensemblr_core::AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
        automation: view.name,
        cause: ensemblr_core::automation::interval::Cause::Interval,
        outcome,
        queued_at: NOW - ago,
        started_at: Some(NOW - ago),
        ended_at: outcome.ended().then(|| NOW - ago),
        exit_code: Some(1),
        reason: None,
        pickup: None,
    });
    list
}

#[test]
fn one_repository_on_two_machines_is_one_line_of_the_machine_that_runs_it() {
    let mine = implement(1, AutomationState::Off);
    let studio = implement(2, AutomationState::On);

    let line = only(&website(vec![(env(1), &mine), (env(2), &studio)]));

    assert_eq!(line.runs_on, "Studio");
    assert_eq!((line.env, line.project), (env(2), project(2)));
    assert_eq!(line.now, Now::Idle);
    assert_eq!(line.automations.len(), 1);
    assert_eq!(line.automations[0].standing, Standing::Working);
}

#[test]
fn a_repository_with_its_own_machine_is_judged_there() {
    let mine = implement(1, AutomationState::Off);
    let build = implement(3, AutomationState::On);
    let mut group = website(vec![(env(1), &mine), (env(3), &build)]);
    for machine in &mut group.machines {
        let host = machine.host.as_mut().expect("a host");
        host.repositories = vec![RepositoryHost {
            repository: "github.com/studio/website".to_owned(),
            selected: Some(named(3, "build-box")),
            follows: false,
            stopping: Vec::new(),
            held: (machine.env != env(3)).then_some(Held::Elsewhere { machine: key(3) }),
        }];
    }

    let line = only(&group);

    assert_eq!(line.runs_on, "build-box");
    assert_eq!(line.project, project(3));
}

#[test]
fn a_hold_that_needs_the_user_is_listed_and_heard_as_cant_run() {
    let build = implement(3, AutomationState::On);
    let group = held_on_build_box(&build, |row| row.held = Some(Held::RepositoryUnreadable));

    let line = only(&group);

    assert_eq!(
        line.now,
        Now::CantRun(Cause::Held(Hold::RepositoryUnreadable {
            machine: "build-box".to_owned()
        }))
    );
    assert_eq!(line.automations[0].standing, Standing::CantRun);
}

#[test]
fn every_lasting_hold_is_cant_run_and_every_passing_one_is_unheard() {
    let shared = |repository: &str| Held::SharedIssues {
        repository: repository.to_owned(),
        machine: key(2),
        from: Box::new(TakesFrom::Forge {
            repository: repository.to_owned(),
        }),
    };
    let cases = [
        (
            Held::TurnedAway {
                machines: vec![key(2)],
            },
            Standing::CantRun,
        ),
        (shared("github.com/studio/other"), Standing::CantRun),
        (shared(""), Standing::CantRun),
        (Held::RepositoryUnreadable, Standing::CantRun),
        (Held::Unasked, Standing::Unheard),
        (Held::Leaving, Standing::Unheard),
        (
            Held::WaitingFor {
                machines: vec![key(2)],
            },
            Standing::Unheard,
        ),
        (Held::Elsewhere { machine: key(2) }, Standing::Unheard),
    ];
    let build = implement(3, AutomationState::On);
    for (held, standing) in cases {
        let group = held_on_build_box(&build, |row| row.held = Some(held.clone()));

        assert_eq!(only(&group).automations[0].standing, standing, "{held:?}");
    }
}

#[test]
fn a_runner_that_is_away_or_stopping_another_is_unheard_and_never_ready() {
    let build = implement(3, AutomationState::Failing);
    let off = implement(3, AutomationState::Off);
    for contact in [
        Connection::Connecting,
        Connection::Unreachable,
        Connection::Incompatible,
    ] {
        for list in [&build, &off] {
            let mut group = held_on_build_box(list, |_| {});
            group.machines[2].contact = contact;

            let one = only(&group).automations.remove(0);

            assert_eq!(one.standing, Standing::Unheard, "{contact:?}");
            assert!(!one.ready);
        }
    }
    let stopping = |row: &mut RepositoryHost| {
        row.stopping = vec![Stopping {
            machine: named(2, "Studio"),
            pick: pick(),
        }];
    };
    let one = only(&held_on_build_box(&off, stopping))
        .automations
        .remove(0);
    assert_eq!(one.standing, Standing::Unheard);
    assert!(!one.ready);
}

#[test]
fn an_off_automation_on_a_held_runner_is_neither_cant_run_nor_ready() {
    let build = implement(3, AutomationState::Off);
    let group = held_on_build_box(&build, |row| row.held = Some(Held::RepositoryUnreadable));

    let one = only(&group).automations.remove(0);

    assert_eq!(one.standing, Standing::Off);
    assert!(!one.ready);
}

#[test]
fn two_clones_on_the_runner_are_two_lines_each_opening_its_own() {
    let first = implement(2, AutomationState::On);
    let mut second = implement(2, AutomationState::Off);
    second.project = project(7);
    let elsewhere = implement(1, AutomationState::Off);
    let mut group = website(vec![
        (env(1), &elsewhere),
        (env(2), &first),
        (env(2), &second),
    ]);
    group.lists[2].name = "website-2".to_owned();

    let lines = repositories(&group, NOW);

    let opened: Vec<_> = lines
        .iter()
        .map(|line| (line.name.as_str(), line.env, line.project))
        .collect();
    assert_eq!(
        opened,
        [
            ("website", env(2), project(2)),
            ("website-2", env(2), project(7))
        ]
    );
}

#[test]
fn work_is_counted_from_the_sessions_and_never_from_the_list() {
    let mut studio = implement(2, AutomationState::On);
    studio.active_pickups = 2;
    let mut group = website(vec![(env(2), &studio)]);
    assert_eq!(only(&group).now, Now::Idle);

    group.lists[0].at_work = 3;

    assert_eq!(only(&group).now, Now::AtWork(3));
}

#[test]
fn a_machine_that_cant_be_reached_is_told_and_never_heard() {
    let mine = implement(1, AutomationState::Off);
    let studio = implement(2, AutomationState::On);
    let mut group = website(vec![(env(1), &mine), (env(2), &studio)]);
    group.machines[1].contact = Connection::Unreachable;

    let line = only(&group);

    assert_eq!(
        line.now,
        Now::CantRun(Cause::Away {
            why: Away::Unreachable,
            machine: "Studio".to_owned()
        })
    );
    assert_eq!(line.automations[0].standing, Standing::Unheard);
    assert!(!line.automations[0].ready);
}

#[test]
fn a_merged_automation_nobody_turned_on_is_ready_and_off() {
    let mine = implement(1, AutomationState::Off);
    let studio = implement(2, AutomationState::Off);

    let line = only(&website(vec![(env(1), &mine), (env(2), &studio)]));

    assert!(line.automations[0].ready);
    assert_eq!(line.now, Now::Off);
}

#[test]
fn the_worst_automation_names_the_line_and_off_ones_count_only_when_all_are_off() {
    let mut studio = implement(2, AutomationState::Failing);
    studio
        .automations
        .push(crate::model::automations::testing::view(
            "explore",
            "just explore",
            AutomationState::Off,
        ));
    let studio = ran(studio, RunOutcome::Failed, 3_600_000);

    let line = only(&website(vec![(env(2), &studio)]));

    assert_eq!(line.now, Now::Failing);
    assert!(matches!(
        line.latest,
        Some(Cause::Failed { ago: 3_600_000, .. })
    ));
}

#[test]
fn a_running_command_counts_as_at_work() {
    let block = command("just triage", "1h");
    let mut studio = list(vec![declared("triage", &block, AutomationState::On)], false);
    studio.project = project(2);
    let studio = ran(studio, RunOutcome::Running, 1_000);

    let line = only(&website(vec![(env(2), &studio)]));

    assert!(matches!(
        studio.automations[0].action,
        Action::Command { .. }
    ));
    assert_eq!(line.now, Now::AtWork(1));
}

#[test]
fn a_repository_that_declares_nothing_has_no_line() {
    let empty = list(Vec::new(), false);

    assert_eq!(
        repositories(&website(vec![(env(2), &empty)]), NOW),
        Vec::new()
    );
}

#[test]
fn every_clone_here_has_a_line_that_opens_it_while_the_runner_has_none() {
    let first = implement(1, AutomationState::Off);
    let mut second = implement(1, AutomationState::Off);
    second.project = project(7);
    let group = website(vec![(env(1), &first), (env(1), &second)]);

    let opened: Vec<_> = repositories(&group, NOW)
        .iter()
        .map(|line| (line.env, line.project))
        .collect();

    assert_eq!(opened, [(env(1), project(1)), (env(1), project(7))]);
}
