//! An automation's earlier runs as the runs dialog shows them: by day, with
//! the pickup runs that found nothing folded into one line, and the issues a
//! run left out grouped by why.

use chrono::{DateTime, NaiveDate, TimeZone};
use ensemblr_client::{
    AutomationRunView, Failure, LeftOut, LeftOutReason, PickupIssue, RunOutcome,
};

/// One line of a day: a run, or two or more runs in a row that found nothing,
/// `newest` and `oldest` being when the first and last of them started.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Entry<'a> {
    Run(&'a AutomationRunView),
    Empty {
        newest: i64,
        oldest: i64,
        count: usize,
    },
}

/// The runs of one day, newest first.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Day<'a> {
    pub(crate) date: NaiveDate,
    pub(crate) entries: Vec<Entry<'a>>,
}

/// When `run` started, or was recorded when it never did, in milliseconds since
/// the Unix epoch.
pub(crate) fn began(run: &AutomationRunView) -> i64 {
    run.started_at.unwrap_or(run.queued_at)
}

/// Whether `run` looked for issues, found none and has nothing else to say:
/// an archive check has its reason, so it keeps a line of its own.
fn found_nothing(run: &AutomationRunView) -> bool {
    run.outcome == RunOutcome::Succeeded
        && run.reason.is_none()
        && run.pickup.as_ref().is_some_and(|report| {
            report.started.is_empty()
                && report.left_out.is_empty()
                && report.more_left_out == 0
                && report.notices.is_empty()
        })
}

/// `runs`, newest first as the daemon lists them, by the day each began in
/// `zone`, the empty ones next to each other folded.
pub(crate) fn days<'a, Zone: TimeZone>(runs: &'a [AutomationRunView], zone: &Zone) -> Vec<Day<'a>> {
    let date = |run: &AutomationRunView| {
        DateTime::from_timestamp_millis(began(run))
            .map(|at| at.with_timezone(zone).date_naive())
            .unwrap_or_default()
    };
    runs.chunk_by(|one, next| date(one) == date(next))
        .map(|day| Day {
            date: day.first().map(date).unwrap_or_default(),
            entries: day
                .chunk_by(|one, next| found_nothing(one) && found_nothing(next))
                .map(entry)
                .collect(),
        })
        .collect()
}

/// The line of `together`: runs that fold, or the one run alone.
fn entry(together: &[AutomationRunView]) -> Entry<'_> {
    match together {
        [one] => Entry::Run(one),
        many => Entry::Empty {
            newest: many.first().map_or(0, began),
            oldest: many.last().map_or(0, began),
            count: many.len(),
        },
    }
}

/// The most issues one reason of a run's record names.
pub(crate) const SHOWN_PER_REASON: usize = 20;

/// Why a run left an issue out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Why<'a> {
    Taken,
    OverLimit,
    NotCreated(&'a Failure),
    Interrupted,
}

/// The issues a run left out for one reason.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LeftGroup<'a> {
    pub(crate) why: Why<'a>,
    /// The first [`SHOWN_PER_REASON`] of them.
    pub(crate) issues: Vec<&'a PickupIssue>,
    /// How many more there are.
    pub(crate) more: usize,
}

/// The issues of `left_out` by reason: taken, over the limit, each failure,
/// then interrupted.
pub(crate) fn left_groups(left_out: &[LeftOut]) -> Vec<LeftGroup<'_>> {
    let mut found: Vec<(Why<'_>, Vec<&PickupIssue>)> = Vec::new();
    for left in left_out {
        let why = match &left.reason {
            LeftOutReason::Taken { .. } => Why::Taken,
            LeftOutReason::OverLimit => Why::OverLimit,
            LeftOutReason::NotCreated { failure } => Why::NotCreated(failure),
            LeftOutReason::Interrupted => Why::Interrupted,
        };
        match found.iter_mut().find(|(held, _)| *held == why) {
            Some((_, issues)) => issues.push(&left.issue),
            None => found.push((why, vec![&left.issue])),
        }
    }
    found.sort_by_key(|(why, _)| rank(why));
    found
        .into_iter()
        .map(|(why, mut issues)| {
            let more = issues.len().saturating_sub(SHOWN_PER_REASON);
            issues.truncate(SHOWN_PER_REASON);
            LeftGroup { why, issues, more }
        })
        .collect()
}

/// Where a reason's group goes.
const fn rank(why: &Why<'_>) -> u8 {
    match why {
        Why::Taken => 0,
        Why::OverLimit => 1,
        Why::NotCreated(_) => 2,
        Why::Interrupted => 3,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{
        AutomationRunView, LeftOut, LeftOutReason, PickedUp, PickedUpState, PickupIssue,
        PickupReport, RunOutcome,
    };
    use ensemblr_core::automation::interval::Cause;
    use ensemblr_core::integrations::IssueSource;
    use ensemblr_core::{AutomationRunId, SessionId, WorkspaceId};

    use crate::model::automations::testing::name;

    use super::{Entry, SHOWN_PER_REASON, Why, days, left_groups};

    /// Midnight of 2 January 1970 an hour east of UTC, in milliseconds.
    const MIDNIGHT: i64 = 23 * 60 * 60 * 1_000;

    /// A pickup run that began `at`, with `started` issues or none.
    fn run(at: i64, started: usize) -> AutomationRunView {
        let picked = PickedUp {
            issue: PickupIssue {
                source: IssueSource::Linear,
                identifier: "WEB-1".to_owned(),
                url: "https://linear.app/acme/issue/WEB-1".to_owned(),
            },
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(1)),
            session: SessionId::from_uuid(uuid::Uuid::from_u128(2)),
            state: PickedUpState::Started,
        };
        AutomationRunView {
            id: AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
            automation: name("implement"),
            cause: Cause::Interval,
            outcome: RunOutcome::Succeeded,
            queued_at: at,
            started_at: Some(at),
            ended_at: Some(at),
            exit_code: None,
            reason: None,
            pickup: Some(PickupReport {
                marker: "Ready for agent".to_owned(),
                started: std::iter::repeat_n(picked, started).collect(),
                left_out: Vec::new(),
                more_left_out: 0,
                notices: Vec::new(),
            }),
        }
    }

    #[test]
    fn empty_runs_fold_and_days_split_at_local_midnight() {
        let zone = chrono::FixedOffset::east_opt(3_600).expect("an offset");
        let runs = [
            run(MIDNIGHT + 9_000, 2),
            run(MIDNIGHT + 8_000, 0),
            run(MIDNIGHT + 2_000, 0),
            run(MIDNIGHT + 1_000, 0),
            run(MIDNIGHT - 1_000, 0),
        ];

        let days = days(&runs, &zone);

        assert_eq!(days.len(), 2);
        assert_eq!(
            days[0].entries,
            [
                Entry::Run(&runs[0]),
                Entry::Empty {
                    newest: MIDNIGHT + 8_000,
                    oldest: MIDNIGHT + 1_000,
                    count: 3
                }
            ]
        );
        assert_eq!(days[1].entries, [Entry::Run(&runs[4])]);
        assert_eq!(days[1].date.succ_opt(), Some(days[0].date));
    }

    #[test]
    fn an_archive_check_is_never_folded_into_the_empty_runs() {
        let check = AutomationRunView {
            reason: Some(ensemblr_client::ARCHIVE_CHECK_REASON.to_owned()),
            ..run(MIDNIGHT + 3_000, 0)
        };
        let runs = [
            run(MIDNIGHT + 5_000, 0),
            run(MIDNIGHT + 4_000, 0),
            check,
            run(MIDNIGHT + 2_000, 0),
            run(MIDNIGHT + 1_000, 0),
        ];

        let days = days(&runs, &chrono::Utc);

        let empty = |newest, oldest| Entry::Empty {
            newest,
            oldest,
            count: 2,
        };
        assert_eq!(
            days[0].entries,
            [
                empty(MIDNIGHT + 5_000, MIDNIGHT + 4_000),
                Entry::Run(&runs[2]),
                empty(MIDNIGHT + 2_000, MIDNIGHT + 1_000),
            ]
        );
    }

    #[test]
    fn left_out_issues_are_grouped_by_reason() {
        let issue = |number: u32| PickupIssue {
            source: IssueSource::Linear,
            identifier: format!("WEB-{number}"),
            url: format!("https://linear.app/acme/issue/WEB-{number}"),
        };
        let left = |number, reason| LeftOut {
            issue: issue(number),
            reason,
        };
        let taken = || LeftOutReason::Taken {
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(1)),
        };
        let mut all: Vec<LeftOut> = vec![left(1, LeftOutReason::OverLimit)];
        all.extend((2..=25).map(|number| left(number, taken())));
        all.push(left(26, LeftOutReason::Interrupted));

        let groups = left_groups(&all);

        let why: Vec<&Why<'_>> = groups.iter().map(|group| &group.why).collect();
        assert_eq!(why, [&Why::Taken, &Why::OverLimit, &Why::Interrupted]);
        assert_eq!(groups[0].issues.len(), SHOWN_PER_REASON);
        assert_eq!(groups[0].more, 4);
        assert_eq!(groups[1].more, 0);
    }
}
