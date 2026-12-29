use std::collections::BTreeMap;

use ensemblr_client::integrations::SourceProblem;
use ensemblr_client::{AutomationRunView, PickupReport, PickupRepository, RunOutcome};
use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::Automation;
use ensemblr_core::fleet::automations::{Held, TakesFrom};
use ensemblr_core::integrations::LinkKind;

use super::*;
use crate::model::automation_machines::testing::{env, key, pick};
use crate::model::automations::rows::rows;
use crate::model::automations::testing::{command, declared, link, list, name, picked, pickup};
use crate::model::workspaces::testing::workspace_id;

/// The time the cases are judged at.
const NOW: i64 = 1_000_000_000;

/// A runner that answers and holds the repository.
fn runner() -> Runner {
    Runner {
        env: env(1),
        name: "studio".to_owned(),
        project: None,
        off: None,
        held: None,
        shares_with: None,
        held_by: None,
        stopping: Vec::new(),
        turned_away: Vec::new(),
        own: false,
    }
}

/// The Workspace the file is read from.
fn warm_otter() -> Target {
    Target {
        id: workspace_id(1),
        name: "warm-otter".to_owned(),
        branch: "warm-otter".to_owned(),
    }
}

/// A list of `implement` in `state`, with a Linear project linked.
fn linked(state: AutomationState) -> AutomationList {
    let block = pickup("Ready for agent", "/go", "15m");
    let mut list = list(vec![declared("implement", &block, state)], false);
    list.links = vec![picked(
        LinkTracker::Linear,
        vec![link(LinkKind::Project, "Website relaunch", &[])],
    )];
    list
}

/// `list` with `notices` on its pickup.
fn noticing(mut list: AutomationList, notices: Vec<PickupNotice>) -> AutomationList {
    if let Some(status) = list.automations[0].pickup.as_mut() {
        status.notices = notices;
    }
    list
}

/// The status of the only row of `list`, seen from `runner`.
fn said(list: &AutomationList, runner: &Runner, waiting: &[Waited], at_work: u32) -> Status {
    let target = warm_otter();
    let rows = rows(list, None);
    let place = Place {
        runner,
        list: Some(list),
        waiting,
        at_work,
        forge_host: None,
        workspace: Some(&target),
    };
    status(&rows[0], &place, NOW)
}

/// [`said`] with nothing waited for and nothing at work.
fn simply(list: &AutomationList, runner: &Runner) -> Status {
    said(list, runner, &[], 0)
}

/// A run that ended `ago` ms ago with `outcome`, and `started` issues.
fn run(outcome: RunOutcome, ago: i64, started: Option<usize>) -> AutomationRunView {
    AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
        automation: name("implement"),
        cause: ensemblr_core::automation::interval::Cause::Interval,
        outcome,
        queued_at: NOW - ago,
        started_at: Some(NOW - ago),
        ended_at: outcome.ended().then_some(NOW - ago),
        exit_code: (outcome == RunOutcome::Failed).then_some(1),
        reason: None,
        pickup: started.map(|started| PickupReport {
            marker: "Ready for agent".to_owned(),
            started: (0..started)
                .map(|number| ensemblr_client::PickedUp {
                    issue: ensemblr_client::PickupIssue {
                        source: IssueSource::Linear,
                        identifier: format!("WEB-{number}"),
                        url: String::new(),
                    },
                    workspace: workspace_id(2),
                    session: ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(3)),
                    state: PickedUpState::Starting,
                })
                .collect(),
            left_out: Vec::new(),
            more_left_out: 0,
            notices: Vec::new(),
        }),
    }
}

/// `list` whose only automation has `latest`.
fn having(mut list: AutomationList, latest: AutomationRunView) -> AutomationList {
    list.automations[0].latest = Some(latest);
    list
}

#[test]
fn a_block_only_the_file_declares_is_not_merged_whatever_else_holds() {
    let file: BTreeMap<AutomationName, Automation> =
        BTreeMap::from([(name("audit"), command("just audit", "24h"))]);
    let empty = list(Vec::new(), false);
    let rows = rows(&empty, Some(&file));
    let target = warm_otter();
    let away = Runner {
        off: Some(Off::NoSelection),
        ..runner()
    };
    let place = Place {
        runner: &away,
        list: Some(&empty),
        waiting: &[],
        at_work: 0,
        forge_host: None,
        workspace: Some(&target),
    };

    let status = status(&rows[0], &place, NOW);

    assert_eq!(
        status.cause,
        Cause::NotMerged {
            workspace: "warm-otter".to_owned()
        }
    );
    assert_eq!(status.fix, Some(Fix::OpenWorkspace(workspace_id(1))));
}

#[test]
fn an_off_row_offers_its_switch_or_what_keeps_the_switch_from_working() {
    let off = linked(AutomationState::Off);
    assert_eq!(simply(&off, &runner()).cause, Cause::Off { blocked: None });
    assert_eq!(simply(&off, &runner()).fix, Some(Fix::Switch));

    let cases = [
        (Off::NoSelection, Away::NoMachine, Some(Fix::ChooseMachine)),
        (Off::Unreachable, Away::Unreachable, None),
        (Off::NeedsUpdate, Away::Outdated, None),
        (Off::Connecting, Away::Connecting, None),
        (
            Off::NoRepository,
            Away::NotCloned,
            Some(Fix::NewWorkspace(env(1))),
        ),
    ];
    for (why, away, fix) in cases {
        let status = simply(
            &off,
            &Runner {
                off: Some(why),
                ..runner()
            },
        );
        assert_eq!(
            status.cause,
            Cause::Off {
                blocked: Some((away, "studio".to_owned()))
            },
            "{why:?}"
        );
        assert_eq!(status.fix, fix, "{why:?}");
    }
}

#[test]
fn what_was_approved_and_changed_comes_before_every_machine_cause() {
    let away = Runner {
        off: Some(Off::Unreachable),
        ..runner()
    };

    for (state, cause) in [
        (AutomationState::Changed, Cause::Changed { command: false }),
        (AutomationState::LinksChanged, Cause::LinksChanged),
        (
            AutomationState::RepositoryChanged,
            Cause::RepositoryChanged(None),
        ),
    ] {
        let status = simply(&linked(state), &away);
        assert_eq!(status.cause, cause);
        assert_eq!(status.fix, Some(Fix::Switch));
    }
}

#[test]
fn a_row_that_is_on_says_the_machine_before_its_sources() {
    let on = noticing(
        linked(AutomationState::On),
        vec![PickupNotice::NotConnected {
            tracker: IssueSource::Linear,
        }],
    );
    let away = |off| Runner {
        off: Some(off),
        ..runner()
    };

    let status = simply(&on, &away(Off::NoSelection));
    assert_eq!(status.fix, Some(Fix::ChooseMachine));
    let status = simply(&on, &away(Off::Unreachable));
    assert_eq!(
        status.cause,
        Cause::Away {
            why: Away::Unreachable,
            machine: "studio".to_owned()
        }
    );
    let status = simply(&on, &away(Off::NeedsUpdate));
    assert_eq!(
        status.cause,
        Cause::Away {
            why: Away::Outdated,
            machine: "studio".to_owned()
        }
    );
}

#[test]
fn waiting_for_a_machine_offers_to_give_up_only_on_one_that_cannot_be_reached() {
    let on = linked(AutomationState::On);
    let stopping = Runner {
        stopping: vec!["ci-mac".to_owned()],
        ..runner()
    };
    let waited = |contact| Waited {
        scopes: Vec::new(),
        key: key(2),
        pick: pick(),
        name: "ci-mac".to_owned(),
        contact,
    };

    let reached = said(&on, &stopping, &[waited(Connection::Ready)], 0);
    let lost = said(&on, &stopping, &[waited(Connection::Unreachable)], 0);

    let cause = Cause::Waiting {
        machines: "ci-mac".to_owned(),
    };
    assert_eq!(reached.cause, cause);
    assert_eq!(reached.fix, None);
    assert_eq!(lost.cause, cause);
    assert_eq!(lost.fix, Some(Fix::GiveUp(waited(Connection::Unreachable))));
}

#[test]
fn a_repository_with_the_same_issues_elsewhere_stops_the_row_and_is_named() {
    let on = linked(AutomationState::On);
    let shared = Runner {
        held: Some(Held::SharedIssues {
            repository: "github.com/acme/api".to_owned(),
            machine: key(3),
            from: Box::new(TakesFrom::Forge {
                repository: "github.com/acme/website".to_owned(),
            }),
        }),
        shares_with: Some("build-box".to_owned()),
        ..runner()
    };

    let cause = simply(&on, &shared).cause;

    assert!(cause.stops());
    assert_eq!(
        cause,
        Cause::Held(Hold::SharedIssues {
            repository: "api".to_owned(),
            machine: "build-box".to_owned(),
        })
    );
}

#[test]
fn a_machine_that_cant_be_reached_stops_nothing_for_certain() {
    let away = |why| Cause::Away {
        why,
        machine: "studio".to_owned(),
    };

    assert!(!away(Away::Unreachable).stops());
    assert!(!away(Away::Connecting).stops());
    assert!(away(Away::NoMachine).stops());
    assert!(away(Away::NotCloned).stops());
}

#[test]
fn a_held_runner_sends_the_reader_to_runs_on_before_it_says_it_is_not_cloned() {
    let on = linked(AutomationState::On);
    let asked = Runner {
        held: Some(Held::Unasked),
        off: Some(Off::NoRepository),
        ..runner()
    };
    assert_eq!(simply(&on, &asked).cause, Cause::Held(Hold::Passing));
    assert!(!Cause::Held(Hold::Passing).stops());

    let cloneless = Runner {
        off: Some(Off::NoRepository),
        ..runner()
    };
    let status = simply(&on, &cloneless);
    assert_eq!(
        status.cause,
        Cause::Away {
            why: Away::NotCloned,
            machine: "studio".to_owned()
        }
    );
    assert_eq!(status.fix, Some(Fix::NewWorkspace(env(1))));
}

#[test]
fn a_pickup_with_no_source_left_says_what_would_give_it_one() {
    let mut unlinked = linked(AutomationState::On);
    unlinked.links.clear();
    unlinked.repository = Some(PickupRepository::Read { name: None });
    let signed_out = noticing(
        unlinked.clone(),
        vec![PickupNotice::NotConnected {
            tracker: IssueSource::Linear,
        }],
    );
    let status = simply(&signed_out, &runner());
    assert_eq!(
        status.cause,
        Cause::SignedOut {
            machine: "studio".to_owned(),
            tracker: IssueSource::Linear
        }
    );
    assert_eq!(status.fix, Some(Fix::Connect(env(1))));

    let forge = noticing(
        unlinked.clone(),
        vec![PickupNotice::Unread {
            tracker: IssueSource::Github,
            problem: SourceProblem::GhNotAuthenticated,
        }],
    );
    assert_eq!(
        simply(&forge, &runner()).fix,
        Some(Fix::SignIn("gh auth login".to_owned()))
    );

    let missing = noticing(
        unlinked.clone(),
        vec![PickupNotice::Unread {
            tracker: IssueSource::Github,
            problem: SourceProblem::GhMissing,
        }],
    );
    let status = simply(&missing, &runner());
    assert_eq!(
        status.cause,
        Cause::CliMissing {
            machine: "studio".to_owned(),
            tracker: IssueSource::Github
        }
    );
    assert_eq!(status.fix, Some(Fix::Install(env(1))));

    assert_eq!(simply(&unlinked, &runner()).cause, Cause::NoSource);
    assert_eq!(simply(&unlinked, &runner()).fix, Some(Fix::LinkIssues));

    let unknown = PickupNotice::UnknownLink {
        tracker: IssueSource::Linear,
        name: "Old site".to_owned(),
    };
    let broken = noticing(unlinked, vec![unknown.clone()]);
    let status = simply(&broken, &runner());
    assert_eq!(status.cause, Cause::Links(unknown));
    assert_eq!(status.fix, Some(Fix::EditInIssues));
}

#[test]
fn a_problem_beside_a_working_source_is_told_under_the_result() {
    let unknown = PickupNotice::UnknownLink {
        tracker: IssueSource::Linear,
        name: "Old site".to_owned(),
    };
    let on = noticing(linked(AutomationState::On), vec![unknown.clone()]);

    let status = simply(&on, &runner());

    assert_eq!(status.cause, Cause::NeverRan { next: None });
    assert_eq!(status.fix, Some(Fix::RunNow));
    assert_eq!(
        status.also,
        Some(Aside {
            cause: Cause::Links(unknown),
            fix: Some(Fix::EditInIssues)
        })
    );
}

#[test]
fn a_marker_no_tracker_has_is_fixed_in_the_dialog() {
    let on = noticing(
        linked(AutomationState::On),
        vec![PickupNotice::UnknownMarker {
            marker: "Ready for agent".to_owned(),
            trackers: vec![IssueSource::Linear],
        }],
    );

    let status = simply(&on, &runner());

    assert_eq!(
        status.cause,
        Cause::UnknownMarker {
            marker: "Ready for agent".to_owned()
        }
    );
    assert_eq!(status.fix, Some(Fix::Edit));
}

#[test]
fn failing_then_running_then_fine_each_say_the_latest_run() {
    let failing = having(
        linked(AutomationState::Failing),
        run(RunOutcome::Failed, 6 * 3_600_000, None),
    );
    let status = simply(&failing, &runner());
    assert_eq!(
        status.cause,
        Cause::Failed {
            run: Some((
                AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
                RunOutcome::Failed
            )),
            ago: 6 * 3_600_000,
            exit: Some(1),
            reason: None
        }
    );
    assert_eq!(status.fix, Some(Fix::ShowRun));

    let running = having(
        linked(AutomationState::On),
        run(RunOutcome::Running, 120_000, None),
    );
    assert_eq!(
        simply(&running, &runner()).cause,
        Cause::Running { span: 120_000 }
    );
    assert_eq!(simply(&running, &runner()).fix, None);

    let fine = having(
        linked(AutomationState::On),
        run(RunOutcome::Succeeded, 240_000, Some(2)),
    );
    let status = said(&fine, &runner(), &[], 1);
    assert_eq!(
        status.cause,
        Cause::Ran {
            ago: 240_000,
            ran: Ran::Started { started: 2, of: 2 },
            next: None
        }
    );
    assert_eq!(status.fix, Some(Fix::RunNow));

    let empty = having(
        linked(AutomationState::On),
        run(RunOutcome::Succeeded, 540_000, Some(0)),
    );
    assert!(matches!(
        simply(&empty, &runner()).cause,
        Cause::Ran {
            ran: Ran::NoneReady,
            ..
        }
    ));
}

#[test]
fn a_pickup_at_its_limit_says_so() {
    let on = linked(AutomationState::On);

    let status = said(&on, &runner(), &[], 2);

    assert_eq!(
        status.cause,
        Cause::AtLimit {
            active: 2,
            limit: 2
        }
    );
    assert_eq!(status.fix, None);
}

#[test]
fn a_command_has_no_source_to_lack() {
    let block = command("just audit", "24h");
    let on = list(vec![declared("audit", &block, AutomationState::On)], false);

    let status = simply(&on, &runner());

    assert_eq!(status.cause, Cause::NeverRan { next: None });
    assert_eq!(status.fix, Some(Fix::RunNow));
    assert_eq!(status.also, None);
}

#[test]
fn a_runner_that_was_never_heard_says_what_keeps_it_away() {
    let block = command("just audit", "24h");
    let on = list(vec![declared("audit", &block, AutomationState::On)], false);
    let rows = rows(&on, None);
    let away = Runner {
        off: Some(Off::Unreachable),
        ..runner()
    };
    let place = Place {
        runner: &away,
        list: None,
        waiting: &[],
        at_work: 0,
        forge_host: None,
        workspace: None,
    };

    let status = status(&rows[0], &place, NOW);

    assert_eq!(
        status.cause,
        Cause::Away {
            why: Away::Unreachable,
            machine: "studio".to_owned()
        }
    );
}

#[test]
fn unreadable_repository_blocks_the_page_and_both_row_kinds() {
    use crate::model::automation_machines::{
        self,
        page::{PageLine, runs_on},
        testing::fleet,
    };

    let machines = fleet()
        .into_iter()
        .map(|machine| {
            if machine.env == env(2) {
                let host = machine.host.map(|host| ensemblr_client::AutomationHost {
                    held: Some(Held::RepositoryUnreadable),
                    ..host
                });
                automation_machines::Machine { host, ..machine }
            } else {
                machine
            }
        })
        .collect::<Vec<_>>();
    let runner = automation_machines::runner(env(1), &machines, Some("repo"));
    assert_eq!(
        runs_on(env(1), &machines, &runner, Some("repo")).line,
        PageLine::RepositoryUnreadable {
            machine: "Studio".to_owned()
        }
    );
    for block in [command("just audit", "24h"), pickup("Ready", "/go", "15m")] {
        let on = list(
            vec![declared("implement", &block, AutomationState::Failing)],
            false,
        );
        assert_eq!(
            simply(&on, &runner),
            Status::of(
                Cause::Held(Hold::RepositoryUnreadable {
                    machine: "Studio".to_owned()
                }),
                None
            )
        );
    }
}

#[test]
fn unknown_work_names_the_holding_machine_on_the_page_and_both_row_kinds() {
    use crate::model::automation_machines::{
        self,
        page::{PageLine, runs_on},
        testing::fleet,
    };
    use ensemblr_core::fleet::automations::TakesFrom;

    let machines = fleet()
        .into_iter()
        .map(|machine| {
            if machine.env == env(2) {
                let host = machine.host.map(|host| ensemblr_client::AutomationHost {
                    held: Some(Held::SharedIssues {
                        repository: "Fix the login".to_owned(),
                        machine: key(3),
                        from: Box::new(TakesFrom::Forge {
                            repository: String::new(),
                        }),
                    }),
                    ..host
                });
                automation_machines::Machine { host, ..machine }
            } else {
                machine
            }
        })
        .collect::<Vec<_>>();
    let runner = automation_machines::runner(env(1), &machines, Some("repo"));
    let work = UnknownWork {
        machine: "build-box".to_owned(),
        workspace: "Fix the login".to_owned(),
    };
    assert_eq!(runner.held_by.as_ref(), Some(&work));
    assert_eq!(
        runs_on(env(1), &machines, &runner, Some("repo")).line,
        PageLine::UnknownWork(work.clone())
    );
    for block in [command("just audit", "24h"), pickup("Ready", "/go", "15m")] {
        let on = list(
            vec![declared("implement", &block, AutomationState::Failing)],
            false,
        );
        assert_eq!(
            simply(&on, &runner),
            Status::of(Cause::Held(Hold::UnknownWork(work.clone())), None)
        );
    }
}
