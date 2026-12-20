//! Plan Mode, AFK, the plan's review and the compute queue as plain data
//! (phase 11, Builder A): what the toggles, the review bar, the Plan card
//! and the queue's panel show, folded from the summaries, the open tab's
//! detail and the queue's feed.

use std::collections::HashMap;

use ensemblr_client::{JobState, JobView, SessionDetail, SessionState};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::plan::PlanState;
use ensemblr_core::queue::{JobId, JobOwner};

use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::model::workspaces::Store;

/// The lines a Plan card shows before Show more.
pub(crate) const CARD_LINES: usize = 12;

/// Where the open tab's plan stands, as the composer's header shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Review {
    /// It waits for the user's decision: the composer is locked.
    Pending {
        /// Its title; empty until the detail has it.
        title: String,
        /// The revision a decision answers; `None` until the detail has
        /// the waiting plan, while the decisions wait too.
        revision: Option<u32>,
    },
    /// The user asked for changes.
    Refining,
}

/// What the composer shows of the modes and the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ComposerModes {
    /// The tab's modes: its Session's, or a draft tab's.
    pub(crate) modes: SessionModes,
    /// The plan's review, while there is one.
    pub(crate) review: Option<Review>,
}

impl ComposerModes {
    /// The facts of `tab`: a Session's from its summary in `store` and its
    /// `detail`, a draft tab's from its draft. A plan waits while the
    /// Session says so (`AwaitingPlanReview`, what the commands go by);
    /// the detail names it and its revision once it holds the waiting plan.
    /// A refinement shows only while Plan Mode is on,
    /// as the agent's brief has it: a record a daemon left in `Refining`
    /// after Plan Mode went off shows nothing.
    pub(crate) fn of(
        tab: TabKey,
        store: &Store,
        drafts: &HashMap<TabKey, Draft>,
        detail: Option<&SessionDetail>,
    ) -> Self {
        let TabKey::Session(session) = tab else {
            return Self {
                modes: drafts
                    .get(&tab)
                    .map(|draft| draft.modes)
                    .unwrap_or_default(),
                review: None,
            };
        };
        let summary = store.sessions.get(&session);
        let modes = summary.map(|summary| summary.modes).unwrap_or_default();
        let plan = detail.and_then(|detail| detail.plan.as_ref());
        let review =
            if summary.is_some_and(|summary| summary.state == SessionState::AwaitingPlanReview) {
                Some(Review::Pending {
                    title: plan.map(|plan| plan.title.clone()).unwrap_or_default(),
                    revision: plan
                        .filter(|plan| plan.state == PlanState::Pending)
                        .map(|plan| plan.revision),
                })
            } else {
                plan.filter(|plan| modes.plan && plan.state == PlanState::Refining)
                    .map(|_| Review::Refining)
            };
        Self { modes, review }
    }
}

/// `markdown` without its first heading when that heading is the plan's
/// `title`: the card names it already.
pub(crate) fn body<'a>(markdown: &'a str, title: &str) -> &'a str {
    let text = markdown.trim_start();
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let heading = first.trim_start_matches('#');
    if heading.len() < first.len() && heading.trim() == title.trim() {
        rest.trim_start()
    } else {
        text
    }
}

/// `markdown`'s first [`CARD_LINES`] lines, when it has more: what a
/// collapsed Plan card shows.
pub(crate) fn clamped(markdown: &str) -> Option<&str> {
    let end = markdown
        .match_indices('\n')
        .nth(CARD_LINES - 1)
        .map(|(at, _)| at)?;
    let (head, rest) = markdown.split_at_checked(end)?;
    if rest.trim().is_empty() {
        return None;
    }
    let head = head.trim_end();
    // A cut that ends on a heading would show it with nothing under it.
    Some(
        head.rsplit_once('\n')
            .filter(|(_, last)| last.trim_start().starts_with('#'))
            .map_or(head, |(before, _)| before.trim_end()),
    )
}

/// Where a job of the queue stands, as its row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Waiting {
    /// It waits for a slot, at this place.
    Queued(u32),
    /// It runs, since this instant (ms since the Unix epoch).
    Running(i64),
}

/// One row of the queue's panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QueueRow {
    /// The job.
    pub(crate) id: JobId,
    /// Who it runs for: a Workspace, or a Project's automation.
    pub(crate) owner: JobOwner,
    /// What it is called.
    pub(crate) label: String,
    /// The command line it runs, without the whitespace around it; what the
    /// row's card shows whole.
    pub(crate) command: String,
    /// The command line exactly as it was queued: what Copy puts on the
    /// clipboard.
    pub(crate) command_line: String,
    /// Its Workspace's name, or `automation <Project>/<name>` for an
    /// automation's job, and nothing when the store doesn't know the
    /// Workspace; with the Machine's after it where the app has several.
    pub(crate) place: String,
    /// Where it stands.
    pub(crate) waiting: Waiting,
    /// Its log, relative to the worktree.
    pub(crate) log: String,
    /// Who queued it.
    pub(crate) queued_by: QueuedBy,
    /// When it was queued, in milliseconds since the Unix epoch.
    pub(crate) queued_at: i64,
}

/// Who put a job in the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QueuedBy {
    /// The user, from the app.
    You,
    /// A Session, by its name; `None` while it has none, or the store
    /// doesn't know it.
    Session(Option<String>),
    /// An automation of a Project, which owns no Workspace and has no Session.
    Automation,
}

/// What a job's row says it is for: its Workspace's name, or for an
/// automation's job `automation <Project>/<name>`, which names no Workspace
/// and links to none.
///
/// # Arguments
///
/// * `owner` - Who the job runs for.
/// * `store` - The summaries that name the Workspace or the Project.
///
/// Returns the text, empty when the store doesn't know a Workspace owner.
fn place(owner: &JobOwner, store: &Store) -> String {
    match owner {
        JobOwner::Workspace { workspace } => store
            .workspaces
            .get(workspace)
            .map(|workspace| workspace.name.to_string())
            .unwrap_or_default(),
        JobOwner::Automation {
            project,
            automation,
        } => crate::strings::automations::job_place(
            &store
                .project(*project)
                .map(|project| project.name.to_string())
                .unwrap_or_default(),
            automation.as_str(),
        ),
    }
}

/// The panel's rows: the running jobs first, by when they started, then
/// the queued ones by their place. Jobs that ended have left the queue. An
/// automation's job is titled from the catalogue; a Workspace job keeps the
/// label the user or the Session gave it.
///
/// # Arguments
///
/// * `jobs` - The daemon's jobs.
/// * `store` - The summaries that name each job's place and Session.
///
/// # Returns
///
/// The rows, in the order the panel shows them.
pub(crate) fn rows(jobs: &[JobView], store: &Store) -> Vec<QueueRow> {
    let mut rows: Vec<QueueRow> = jobs
        .iter()
        .filter_map(|job| {
            let waiting = match job.state {
                JobState::Queued { position } => Waiting::Queued(position),
                JobState::Running { started_at } => Waiting::Running(started_at),
                JobState::Exited { .. } | JobState::Cancelled => return None,
            };
            Some(QueueRow {
                id: job.id,
                owner: job.owner,
                label: match &job.owner {
                    JobOwner::Automation { automation, .. } => {
                        crate::strings::automations::job_title(automation.as_str())
                    }
                    JobOwner::Workspace { .. } => job.label.clone(),
                },
                command: job.command.trim().to_owned(),
                command_line: job.command.clone(),
                place: place(&job.owner, store),
                waiting,
                log: job.log.clone(),
                queued_by: job.session.map_or_else(
                    || match job.owner {
                        JobOwner::Automation { .. } => QueuedBy::Automation,
                        JobOwner::Workspace { .. } => QueuedBy::You,
                    },
                    |session| {
                        QueuedBy::Session(
                            store
                                .sessions
                                .get(&session)
                                .and_then(|summary| summary.name.clone())
                                .filter(|name| !name.trim().is_empty()),
                        )
                    },
                ),
                queued_at: job.queued_at,
            })
        })
        .collect();
    rows.sort_by_key(|row| match row.waiting {
        Waiting::Running(started_at) => (0, started_at),
        Waiting::Queued(position) => (1, i64::from(position)),
    });
    rows
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ensemblr_client::{JobState, JobView, SessionDetail, SessionState, SessionSummary};
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::plan::{PlanRecord, PlanState};
    use ensemblr_core::queue::{JobId, JobOwner};
    use ensemblr_core::{AutomationName, HarnessId, SessionId};

    use super::{CARD_LINES, ComposerModes, QueuedBy, Review, Waiting, body, clamped, rows};
    use crate::model::chat::TabKey;
    use crate::model::chat::draft::Draft;
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::{project, project_id, workspace_id};

    /// A Workspace job numbered `n` in `state`.
    ///
    /// # Arguments
    ///
    /// * `n` - A number its id and log path are made from.
    /// * `state` - Where it stands.
    ///
    /// # Returns
    ///
    /// The job.
    fn job(n: u128, state: JobState) -> JobView {
        JobView {
            id: JobId::from_uuid(uuid::Uuid::from_u128(n)),
            owner: JobOwner::Workspace {
                workspace: workspace_id(1),
            },
            session: None,
            label: format!("job {n}"),
            command: "cargo test".to_owned(),
            state,
            queued_at: 0,
            log: format!(".context/compute-queue/{n}.log"),
        }
    }

    #[test]
    fn running_jobs_come_first_and_ended_ones_leave() {
        let jobs = [
            job(1, JobState::Queued { position: 2 }),
            job(2, JobState::Exited { code: Some(0) }),
            job(3, JobState::Running { started_at: 50 }),
            job(4, JobState::Queued { position: 1 }),
            job(5, JobState::Cancelled),
        ];

        let shown: Vec<Waiting> = rows(&jobs, &Store::default())
            .into_iter()
            .map(|row| row.waiting)
            .collect();

        assert_eq!(
            shown,
            [Waiting::Running(50), Waiting::Queued(1), Waiting::Queued(2)]
        );
    }

    #[test]
    fn the_queue_panel_labels_an_automation_job() {
        let mut store = Store::default();
        store.projects.insert(project_id(1), project(1, "ensemblr"));
        let owner = JobOwner::Automation {
            project: project_id(1),
            automation: AutomationName::new("nightly").expect("a valid name"),
        };
        let jobs = [JobView {
            owner,
            ..job(1, JobState::Queued { position: 1 })
        }];

        let shown = rows(&jobs, &store);

        assert_eq!(shown[0].owner, owner);
        assert_eq!(shown[0].place, "automation ensemblr/nightly");
    }

    #[test]
    fn an_automation_jobs_title_comes_from_the_catalogue_not_the_daemons_label() {
        let owner = JobOwner::Automation {
            project: project_id(1),
            automation: AutomationName::new("nightly").expect("a valid name"),
        };
        let jobs = [JobView {
            owner,
            label: "automation ensemblr/nightly".to_owned(),
            ..job(1, JobState::Queued { position: 1 })
        }];

        let shown = rows(&jobs, &Store::default());

        assert_eq!(shown[0].label, "automation nightly");
    }

    #[test]
    fn a_workspace_jobs_label_is_kept_as_given() {
        let jobs = [job(7, JobState::Queued { position: 1 })];

        assert_eq!(rows(&jobs, &Store::default())[0].label, "job 7");
    }

    #[test]
    fn a_row_carries_its_jobs_command_whole_and_trimmed() {
        let command = "cargo clippy --all-targets &&\n  cargo nextest run";
        let jobs = [JobView {
            command: format!("\n  {command}  \n"),
            ..job(1, JobState::Queued { position: 1 })
        }];

        let shown = rows(&jobs, &Store::default());

        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].command, command);
        assert_eq!(shown[0].command_line, format!("\n  {command}  \n"));
    }

    #[test]
    fn a_job_with_no_command_has_an_empty_one() {
        let jobs = [JobView {
            command: "   ".to_owned(),
            ..job(1, JobState::Running { started_at: 5 })
        }];

        assert_eq!(rows(&jobs, &Store::default())[0].command, "");
    }

    #[test]
    fn a_row_says_who_queued_the_job_by_the_sessions_name() {
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(9));
        let mut store = Store::default();
        store.sessions.insert(
            session,
            SessionSummary {
                name: Some("Fix the login redirect".to_owned()),
                ..SessionSummary::new(
                    session,
                    workspace_id(1),
                    HarnessId::ClaudeCode,
                    None,
                    SessionState::Idle,
                )
            },
        );
        let by = |session| {
            let jobs = [JobView {
                session,
                queued_at: 77,
                ..job(1, JobState::Queued { position: 1 })
            }];
            let row = rows(&jobs, &store).remove(0);
            assert_eq!(row.queued_at, 77);
            row.queued_by
        };

        assert_eq!(by(None), QueuedBy::You);
        assert_eq!(
            by(Some(session)),
            QueuedBy::Session(Some("Fix the login redirect".to_owned()))
        );
        let unknown = SessionId::from_uuid(uuid::Uuid::from_u128(10));
        assert_eq!(by(Some(unknown)), QueuedBy::Session(None));
    }

    #[test]
    fn a_plan_waits_while_its_session_says_so() {
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(9));
        let mut store = Store::default();
        let summary = SessionSummary {
            modes: SessionModes {
                plan: true,
                afk: false,
            },
            ..SessionSummary::new(
                session,
                workspace_id(1),
                HarnessId::ClaudeCode,
                None,
                SessionState::AwaitingPlanReview,
            )
        };
        store.sessions.insert(session, summary.clone());
        let plan = |state| SessionDetail {
            plan: Some(PlanRecord {
                path: ".context/plans/p.md".to_owned(),
                title: "Parser".to_owned(),
                revision: 1,
                state,
            }),
            ..SessionDetail::default()
        };
        let tab = TabKey::Session(session);

        let pending = ComposerModes::of(
            tab,
            &store,
            &HashMap::new(),
            Some(&plan(PlanState::Pending)),
        );
        assert!(pending.modes.plan);
        assert_eq!(
            pending.review,
            Some(Review::Pending {
                title: "Parser".to_owned(),
                revision: Some(1),
            })
        );
        let unloaded = ComposerModes::of(tab, &store, &HashMap::new(), None);
        assert_eq!(
            unloaded.review,
            Some(Review::Pending {
                title: String::new(),
                revision: None,
            }),
            "no decision answers a plan the tab hasn't loaded"
        );

        store.sessions.insert(
            session,
            SessionSummary {
                state: SessionState::Idle,
                ..summary.clone()
            },
        );
        let refining = ComposerModes::of(
            tab,
            &store,
            &HashMap::new(),
            Some(&plan(PlanState::Refining)),
        );
        assert_eq!(refining.review, Some(Review::Refining));
        store.sessions.insert(
            session,
            SessionSummary {
                state: SessionState::Idle,
                modes: SessionModes::OFF,
                ..summary.clone()
            },
        );
        let planning_off = ComposerModes::of(
            tab,
            &store,
            &HashMap::new(),
            Some(&plan(PlanState::Refining)),
        );
        assert_eq!(
            planning_off.review, None,
            "a refinement left behind when Plan Mode went off shows nothing"
        );
        let approved = ComposerModes::of(
            tab,
            &store,
            &HashMap::new(),
            Some(&plan(PlanState::Approved)),
        );
        assert_eq!(approved.review, None);
    }

    #[test]
    fn a_draft_tabs_modes_are_its_drafts() {
        let tab = TabKey::Draft(3);
        let draft = Draft {
            modes: SessionModes {
                plan: false,
                afk: true,
            },
            ..Draft::default()
        };
        let drafts = HashMap::from([(tab, draft)]);

        let facts = ComposerModes::of(tab, &Store::default(), &drafts, None);

        assert!(facts.modes.afk);
        assert_eq!(facts.review, None);
    }

    #[test]
    fn the_card_drops_a_heading_that_repeats_its_title() {
        assert_eq!(body("# Parser\n\nSteps", "Parser"), "Steps");
        assert_eq!(body("## Parser\nSteps", " Parser "), "Steps");
        assert_eq!(body("# Lexer\nSteps", "Parser"), "# Lexer\nSteps");
        assert_eq!(body("Parser\nSteps", "Parser"), "Parser\nSteps");
    }

    #[test]
    fn a_long_plan_is_cut_at_its_twelfth_line() {
        let lines = |count: usize| {
            (1..=count)
                .map(|n| format!("line {n}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let (long, short) = (lines(20), lines(CARD_LINES));

        assert_eq!(
            clamped(&long).map(|text| text.lines().count()),
            Some(CARD_LINES)
        );
        assert_eq!(clamped(&short), None);
        assert_eq!(clamped("# Plan"), None);
        let heading_last = format!("{}\n## Risks\nmore\nmore", lines(11));
        assert_eq!(clamped(&heading_last), Some(lines(11).as_str()));
    }
}
