//! The Backlog worked out from the cache (plan §2.6): GitHub's rows and
//! Linear's unstarted issues, each with the Projects that take it, less
//! this Machine's dismissals and the issues a live Workspace came from,
//! and where each source stands. A delta against the last one is what the
//! feed sends.

use std::collections::{BTreeSet, HashMap, HashSet};

use ensemblr_core::forge::ForgeIssue;
use ensemblr_core::integrations::{
    IssueLink, IssueState, LinkKind, TeamRef, TrackerIssue, TrackerKey, takers,
};
use ensemblr_core::{Lifecycle, ProjectId, Source, Tracker};
use ensemblr_protocol::{IntegrationsNotice, SourceFreshness, TrackerSource};

use super::github::{GhIssue, known_repo};
use super::store::{self, GithubRow, SourceRow};
use crate::integrations::links::{self, Links};
use crate::integrations::{feed, tracker::TrackerRegistry};
use crate::shared::Shared;
use crate::state::lock;

/// The Backlog at one moment.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    /// Every Tracker issue on it, by key.
    pub(crate) issues: HashMap<TrackerKey, TrackerIssue>,
    /// Every source.
    pub(crate) freshness: Vec<SourceFreshness>,
}

impl Snapshot {
    /// Its issues, newest updated first.
    pub(crate) fn issues(&self) -> Vec<TrackerIssue> {
        let mut issues: Vec<TrackerIssue> = self.issues.values().cloned().collect();
        issues.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| a.identifier.cmp(&b.identifier))
        });
        issues
    }
}

/// What changed between two snapshots.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Delta {
    /// Issues new or changed.
    pub(crate) upserts: Vec<TrackerIssue>,
    /// Issues gone.
    pub(crate) removed: Vec<TrackerKey>,
    /// Every source, when the set or any standing changed: the complete list
    /// replaces the follower's, so a source that went is gone from it.
    pub(crate) freshness: Option<Vec<SourceFreshness>>,
}

impl Delta {
    /// Whether nothing changed.
    pub(crate) fn is_empty(&self) -> bool {
        self.upserts.is_empty() && self.removed.is_empty() && self.freshness.is_none()
    }
}

/// What `old` to `new` changed.
pub(crate) fn diff(old: &Snapshot, new: &Snapshot) -> Delta {
    let upserts = new
        .issues
        .iter()
        .filter(|(key, issue)| old.issues.get(*key) != Some(*issue))
        .map(|(_, issue)| issue.clone())
        .collect();
    let removed = old
        .issues
        .keys()
        .filter(|key| !new.issues.contains_key(*key))
        .cloned()
        .collect();
    let freshness = (!same_sources(&old.freshness, &new.freshness)).then(|| new.freshness.clone());
    Delta {
        upserts,
        removed,
        freshness,
    }
}

/// Whether `old` and `new` hold the same sources in the same standing,
/// whatever their order.
///
/// # Arguments
///
/// * `old` - The earlier list.
/// * `new` - The later list.
///
/// # Returns
///
/// `true` when neither holds a source the other lacks.
fn same_sources(old: &[SourceFreshness], new: &[SourceFreshness]) -> bool {
    old.len() == new.len() && new.iter().all(|source| old.contains(source))
}

/// One Project as the Backlog sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Taker {
    /// It.
    pub(crate) project: ProjectId,
    /// The Issue links in effect for it.
    pub(crate) links: Links,
}

/// Returns the Backlog from `shared`'s cached issues and the Projects' Issue
/// links.
///
/// A removed Project keeps its cached GitHub rows, so only those of Projects
/// still in the records are read.
pub(crate) fn compute(shared: &Shared) -> Snapshot {
    let scopes = projects(shared);
    let (rows, mut sources, dismissed) = shared
        .state
        .store()
        .read(|connection| {
            Ok((
                store::github_rows(connection)?,
                store::sources(connection)?,
                store::dismissals(connection)?,
            ))
        })
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "couldn't read the Backlog's cache");
            Default::default()
        });
    let known: HashSet<ProjectId> = scopes.iter().map(|taker| taker.project).collect();
    sources.retain(|project, _| known.contains(project));
    let started = started(shared);
    let mut issues = HashMap::new();
    let github = rows
        .into_iter()
        .filter(|row| known.contains(&row.project) && !started.holds(&row.issue))
        .map(github_issue);
    let linear_projects = if scopes.iter().any(names_a_project) {
        crate::integrations::linear::project_ids(shared)
    } else {
        HashMap::new()
    };
    let linear = TrackerRegistry::backlog(shared)
        .into_iter()
        .filter_map(|mut issue| {
            if matches!(issue.key, TrackerKey::Kaneo { .. }) {
                issue.takers = kaneo_takers(shared, &scopes, &issue);
                return (!issue.takers.is_empty()).then_some(issue);
            }
            let container = issue.container.as_ref()?;
            let team = TeamRef {
                id: ensemblr_core::integrations::LinearTeamId::new(container.id.clone()),
                key: container.key.clone(),
            };
            let project = match &issue.key {
                TrackerKey::Linear {
                    organization,
                    issue,
                } => linear_projects.get(&(organization.to_string(), issue.to_string())),
                _ => None,
            };
            issue.takers = taken_by(&scopes, &team, project.map(String::as_str));
            (!issue.takers.is_empty()).then_some(issue)
        });
    for issue in github.chain(linear) {
        if dismissed.contains(&store::dismissal(&issue.key)) || started.keys.contains(&issue.key) {
            continue;
        }
        merge(&mut issues, issue);
    }
    Snapshot {
        issues,
        freshness: freshness(shared, &sources),
    }
}

/// Whether an Issue link of `taker` names a Linear project.
fn names_a_project(taker: &Taker) -> bool {
    let mut links = taker.links.linear.iter().flatten();
    links.any(|link| link.kind == LinkKind::Project)
}

/// Adds `issue`; one two Projects' repositories both have takes both.
///
/// # Remarks
///
/// Two accounts of one organization list the same issue, in an order each
/// Machine sets for itself, so the assignee's own listing wins: its viewer
/// and account stay together and "Me" reads the same everywhere.
fn merge(issues: &mut HashMap<TrackerKey, TrackerIssue>, issue: TrackerIssue) {
    match issues.get_mut(&issue.key) {
        Some(held) => {
            let mut takers = held.takers.clone();
            takers.extend(
                issue
                    .takers
                    .iter()
                    .filter(|taker| !held.takers.contains(taker)),
            );
            if issue.is_mine() && !held.is_mine() {
                *held = issue;
            }
            held.takers = takers;
        }
        None => {
            issues.insert(issue.key.clone(), issue);
        }
    }
}

/// A cached GitHub issue as a Tracker issue: its Project takes it.
fn github_issue(row: GithubRow) -> TrackerIssue {
    let GithubRow {
        project,
        repo,
        issue,
        gitlab,
    } = row;
    TrackerIssue {
        key: if gitlab {
            TrackerKey::Gitlab {
                repo,
                iid: issue.number,
            }
        } else {
            TrackerKey::Github {
                repo,
                number: issue.number,
            }
        },
        identifier: format!("#{}", issue.number),
        title: issue.title,
        url: issue.url,
        container: None,
        project_name: None,
        priority: 0,
        state: IssueState::Open,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: None,
        account: None,
        takers: vec![project],
        updated_at: issue.updated_at,
    }
}

/// Returns every Project in `shared` with the Issue links in effect for it.
pub(crate) fn projects(shared: &Shared) -> Vec<Taker> {
    links::all(shared)
        .into_iter()
        .map(|(project, links)| Taker { project, links })
        .collect()
}

/// The Projects among `projects` that take an issue of `team` in the Linear
/// `project`, if it is in one.
pub(crate) fn taken_by(
    projects: &[Taker],
    team: &TeamRef,
    project: Option<&str>,
) -> Vec<ProjectId> {
    takers(
        projects
            .iter()
            .filter_map(|taker| Some((taker.project, taker.links.linear.as_deref()?))),
        team,
        project,
    )
}

/// The Tracker issues a live Workspace was created from: Linear's and Kaneo's
/// by key, the forges' by number.
#[derive(Default)]
struct Started {
    keys: HashSet<TrackerKey>,
    forge: HashMap<u64, Vec<ForgeIssue>>,
}

impl Started {
    /// Whether a live Workspace came from the forge issue `row`.
    fn holds(&self, row: &GhIssue) -> bool {
        self.forge.get(&row.number).is_some_and(|taken| {
            ForgeIssue::new(&row.url, row.id.clone())
                .is_some_and(|issue| taken.iter().any(|held| held.is(&issue)))
        })
    }
}

/// Returns the issues a live Workspace in `shared` was created from.
fn started(shared: &Shared) -> Started {
    let mut started = Started::default();
    let records = shared.state.records();
    let sources = records
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .filter_map(|entry| match &entry.workspace.source {
            Source::Issue { url, tracker, .. } => Some((url, tracker)),
            _ => None,
        });
    for (url, tracker) in sources {
        match tracker {
            Tracker::Github { id, .. } | Tracker::Gitlab { id, .. } => {
                if let Some(issue) = ForgeIssue::new(url, id.clone()) {
                    started.forge.entry(issue.number()).or_default().push(issue);
                }
            }
            Tracker::Linear(issue) => {
                started.keys.insert(TrackerKey::Linear {
                    organization: issue.organization.clone(),
                    issue: issue.issue.clone(),
                });
            }
            Tracker::Kaneo(issue) => {
                started.keys.insert(TrackerKey::Kaneo {
                    organization: issue.organization.clone(),
                    key: issue.key.clone(),
                });
            }
            Tracker::Other => {}
        }
    }
    started
}

/// Where every source stands: each Project's GitHub source that has
/// answered or is being asked, then Linear's.
fn freshness(shared: &Shared, sources: &HashMap<ProjectId, SourceRow>) -> Vec<SourceFreshness> {
    let refreshing = lock(&shared.integrations.trackers.refreshing).clone();
    let mut projects: BTreeSet<ProjectId> = sources.keys().copied().collect();
    projects.extend(refreshing.iter().copied());
    let mut all: Vec<SourceFreshness> = projects
        .into_iter()
        .map(|project| {
            let row = sources.get(&project);
            SourceFreshness {
                source: if lock(&shared.integrations.trackers.forges)
                    .get(&project)
                    .copied()
                    .or_else(|| crate::forge::resolve(shared, project).map(|repo| repo.forge))
                    == Some(ensemblr_core::forge::Forge::Gitlab)
                {
                    TrackerSource::Gitlab {
                        project,
                        repo: known_repo(shared, project),
                    }
                } else {
                    TrackerSource::Github {
                        project,
                        repo: known_repo(shared, project),
                    }
                },
                fetched_at: row.and_then(|row| row.fetched_at),
                refreshing: refreshing.contains(&project),
                failure: row.and_then(|row| row.failure.clone()),
                failure_since: row.and_then(|row| row.failure_since),
            }
        })
        .collect();
    for implementation in TrackerRegistry::implementations() {
        all.extend(implementation.freshness(shared));
    }
    all
}

/// The team keys in a Project's Issue links that match teams of more than one
/// organization among `issues`: `(project, key, organizations)`. A link that
/// is a team's id, as every picked one is, pins it and is never ambiguous.
pub(crate) fn ambiguous(
    projects: &[Taker],
    issues: &[TrackerIssue],
) -> Vec<(ProjectId, String, Vec<String>)> {
    let mut found = Vec::new();
    for taker in projects {
        for named in teams_named(taker.links.linear.as_deref().unwrap_or_default()) {
            let mut organizations: BTreeSet<String> = BTreeSet::new();
            let mut pinned = false;
            for issue in issues {
                let Some(team) = &issue.container else {
                    continue;
                };
                if team.id == named {
                    pinned = true;
                } else if team.key.eq_ignore_ascii_case(named)
                    && let Some(organization) =
                        &issue.owner.as_ref().map(|owner| owner.name.clone())
                {
                    organizations.insert(organization.clone());
                }
            }
            if !pinned && organizations.len() > 1 {
                found.push((
                    taker.project,
                    named.to_owned(),
                    organizations.into_iter().collect(),
                ));
            }
        }
    }
    found
}

/// The team ids and keys `links` name.
fn teams_named(links: &[IssueLink]) -> impl Iterator<Item = &str> {
    links
        .iter()
        .filter(|link| link.kind == LinkKind::Container)
        .map(|link| link.id.as_str())
}

/// Says `linear_team_key_ambiguous` once per Project and key this run.
pub(crate) fn say_ambiguous(shared: &Shared) {
    let issues = TrackerRegistry::backlog(shared)
        .into_iter()
        .filter(|issue| matches!(issue.key, TrackerKey::Linear { .. }))
        .collect::<Vec<_>>();
    if issues.is_empty() {
        return;
    }
    for (project, key, organizations) in ambiguous(&projects(shared), &issues) {
        let first = lock(&shared.integrations.trackers.said).insert((project, key.clone()));
        if first {
            feed::notice(
                shared,
                None,
                IntegrationsNotice::LinearTeamKeyAmbiguous {
                    project,
                    key,
                    organizations,
                },
            );
        }
    }
}

/// Returns the `projects` whose Issue links take `issue` of Kaneo, as the
/// accounts in `shared` name its project.
fn kaneo_takers(shared: &Shared, projects: &[Taker], issue: &TrackerIssue) -> Vec<ProjectId> {
    let Some(container) = &issue.container else {
        return Vec::new();
    };
    projects
        .iter()
        .filter(|taker| {
            taker.links.kaneo.as_ref().is_some_and(|links| {
                crate::integrations::kaneo::claimed(
                    shared,
                    taker.project,
                    links,
                    &container.id,
                    &container.key,
                )
            })
        })
        .map(|taker| taker.project)
        .collect()
}

/// Returns the Projects of `shared` that take `issue` of Kaneo, on the Backlog
/// or not.
pub(crate) fn takers_of_kaneo(shared: &Shared, issue: &TrackerIssue) -> Vec<ProjectId> {
    kaneo_takers(shared, &projects(shared), issue)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ensemblr_core::ProjectId;
    use ensemblr_core::integrations::{
        IssueState, LinearIssueId, LinearOrganizationId, LinearTeamId, TeamRef, TrackerIssue,
        TrackerKey, file_links,
    };

    use ensemblr_protocol::{SourceFreshness, TrackerSource};

    use super::{Links, Snapshot, Taker, ambiguous, diff, merge, taken_by};

    /// Returns the Project numbered `n`.
    fn project(n: u128) -> ProjectId {
        ProjectId::from_uuid(uuid::Uuid::from_u128(n))
    }

    /// Returns Project `n` with `teams` in its settings file.
    fn taker(n: u128, teams: &[&str]) -> Taker {
        let teams: Vec<String> = teams.iter().map(|team| (*team).to_owned()).collect();
        Taker {
            project: project(n),
            links: Links {
                linear: Some(file_links(&teams)),
                kaneo: Some(Vec::new()),
            },
        }
    }

    /// Returns a Linear issue `id` of `organization`, in `team`'s id and key.
    fn linear(organization: &str, id: &str, team: (&str, &str)) -> TrackerIssue {
        TrackerIssue {
            key: TrackerKey::Linear {
                organization: LinearOrganizationId::new(organization),
                issue: LinearIssueId::new(id),
            },
            identifier: format!("{}-1", team.1),
            title: "An issue".to_owned(),
            url: "https://linear.app/x/issue/ENG-1".to_owned(),
            container: Some(
                TeamRef {
                    id: LinearTeamId::new(team.0),
                    key: team.1.to_owned(),
                }
                .into(),
            ),
            project_name: None,
            priority: 2,
            state: IssueState::Unstarted,
            state_name: String::new(),
            assignee: None,
            viewer: None,
            owner: Some(organization.to_owned().into()),
            account: None,
            takers: Vec::new(),
            updated_at: "2026-10-20T10:00:00Z".to_owned(),
        }
    }

    #[test]
    fn the_assignees_own_listing_wins_whichever_comes_first() {
        use ensemblr_core::integrations::{LinearAccountId, Person, TrackerAccountRef};

        let listed = |viewer: &str, account: u128, taker: u128| TrackerIssue {
            assignee: Some(Person {
                id: "b".to_owned(),
                name: "B".to_owned(),
            }),
            viewer: Some(viewer.to_owned()),
            account: Some(TrackerAccountRef::Linear(LinearAccountId::from_uuid(
                uuid::Uuid::from_u128(account),
            ))),
            takers: vec![project(taker)],
            ..linear("org", "a", ("t-eng", "ENG"))
        };
        let (a, b) = (listed("a", 1, 1), listed("b", 2, 2));
        for order in [[a.clone(), b.clone()], [b.clone(), a.clone()]] {
            let mut issues = HashMap::new();
            for issue in order {
                merge(&mut issues, issue);
            }
            let held = &issues[&b.key];
            assert_eq!(held.viewer, b.viewer);
            assert_eq!(held.account, b.account);
            assert!(held.is_mine());
            let mut takers = held.takers.clone();
            takers.sort_unstable();
            assert_eq!(takers, [project(1), project(2)]);
        }
    }

    #[test]
    fn a_viewer_change_alone_is_a_change() {
        let held = TrackerIssue {
            viewer: Some("old".to_owned()),
            ..linear("org", "a", ("t-eng", "ENG"))
        };
        let replaced = TrackerIssue {
            viewer: Some("new".to_owned()),
            ..held.clone()
        };
        let snapshot = |issue: &TrackerIssue| Snapshot {
            issues: HashMap::from([(issue.key.clone(), issue.clone())]),
            freshness: Vec::new(),
        };
        assert_eq!(
            diff(&snapshot(&held), &snapshot(&replaced)).upserts,
            [replaced]
        );
    }

    #[test]
    fn a_repo_naming_no_team_takes_every_issue_and_one_naming_teams_only_theirs() {
        let team = TeamRef {
            id: LinearTeamId::new("t-eng"),
            key: "ENG".to_owned(),
        };
        let both = [taker(1, &["eng"]), taker(2, &[])];
        assert_eq!(taken_by(&both, &team, None), [project(1), project(2)]);
        let scoped = [both[0].clone(), taker(2, &["OPS"])];
        assert_eq!(taken_by(&scoped, &team, None), [project(1)]);
    }

    #[test]
    fn an_issue_two_repositories_have_is_taken_by_both_once() {
        let mut issues = HashMap::new();
        let mut first = linear("a", "1", ("t", "ENG"));
        first.takers = vec![project(1)];
        let mut second = first.clone();
        second.takers = vec![project(2), project(1)];
        merge(&mut issues, first);
        merge(&mut issues, second);
        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues.values().next().unwrap().takers,
            [project(1), project(2)]
        );
    }

    #[test]
    fn a_key_two_organizations_use_is_ambiguous_unless_named_by_id() {
        let issues = [
            linear("Acme", "1", ("t-a", "ENG")),
            linear("Globex", "2", ("t-b", "ENG")),
        ];
        let by_key = [taker(1, &["ENG"])];
        assert_eq!(
            ambiguous(&by_key, &issues),
            [(
                project(1),
                "ENG".to_owned(),
                vec!["Acme".to_owned(), "Globex".to_owned()]
            )]
        );
        let by_id = [taker(1, &["t-a"])];
        assert_eq!(ambiguous(&by_id, &issues), Vec::new());
    }

    #[test]
    fn a_delta_holds_what_changed_and_what_went() {
        let one = linear("a", "1", ("t", "ENG"));
        let two = linear("a", "2", ("t", "ENG"));
        let old = Snapshot {
            issues: [
                (one.key.clone(), one.clone()),
                (two.key.clone(), two.clone()),
            ]
            .into(),
            freshness: Vec::new(),
        };
        let mut renamed = one.clone();
        renamed.title = "Renamed".to_owned();
        let new = Snapshot {
            issues: [(one.key.clone(), renamed.clone())].into(),
            freshness: Vec::new(),
        };

        let delta = diff(&old, &new);

        assert_eq!(delta.upserts, [renamed]);
        assert_eq!(delta.removed, [two.key]);
        assert!(diff(&new, &new).is_empty());
    }

    /// The source of Project `n`'s repository, answered at `fetched_at`.
    fn source(n: u128, fetched_at: i64) -> SourceFreshness {
        SourceFreshness {
            source: TrackerSource::Github {
                project: project(n),
                repo: None,
            },
            fetched_at: Some(fetched_at),
            refreshing: false,
            failure: None,
            failure_since: None,
        }
    }

    #[test]
    fn a_delta_carries_the_complete_sources_when_one_changed_or_went() {
        let held = |freshness| Snapshot {
            issues: HashMap::new(),
            freshness,
        };
        let both = held(vec![source(1, 5), source(2, 5)]);

        assert!(diff(&both, &held(vec![source(2, 5), source(1, 5)])).is_empty());
        assert_eq!(
            diff(&both, &held(vec![source(1, 5)])).freshness,
            Some(vec![source(1, 5)])
        );
        assert_eq!(diff(&both, &held(Vec::new())).freshness, Some(Vec::new()));
        assert_eq!(
            diff(&both, &held(vec![source(1, 6), source(2, 5)])).freshness,
            Some(vec![source(1, 6), source(2, 5)])
        );
    }
}
