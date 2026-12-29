use ensemblr_client::{PickupNotice, RepositoryHost, RunOutcome};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::{AutomationName, AutomationRunId, EnvironmentId, ProjectId};
use uuid::Uuid;

use super::{CANT_RUN_HELD_MS, Heard, Kind, Notice, NoticeState};
use crate::model::automation_machines::testing::{env as machine_env, fleet, named};
use crate::model::automations::overview::{
    Group, Listed, Now, Repository, Standing, Watched, repositories,
};
use crate::model::automations::status::{Away, Cause, Hold};
use crate::model::automations::testing::{command, declared, list};

/// Environment number `n`.
fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(Uuid::from_u128(n))
}

/// Project number `n`.
fn project(n: u128) -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(n))
}

/// The automation name `text`.
fn name(text: &str) -> AutomationName {
    text.parse().expect("an automation name")
}

/// The origin of `website`.
const ORIGIN: &str = "github.com/studio/website";

/// `website` on Environment `at`, declaring one automation per name of
/// `names`, each standing as `standing`, ready when `ready`.
fn lines(at: u128, names: &[&str], standing: Standing, ready: bool) -> Repository {
    Repository {
        name: "website".to_owned(),
        key: Some(ORIGIN.to_owned()),
        env: env(at),
        project: project(at),
        runs_on: "Studio".to_owned(),
        runner: env(9),
        now: Now::Idle,
        latest: None,
        automations: names
            .iter()
            .map(|text| Watched {
                name: name(text),
                cause: Cause::NoSource,
                standing,
                ready,
            })
            .collect(),
    }
}

/// `implement` in `website`, standing as `standing`, ready when `ready`.
fn website(standing: Standing, ready: bool) -> Repository {
    lines(1, &["implement"], standing, ready)
}

/// The clone of `website` on Environment `at`, whose list declares `names`.
fn clone_of(at: u128, names: &[&str]) -> Heard {
    Heard {
        env: env(at),
        project: project(at),
        key: Some(ORIGIN.to_owned()),
        names: Some(names.iter().map(|text| name(text)).collect()),
    }
}

/// The first clone of `website`, declaring `names`.
fn heard(names: &[&str]) -> Vec<Heard> {
    vec![clone_of(1, names)]
}

/// The kinds `state` says of `website` standing so at `now`.
fn say(state: &mut NoticeState, standing: Standing, now: i64) -> Vec<Kind> {
    state
        .observe(&heard(&["implement"]), &[website(standing, false)], now)
        .into_iter()
        .map(|notice| notice.kind)
        .collect()
}

/// `state` as it reads back after a restart.
fn restarted(state: &NoticeState) -> NoticeState {
    let text = serde_json::to_string(state).expect("writes");
    serde_json::from_str(&text).expect("reads")
}

/// What is said and opened of each of `notices`.
fn told(notices: &[Notice]) -> Vec<(usize, bool)> {
    notices
        .iter()
        .map(|notice| (notice.count, notice.at.is_some()))
        .collect()
}

#[test]
fn cant_run_is_said_once_after_five_minutes() {
    let mut state = NoticeState::default();
    assert_eq!(say(&mut state, Standing::CantRun, 0), Vec::new());
    assert_eq!(state.wakes_at(), Some(CANT_RUN_HELD_MS));
    assert_eq!(
        say(&mut state, Standing::CantRun, CANT_RUN_HELD_MS - 1),
        Vec::new()
    );
    assert_eq!(
        say(&mut state, Standing::CantRun, CANT_RUN_HELD_MS),
        vec![Kind::CantRun(Cause::NoSource)]
    );
    assert_eq!(
        say(&mut state, Standing::CantRun, 10 * CANT_RUN_HELD_MS),
        Vec::new()
    );
    assert_eq!(state.wakes_at(), None);
}

#[test]
fn a_wait_alone_changes_nothing_that_is_saved() {
    let mut state = NoticeState::default();
    say(&mut state, Standing::Working, 0);
    let saved = state.saved().clone();

    say(&mut state, Standing::CantRun, 1);

    assert_eq!(state.saved(), &saved);
}

#[test]
fn a_cause_that_clears_within_five_minutes_is_never_said() {
    let mut state = NoticeState::default();
    say(&mut state, Standing::CantRun, 0);
    say(&mut state, Standing::Working, 1);
    assert_eq!(
        say(&mut state, Standing::CantRun, CANT_RUN_HELD_MS),
        Vec::new()
    );
}

#[test]
fn failing_is_said_at_once_and_only_again_after_it_worked() {
    let mut state = NoticeState::default();
    let steps = [
        (Standing::Failing, vec![Kind::Failing]),
        (Standing::Failing, Vec::new()),
        (Standing::Unheard, Vec::new()),
        (Standing::Failing, Vec::new()),
        (Standing::Working, Vec::new()),
        (Standing::Failing, vec![Kind::Failing]),
    ];

    for (at, (standing, said)) in (0..).zip(steps) {
        assert_eq!(say(&mut state, standing, at), said, "step {at}");
    }
}

#[test]
fn a_machine_asleep_overnight_says_nothing() {
    let mut state = NoticeState::default();
    say(&mut state, Standing::CantRun, 0);
    assert_eq!(say(&mut state, Standing::Unheard, 1), Vec::new());
    assert_eq!(state.wakes_at(), None);
    assert_eq!(
        say(&mut state, Standing::Unheard, 100 * CANT_RUN_HELD_MS),
        Vec::new()
    );
    assert_eq!(
        say(&mut state, Standing::CantRun, 101 * CANT_RUN_HELD_MS),
        Vec::new()
    );
}

#[test]
fn what_is_there_at_first_sight_is_never_announced_as_ready() {
    let mut state = NoticeState::default();
    let there = [website(Standing::Off, true)];
    assert_eq!(state.observe(&heard(&["implement"]), &there, 0), Vec::new());
}

#[test]
fn a_new_ready_automation_is_said_once() {
    let mut state = NoticeState::default();
    state.observe(&heard(&[]), &[], 0);
    let merged = [website(Standing::Off, true)];
    let said = state.observe(&heard(&["implement"]), &merged, 1);
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].kind, Kind::Ready);
    assert_eq!(
        state.observe(&heard(&["implement"]), &merged, 2),
        Vec::new()
    );
}

#[test]
fn a_new_name_that_is_off_waits_until_it_is_ready() {
    let mut state = NoticeState::default();
    state.observe(&heard(&[]), &[], 0);
    let blocked = [website(Standing::Off, false)];
    assert_eq!(
        state.observe(&heard(&["implement"]), &blocked, 1),
        Vec::new()
    );
    let free = [website(Standing::Off, true)];
    assert_eq!(state.observe(&heard(&["implement"]), &free, 2).len(), 1);
}

#[test]
fn a_name_removed_and_merged_again_is_new() {
    let mut state = NoticeState::default();
    let ready = [website(Standing::Off, true)];
    state.observe(&heard(&["implement"]), &ready, 0);
    state.observe(&heard(&[]), &[], 1);
    assert_eq!(state.observe(&heard(&["implement"]), &ready, 2).len(), 1);
}

#[test]
fn a_repository_never_read_before_announces_nothing_it_declares_already() {
    let mut state = NoticeState::default();
    let unread = Heard {
        names: None,
        ..clone_of(1, &[])
    };
    state.observe(&[unread], &[], 0);
    let ready = [website(Standing::Off, true)];

    assert_eq!(state.observe(&heard(&["implement"]), &ready, 1), Vec::new());
}

#[test]
fn a_moved_repository_is_not_announced_as_ready_again() {
    let mut state = NoticeState::default();
    let both = [clone_of(1, &[]), clone_of(3, &[])];
    state.observe(&both, &[], 0);
    let merged = [clone_of(1, &["implement"]), clone_of(3, &["implement"])];
    let at_studio = [website(Standing::Off, true)];
    assert_eq!(state.observe(&merged, &at_studio, 1).len(), 1);

    let mut state = restarted(&state);
    let at_build_box = [lines(3, &["implement"], Standing::Off, true)];

    assert_eq!(state.observe(&merged, &at_build_box, 2), Vec::new());
}

#[test]
fn a_name_no_heard_clone_declares_is_not_announced() {
    let mut state = NoticeState::default();
    state.observe(&heard(&[]), &[], 0);
    let ready = [website(Standing::Off, true)];

    assert_eq!(state.observe(&heard(&[]), &ready, 1), Vec::new());
}

#[test]
fn a_list_that_cant_be_read_forgets_nothing() {
    let mut state = NoticeState::default();
    state.observe(&heard(&[]), &[], 0);
    assert_eq!(say(&mut state, Standing::Failing, 1), vec![Kind::Failing]);
    let unreadable = Heard {
        names: None,
        ..clone_of(1, &[])
    };

    state.observe(&[unreadable], &[], 2);

    assert_eq!(say(&mut state, Standing::Failing, 4), Vec::new());
    let ready = [website(Standing::Off, true)];
    assert_eq!(state.observe(&heard(&["implement"]), &ready, 5), Vec::new());
}

#[test]
fn a_restart_keeps_what_was_said() {
    let mut state = NoticeState::default();
    say(&mut state, Standing::Failing, 0);
    let mut after = restarted(&state);
    assert_eq!(say(&mut after, Standing::Failing, 1), Vec::new());
}

#[test]
fn what_an_earlier_shape_saved_reads_as_nothing() {
    let old = r#"{"environments":["a"],"projects":{"a/b":{"known":["implement"],"told":{}}}}"#;

    let read: NoticeState = serde_json::from_str(old).expect("reads");

    assert_eq!(read, NoticeState::default());
}

/// The Machine being signed out of Linear.
fn signed_out() -> Cause {
    Cause::SignedOut {
        machine: "studio".to_owned(),
        tracker: IssueSource::Linear,
    }
}

/// `line` with every automation as it is for `cause`.
fn for_cause(mut line: Repository, cause: &Cause) -> Repository {
    for watched in &mut line.automations {
        watched.cause = cause.clone();
    }
    line
}

#[test]
fn several_automations_of_one_repository_are_one_notice_that_opens_it() {
    let names = ["explore", "implement", "triage"];
    let mut state = NoticeState::default();
    state.observe(&heard(&[]), &[], 0);
    let ready = [lines(1, &names, Standing::Off, true)];

    assert_eq!(told(&state.observe(&heard(&names), &ready, 1)), [(3, true)]);

    let cant = [lines(1, &names, Standing::CantRun, false)];
    state.observe(&heard(&names), &cant, 2);
    let said = state.observe(&heard(&names), &cant, 2 + CANT_RUN_HELD_MS);
    assert_eq!(told(&said), [(3, true)]);
}

#[test]
fn one_cause_in_two_repositories_is_one_notice_that_opens_the_overview() {
    let mut state = NoticeState::default();
    let clones = [
        clone_of(1, &["implement"]),
        Heard {
            key: Some("github.com/studio/shop".to_owned()),
            ..clone_of(2, &["implement"])
        },
    ];
    let shop = Repository {
        name: "shop".to_owned(),
        key: Some("github.com/studio/shop".to_owned()),
        ..lines(2, &["implement"], Standing::CantRun, false)
    };
    let cant = [website(Standing::CantRun, false), shop].map(|line| for_cause(line, &signed_out()));
    state.observe(&clones, &cant, 0);

    let said = state.observe(&clones, &cant, CANT_RUN_HELD_MS);

    assert_eq!(told(&said), [(2, false)]);
}

#[test]
fn failures_of_one_repository_in_one_look_are_one_notice_and_a_later_one_another() {
    assert_eq!(
        said_together(Standing::Failing, &failed(1, RunOutcome::Failed)),
        [(2, true)]
    );
    assert_eq!(
        said_after(Standing::Failing, &failed(1, RunOutcome::Failed)),
        [(1, true)]
    );
}

/// Run `n` having come to `outcome`, on an automation that is failing.
fn failed(n: u128, outcome: RunOutcome) -> Cause {
    Cause::Failed {
        ago: 1,
        exit: None,
        reason: None,
        run: Some((AutomationRunId::from_uuid(Uuid::from_u128(n)), outcome)),
    }
}

#[test]
fn a_fetch_that_failed_is_said_once_a_second_run_in_a_row_failed_to_fetch() {
    use RunOutcome::{Failed, FetchFailed, Running};

    let steps = |steps: &[(u128, RunOutcome)]| -> Vec<Vec<Kind>> {
        let mut state = NoticeState::default();
        (0..)
            .zip(steps)
            .map(|(now, (n, outcome))| {
                let line = for_cause(website(Standing::Failing, false), &failed(*n, *outcome));
                state = restarted(&state);
                let said = state.observe(&heard(&["implement"]), &[line], now);
                said.into_iter().map(|notice| notice.kind).collect()
            })
            .collect()
    };

    let nothing = Vec::new;
    assert_eq!(
        steps(&[
            (1, FetchFailed),
            (1, FetchFailed),
            (2, Running),
            (3, FetchFailed),
            (4, FetchFailed)
        ]),
        [
            nothing(),
            nothing(),
            nothing(),
            vec![Kind::FetchFailed],
            nothing()
        ]
    );
    assert_eq!(
        steps(&[(1, FetchFailed), (2, Failed), (3, FetchFailed)]),
        [nothing(), vec![Kind::Failing], nothing()]
    );
    assert_eq!(
        steps(&[(1, Failed), (2, FetchFailed), (3, Failed), (4, FetchFailed)]),
        [vec![Kind::Failing], nothing(), nothing(), nothing()],
        "a run between them fetched, said of already or not"
    );
}

#[test]
fn only_the_last_failed_fetch_is_kept() {
    let mut state = NoticeState::default();
    for run in 0..5 {
        let cause = failed(run, RunOutcome::FetchFailed);
        let line = for_cause(website(Standing::Failing, false), &cause);
        state.observe(&heard(&["implement"]), &[line], 0);
    }

    let text = serde_json::to_string(state.saved()).expect("writes");
    assert_eq!(text.matches(super::FETCH_FAILED_ONCE).count(), 1, "{text}");
}

/// What `state` says at `now` of `website`, whose runner is away as `why`.
fn say_away(state: &mut NoticeState, why: Away, now: i64) -> Vec<Kind> {
    let cause = Cause::Away {
        why,
        machine: "Studio".to_owned(),
    };
    let line = for_cause(website(Standing::CantRun, false), &cause);
    let said = state.observe(&heard(&["implement"]), &[line], now);
    said.into_iter().map(|notice| notice.kind).collect()
}

#[test]
fn no_machine_chosen_and_no_clone_on_the_chosen_one_are_each_said() {
    for (first, then) in [
        (Away::NoMachine, Away::NotCloned),
        (Away::NotCloned, Away::NoMachine),
    ] {
        let mut state = NoticeState::default();
        say_away(&mut state, first, 0);
        let said = say_away(&mut state, first, CANT_RUN_HELD_MS);
        assert_eq!(said.len(), 1, "{first:?}");

        let mut state = restarted(&state);
        say_away(&mut state, then, 2 * CANT_RUN_HELD_MS);
        let said = say_away(&mut state, then, 3 * CANT_RUN_HELD_MS);
        assert_eq!(said.len(), 1, "{then:?}");
    }
}

#[test]
fn a_machine_that_wakes_without_a_network_each_morning_says_nothing() {
    let mut state = NoticeState::default();
    for day in 0..5 {
        let cause = failed(u128::try_from(day).unwrap(), RunOutcome::FetchFailed);
        let line = for_cause(website(Standing::Failing, false), &cause);
        let said = state.observe(&heard(&["implement"]), &[line], 2 * day);
        assert_eq!(said, Vec::new());
        say(&mut state, Standing::Working, 2 * day + 1);
    }
}

/// What `website` on build-box says when its Machine holds it for `held`,
/// after `state`, read back from a restart, saw it for five minutes.
fn held_for(state: &NoticeState, held: &Held) -> Vec<Kind> {
    let block = command("just triage", "1h");
    let mut triage = list(vec![declared("triage", &block, AutomationState::On)], false);
    triage.project = crate::model::automation_machines::testing::project(3);
    let mut machines = fleet();
    for machine in &mut machines {
        machine.host.as_mut().expect("a host").repositories = vec![RepositoryHost {
            repository: ORIGIN.to_owned(),
            selected: Some(named(3, "build-box")),
            follows: false,
            stopping: Vec::new(),
            held: Some(held.clone()),
        }];
    }
    let group = Group {
        key: Some(ORIGIN.to_owned()),
        pane: machine_env(1),
        machines,
        lists: vec![Listed {
            env: machine_env(3),
            name: "website".to_owned(),
            list: &triage,
            at_work: 0,
        }],
    };
    let clones = [Heard {
        env: machine_env(3),
        project: triage.project,
        ..clone_of(3, &["triage"])
    }];
    let mut state = restarted(state);
    state.observe(&clones, &repositories(&group, 0), 0);
    state
        .observe(
            &clones,
            &repositories(&group, CANT_RUN_HELD_MS),
            CANT_RUN_HELD_MS,
        )
        .into_iter()
        .map(|notice| notice.kind)
        .collect()
}

#[test]
fn a_real_lasting_hold_is_said_and_a_passing_one_is_not() {
    let state = NoticeState::default();

    assert_eq!(
        held_for(&state, &Held::RepositoryUnreadable),
        [Kind::CantRun(Cause::Held(Hold::RepositoryUnreadable {
            machine: "build-box".to_owned()
        }))]
    );
    assert_eq!(held_for(&state, &Held::Unasked), Vec::new());
    assert_eq!(held_for(&state, &Held::Leaving), Vec::new());
}

/// The clone of `shop` on Environment 2, and its line, unable to run for
/// `cause` on Environment `runner`.
fn shop(runner: u128, cause: Cause) -> (Heard, Repository) {
    let key = Some("github.com/studio/shop".to_owned());
    let mut line = lines(2, &["implement"], Standing::CantRun, false);
    line.automations[0].cause = cause;
    let heard = Heard {
        key: key.clone(),
        ..clone_of(2, &["implement"])
    };
    let line = Repository {
        name: "shop".to_owned(),
        key,
        runner: env(runner),
        ..line
    };
    (heard, line)
}

/// What is said of `shop`, unable to run for `cause` on `runner` two minutes
/// after `website` was for `first`, whose own notice was said already.
fn said_later(first: &Cause, runner: u128, cause: Cause) -> Vec<(usize, bool)> {
    let mut state = NoticeState::default();
    let (clone, line) = shop(runner, cause);
    let clones = [clone_of(1, &["implement"]), clone];
    let first = for_cause(website(Standing::CantRun, false), first);
    state.observe(&clones, std::slice::from_ref(&first), 0);
    let both = [first, line];
    state.observe(&clones, &both, 120_000);
    let said = state.observe(&clones, &both, CANT_RUN_HELD_MS);
    assert_eq!(told(&said), [(1, true)]);
    told(&state.observe(&clones, &both, 120_000 + CANT_RUN_HELD_MS))
}

#[test]
fn a_cause_told_of_one_automation_is_not_said_again_of_another_on_that_machine() {
    let chosen = Cause::Away {
        why: Away::NoMachine,
        machine: "studio".to_owned(),
    };
    for cause in [signed_out(), chosen] {
        assert_eq!(said_later(&cause, 9, cause.clone()), []);
    }
    let other = Cause::UnknownMarker {
        marker: "Ready".to_owned(),
    };
    assert_eq!(said_later(&signed_out(), 9, other), [(1, true)]);
}

#[test]
fn a_cause_of_the_repository_is_said_of_each_repository_on_a_machine() {
    let unreadable = PickupNotice::LinksUnreadable {
        tracker: IssueSource::Linear,
    };
    let held = Hold::RepositoryUnreadable {
        machine: "studio".to_owned(),
    };
    for cause in [Cause::NoSource, Cause::Links(unreadable), Cause::Held(held)] {
        assert_eq!(
            said_later(&cause, 9, cause.clone()),
            [(1, true)],
            "{cause:?}"
        );
    }
    let mut state = NoticeState::default();
    let mut said = Vec::new();
    for (n, now) in [(1, 0), (2, 1)] {
        let cause = failed(n, RunOutcome::FetchFailed);
        let (clone, line) = shop(9, cause.clone());
        let lines = [website(Standing::Failing, false), line].map(|line| {
            let line = for_cause(line, &cause);
            let automations = line.automations.into_iter().map(|one| Watched {
                standing: Standing::Failing,
                ..one
            });
            Repository {
                automations: automations.collect(),
                ..line
            }
        });
        said = state.observe(&[clone_of(1, &["implement"]), clone], &lines, now);
    }
    assert_eq!(told(&said), [(1, true), (1, true)]);
}

/// `explore` and `implement` of `website`, each as `standing` for `cause`.
fn both(standing: Standing, cause: &Cause) -> Repository {
    for_cause(lines(1, &["explore", "implement"], standing, false), cause)
}

/// What is said of `explore` and `implement`, which stop together for `cause`.
fn said_together(standing: Standing, cause: &Cause) -> Vec<(usize, bool)> {
    let clones = heard(&["explore", "implement"]);
    let line = [both(standing, cause)];
    let mut state = NoticeState::default();
    let mut said = state.observe(&clones, &line, 0);
    said.extend(state.observe(&clones, &line, CANT_RUN_HELD_MS));
    told(&said)
}

/// What is said of `implement` once it stops for `cause`, as `explore` did and
/// was said to before.
fn said_after(standing: Standing, cause: &Cause) -> Vec<(usize, bool)> {
    let clones = heard(&["explore", "implement"]);
    let mut first = both(standing, cause);
    first.automations[1].standing = Standing::Working;
    let mut state = NoticeState::default();
    let first = [first];
    state.observe(&clones, &first, 0);
    state.observe(&clones, &first, CANT_RUN_HELD_MS);
    let line = [both(standing, cause)];
    let mut said = state.observe(&clones, &line, CANT_RUN_HELD_MS);
    said.extend(state.observe(&clones, &line, 2 * CANT_RUN_HELD_MS));
    told(&said)
}

#[test]
fn a_cause_of_the_machine_or_the_repository_is_said_once_for_all() {
    let missing = Cause::CliMissing {
        machine: "studio".to_owned(),
        tracker: IssueSource::Github,
    };
    for cause in [signed_out(), missing, Cause::NoSource] {
        let standing = Standing::CantRun;
        assert_eq!(said_together(standing, &cause), [(2, true)], "{cause:?}");
        assert_eq!(said_after(standing, &cause), [], "{cause:?}");
    }
    let clones = heard(&["explore", "implement"]);
    let mut state = NoticeState::default();
    let mut said = Vec::new();
    for (n, now) in [(1, 0), (2, 1)] {
        let line = both(Standing::Failing, &failed(n, RunOutcome::FetchFailed));
        said = state.observe(&clones, &[line], now);
    }
    assert_eq!(told(&said), [(2, true)]);
}

#[test]
fn a_cause_of_the_automation_itself_is_said_of_each() {
    let marker = "Ready".to_owned();
    for cause in [
        Cause::Changed { command: false },
        Cause::LinksChanged,
        Cause::RepositoryChanged(None),
        Cause::UnknownMarker { marker },
    ] {
        let together = said_together(Standing::CantRun, &cause);
        assert_eq!(together, [(1, true), (1, true)], "{cause:?}");
        let after = said_after(Standing::CantRun, &cause);
        assert_eq!(after, [(1, true)], "{cause:?}");
    }
}

#[test]
fn two_machines_of_one_name_are_told_apart() {
    assert_eq!(said_later(&signed_out(), 8, signed_out()), [(1, true)]);
    let mut state = NoticeState::default();
    let (clone, line) = shop(8, signed_out());
    let clones = [clone_of(1, &["implement"]), clone];
    let both = [
        for_cause(website(Standing::CantRun, false), &signed_out()),
        line,
    ];
    state.observe(&clones, &both, 0);

    let said = state.observe(&clones, &both, CANT_RUN_HELD_MS);

    assert_eq!(told(&said), [(1, true), (1, true)]);
}

#[test]
fn a_second_tracker_signed_out_or_another_hold_is_said_too() {
    let signed_out = |tracker| Cause::SignedOut {
        machine: "Studio".to_owned(),
        tracker,
    };
    let causes = [
        signed_out(IssueSource::Linear),
        signed_out(IssueSource::Kaneo),
        Cause::Held(Hold::TurnedAway {
            machine: "Studio".to_owned(),
            by: vec!["build-box".to_owned()],
        }),
        Cause::Held(Hold::SharedIssues {
            repository: "shop".to_owned(),
            machine: "build-box".to_owned(),
        }),
        Cause::Links(PickupNotice::LinksUnreadable {
            tracker: IssueSource::Linear,
        }),
        Cause::Links(PickupNotice::UnknownLink {
            tracker: IssueSource::Kaneo,
            name: "Website".to_owned(),
        }),
    ];
    let mut state = NoticeState::default();
    let mut now = 0;
    for cause in causes {
        let mut line = website(Standing::CantRun, false);
        line.automations[0].cause = cause.clone();
        let line = [line];
        state = restarted(&state);
        state.observe(&heard(&["implement"]), &line, now);
        now += CANT_RUN_HELD_MS;

        let said = state.observe(&heard(&["implement"]), &line, now);

        assert_eq!(said.len(), 1, "{cause:?}");
    }
}

#[test]
fn a_project_that_is_gone_is_forgotten_and_a_machine_that_is_away_is_not() {
    let mut state = NoticeState::default();
    let old = Heard {
        project: project(7),
        ..clone_of(1, &["audit"])
    };
    say(&mut state, Standing::Failing, 0);
    let before = state.saved().clone();
    state.observe(&[clone_of(1, &["implement"]), old], &[], 1);
    assert_ne!(state.saved(), &before);

    state.observe(&heard(&["implement"]), &[], 2);
    assert_eq!(state.saved(), &before);

    state.observe(&[], &[], 3);
    assert_eq!(state.saved(), &before);
}
