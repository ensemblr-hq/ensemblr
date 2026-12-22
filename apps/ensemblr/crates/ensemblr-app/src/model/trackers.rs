//! The Backlog's Tracker issues as plain data (phase 14, Builder C): what
//! the Trackers feed folded in, the Board's and the picker's filters over
//! the rows loaded (source facet, Assignee, sort, the repositories that
//! take an issue), the failure banners with their sources folded, the
//! freshness stamp, and the draft a Workspace from an issue starts with.
//! Pure, so every rule here is a unit test.

use std::collections::BTreeMap;

use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource};
use ensemblr_core::ProjectId;
use ensemblr_core::attachment::Attachment;
use ensemblr_core::integrations::{ContainerId, IssueSource, Person, TrackerIssue, TrackerKey};
use ensemblr_core::message::Message;

use crate::model::chat::composer::{message, token_text};

/// The Backlog as the app has it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Backlog {
    issues: Vec<TrackerIssue>,
    freshness: Vec<SourceFreshness>,
    revision: u64,
    /// The feed answered at least once.
    pub(crate) loaded: bool,
    /// The feed couldn't be followed, and hasn't answered since.
    pub(crate) failed: bool,
    /// The Tracker issue selected on the Board.
    pub(crate) selected: Option<TrackerKey>,
    /// A Refresh from the toolbar waits for every source.
    pub(crate) refreshing: bool,
    /// The issue a drag is making a Workspace of, until the daemon answers.
    pub(crate) pending: Option<TrackerKey>,
    /// The Project facet selected on the Board.
    pub(crate) board_project: Option<ProjectId>,
    /// The Board's filters.
    pub(crate) board: Filters,
    /// The picker's Assignee filter, its own (plan §1.2).
    pub(crate) picker_assignee: AssigneeFilter,
}

impl Backlog {
    /// Every issue, as the daemon ordered them.
    pub(crate) fn issues(&self) -> &[TrackerIssue] {
        &self.issues
    }

    /// Every source.
    pub(crate) fn freshness(&self) -> &[SourceFreshness] {
        &self.freshness
    }

    /// Goes up whenever an issue or a source changes.
    pub(crate) const fn revision(&self) -> u64 {
        self.revision
    }

    /// `key`'s issue.
    pub(crate) fn issue(&self, key: &TrackerKey) -> Option<&TrackerIssue> {
        self.issues.iter().find(|issue| issue.key == *key)
    }

    /// The selected issue, while it is still on the Backlog.
    pub(crate) fn selected_issue(&self) -> Option<&TrackerIssue> {
        self.selected.as_ref().and_then(|key| self.issue(key))
    }

    /// The whole Backlog, as a subscription opened.
    pub(crate) fn reset(&mut self, issues: Vec<TrackerIssue>, freshness: Vec<SourceFreshness>) {
        self.issues = issues;
        self.freshness = freshness;
        self.loaded = true;
        self.failed = false;
        self.forget_the_gone();
        self.revision += 1;
    }

    /// A delta: issues new or changed, issues gone, and every source when
    /// the set or a standing changed, which replaces the sources held so a
    /// source that went is gone.
    pub(crate) fn apply(
        &mut self,
        upserts: Vec<TrackerIssue>,
        removed: &[TrackerKey],
        freshness: Option<Vec<SourceFreshness>>,
    ) {
        self.issues.retain(|issue| !removed.contains(&issue.key));
        for issue in upserts {
            match self.issues.iter_mut().find(|held| held.key == issue.key) {
                Some(held) => *held = issue,
                None => self.issues.push(issue),
            }
        }
        if let Some(freshness) = freshness {
            self.freshness = freshness;
        }
        self.failed = false;
        self.forget_the_gone();
        self.revision += 1;
    }

    /// The feed couldn't be followed: what was loaded stays, and the
    /// Backlog says why it isn't there.
    pub(crate) fn feed_failed(&mut self) {
        self.failed = true;
        self.refreshing = false;
        self.pending = None;
        self.revision += 1;
    }

    /// A failed feed is being followed again: what was loaded stays on
    /// screen, and the new feed hasn't answered yet.
    pub(crate) fn restarted(&mut self) {
        self.loaded = false;
        self.failed = false;
        self.revision += 1;
    }

    /// What the sources that fill `project`'s list say about an empty one:
    /// the trackers, which every repository reads, and its own forge.
    /// Ready once one of them answered, or when none is asked; loading while
    /// one has yet to answer or is being read again after a failure; failed
    /// when each of them did.
    pub(crate) fn sources_standing(&self, project: ProjectId) -> Standing {
        let mut pending = false;
        let mut asked = false;
        for held in &self.freshness {
            let counts = match held.source {
                TrackerSource::Linear { .. } | TrackerSource::Kaneo { .. } => true,
                TrackerSource::Github { project: of, .. }
                | TrackerSource::Gitlab { project: of, .. } => of == project,
            };
            if !counts {
                continue;
            }
            asked = true;
            match (&held.failure, held.fetched_at) {
                (None, Some(_)) => return Standing::Ready,
                (None, None) => pending = true,
                (Some(_), _) => pending |= held.refreshing,
            }
        }
        if pending {
            Standing::Loading
        } else if asked {
            Standing::Failed
        } else {
            Standing::Ready
        }
    }

    /// The connection dropped: what was loaded stays, as the cache does.
    pub(crate) fn disconnected(&mut self) {
        self.refreshing = false;
        self.pending = None;
    }

    fn forget_the_gone(&mut self) {
        if self.selected_issue().is_none() {
            self.selected = None;
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|key| self.issue(key).is_none())
        {
            self.pending = None;
        }
    }
}

/// Why a destination's Backlog gives an empty list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    /// Its rows are in, so an empty list means there are none.
    Ready,
    /// The feed or every source has yet to answer, or a refresh is under way.
    Loading,
    /// Its Environment can't be reached.
    Offline,
    /// It can be reached, but its feed or every source failed.
    Failed,
}

/// Which trackers the Board shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SourceFacet {
    /// Both.
    #[default]
    All,
    /// Linear's.
    Linear,
    /// Kaneo's.
    Kaneo,
    /// GitHub's.
    Github,
    /// GitLab's.
    Gitlab,
}

/// Whose issues show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum AssigneeFilter {
    /// Everyone's, and nobody's.
    #[default]
    Anyone,
    /// The signed-in user's, on any account.
    Me,
    /// Nobody's.
    Unassigned,
    /// One person's, by the tracker's id.
    Person(String),
}

/// How issue cards are ordered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Sort {
    /// Urgent first, no priority last, then the last updated.
    #[default]
    Priority,
    /// The last updated first.
    Updated,
}

/// A Linear team as the team facet lists it: its id, and its key, with
/// its organization when two connected organizations use the same key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Team {
    /// Its id.
    pub(crate) id: ContainerId,
    /// `ENG`, or `ENG · Acme`.
    pub(crate) label: String,
}

/// The Board's filters over the Backlog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Filters {
    /// Which trackers.
    pub(crate) source: SourceFacet,
    /// Which Linear team's issues, or every tracker's.
    pub(crate) team: Option<Team>,
    /// Whose.
    pub(crate) assignee: AssigneeFilter,
    /// In what order.
    pub(crate) sort: Sort,
}

impl Filters {
    /// These filters showing `source`'s issues: GitHub's and GitLab's have
    /// no team, so choosing them lets the team go.
    pub(crate) fn with_source(&self, source: SourceFacet) -> Self {
        Self {
            source,
            team: if matches!(source, SourceFacet::Github | SourceFacet::Gitlab) {
                None
            } else {
                self.team.clone()
            },
            ..self.clone()
        }
    }

    /// These filters showing `team`'s issues, or every team's.
    pub(crate) fn with_team(&self, team: Option<Team>) -> Self {
        Self {
            team,
            ..self.clone()
        }
    }
}

/// Whether `issue` is of `team`, when one is chosen.
fn of_team(issue: &TrackerIssue, team: Option<&Team>) -> bool {
    team.is_none_or(|team| {
        issue
            .container
            .as_ref()
            .is_some_and(|its| its.id == team.id.as_str())
    })
}

/// Whether `issue` is someone's `filter` keeps; `me` are the people the
/// user is signed in as.
fn assigned(issue: &TrackerIssue, filter: &AssigneeFilter, me: &[Person]) -> bool {
    match filter {
        AssigneeFilter::Anyone => true,
        AssigneeFilter::Unassigned => issue.assignee.is_none(),
        AssigneeFilter::Me => issue
            .assignee
            .as_ref()
            .is_some_and(|who| me.iter().any(|me| me.id == who.id)),
        AssigneeFilter::Person(id) => issue.assignee.as_ref().is_some_and(|who| who.id == *id),
    }
}

/// Whether `issue` matches `text`, its identifier or its title.
fn matches(issue: &TrackerIssue, text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return true;
    }
    let lower = text.to_lowercase();
    issue.identifier.to_lowercase().contains(&lower) || issue.title.to_lowercase().contains(&lower)
}

/// Where Linear's priority puts an issue: urgent (1) first, no priority (0)
/// last.
const fn rank(priority: u8) -> u8 {
    if priority == 0 { u8::MAX } else { priority }
}

/// `indexes` into `issues` in `sort`'s order.
fn ordered(issues: &[TrackerIssue], mut indexes: Vec<usize>, sort: Sort) -> Vec<usize> {
    indexes.sort_by(|a, b| {
        let (Some(a), Some(b)) = (issues.get(*a), issues.get(*b)) else {
            return a.cmp(b);
        };
        let by_priority = match sort {
            Sort::Priority => rank(a.priority).cmp(&rank(b.priority)),
            Sort::Updated => std::cmp::Ordering::Equal,
        };
        by_priority
            .then_with(|| b.updated_at.cmp(&a.updated_at))
            .then_with(|| a.identifier.cmp(&b.identifier))
    });
    indexes
}

/// The Board's issue cards: indexes into `issues` the filters, the Project
/// `facet` (the repositories that take an issue) and the filter `text`
/// keep, in the filters' order.
pub(crate) fn shown(
    issues: &[TrackerIssue],
    filters: &Filters,
    facet: Option<ProjectId>,
    text: &str,
    me: &[Person],
) -> Vec<usize> {
    let kept = issues
        .iter()
        .enumerate()
        .filter(|(_, issue)| match filters.source {
            SourceFacet::All => true,
            SourceFacet::Linear => issue.key.source() == IssueSource::Linear,
            SourceFacet::Kaneo => issue.key.source() == IssueSource::Kaneo,
            SourceFacet::Github => issue.key.source() == IssueSource::Github,
            SourceFacet::Gitlab => issue.key.source() == IssueSource::Gitlab,
        })
        .filter(|(_, issue)| of_team(issue, filters.team.as_ref()))
        .filter(|(_, issue)| assigned(issue, &filters.assignee, me))
        .filter(|(_, issue)| facet.is_none_or(|facet| issue.takers.contains(&facet)))
        .filter(|(_, issue)| matches(issue, text))
        .map(|(index, _)| index)
        .collect();
    ordered(issues, kept, filters.sort)
}

/// Chooses a repository from the eligible IDs, preferring the Board facet
/// then the selected Workspace's Project, then the first eligible ID.
pub(crate) fn preferred_repository(
    eligible: &[ProjectId],
    facet: Option<ProjectId>,
    workspace: Option<ProjectId>,
) -> Option<ProjectId> {
    [facet, workspace]
        .into_iter()
        .flatten()
        .find(|id| eligible.contains(id))
        .or_else(|| eligible.first().copied())
}

/// Returns the repository for a direct drop when `facet` takes the issue
/// or there is just one taker. Otherwise the drop needs a choice.
pub(crate) fn drop_repository(takers: &[ProjectId], facet: Option<ProjectId>) -> Option<ProjectId> {
    match takers {
        [only] => Some(*only),
        _ => facet.filter(|id| takers.contains(id)),
    }
}

/// Returns the issue with the selected key only when it is on a visible row.
pub(crate) fn visible_selection<'a>(
    rows: &'a [TrackerIssue],
    key: Option<&TrackerKey>,
) -> Option<&'a TrackerIssue> {
    let key = key?;
    rows.iter().find(|issue| &issue.key == key)
}

/// The picker's rows for `project`: the issues its repository takes (its
/// GitHub issues and the Linear issues of the teams it claims) that match
/// `search`, priority then last update.
pub(crate) fn picker(
    issues: &[TrackerIssue],
    project: ProjectId,
    search: &str,
    assignee: &AssigneeFilter,
    me: &[Person],
) -> Vec<usize> {
    let kept = issues
        .iter()
        .enumerate()
        .filter(|(_, issue)| issue.takers.contains(&project))
        .filter(|(_, issue)| assigned(issue, assignee, me))
        .filter(|(_, issue)| matches(issue, search))
        .map(|(index, _)| index)
        .collect();
    ordered(issues, kept, Sort::Priority)
}

/// Everyone assigned an issue among `issues`, by name, once each.
pub(crate) fn assignees(issues: &[TrackerIssue]) -> Vec<Person> {
    let mut by_id: BTreeMap<&str, &Person> = BTreeMap::new();
    for person in issues.iter().filter_map(|issue| issue.assignee.as_ref()) {
        by_id.entry(person.id.as_str()).or_insert(person);
    }
    let mut people: Vec<Person> = by_id.into_values().cloned().collect();
    people.sort_by(|a, b| a.name.cmp(&b.name));
    people
}

/// Every Linear team with an issue among `issues`, once each, by label. A
/// key two organizations share carries its organization's name.
pub(crate) fn teams(issues: &[TrackerIssue]) -> Vec<Team> {
    let mut by_id: BTreeMap<ContainerId, (&str, Option<&str>)> = BTreeMap::new();
    for issue in issues {
        if let Some(team) = &issue.container {
            by_id.entry(ContainerId::from(team.id.clone())).or_insert((
                team.key.as_str(),
                issue.owner.as_ref().map(|owner| owner.name.as_str()),
            ));
        }
    }
    labelled_teams(by_id.iter().map(|(id, labels)| (id, *labels)))
}

/// Returns `teams` sorted by label, qualifying duplicate keys with their organizations.
pub(crate) fn labelled_teams<'a>(
    teams: impl IntoIterator<Item = (&'a ContainerId, (&'a str, Option<&'a str>))>,
) -> Vec<Team> {
    let teams: Vec<_> = teams.into_iter().collect();
    let mut labels: Vec<Team> = teams
        .iter()
        .map(|(id, (key, organization))| {
            let shared = teams
                .iter()
                .filter(|(_, (other, _))| other.eq_ignore_ascii_case(key))
                .count()
                > 1;
            Team {
                id: (*id).clone(),
                label: match organization {
                    Some(organization) if shared => format!("{key} · {organization}"),
                    _ => (*key).to_owned(),
                },
            }
        })
        .collect();
    labels.sort_by(|a, b| a.label.cmp(&b.label));
    labels
}

/// Whether the Board offers the team facet: with a choice to make, two
/// teams or more, or a team already chosen to go back from; never over
/// GitHub's or GitLab's issues, which have no team.
pub(crate) fn offers_teams(teams: &[Team], filters: &Filters) -> bool {
    !matches!(filters.source, SourceFacet::Github | SourceFacet::Gitlab)
        && (teams.len() > 1 || filters.team.is_some())
}

/// One banner: a failure, and every source that failed so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Banner {
    /// How.
    pub(crate) problem: SourceProblem,
    /// What failed so, by name.
    pub(crate) sources: Vec<String>,
}

/// One banner per distinct failure, its sources folded, in the order the
/// failures first appear; `name` says what a source is called.
pub(crate) fn banners(
    freshness: &[SourceFreshness],
    name: impl Fn(&TrackerSource) -> String,
) -> Vec<Banner> {
    let mut banners: Vec<Banner> = Vec::new();
    for source in freshness {
        let Some(problem) = source.failure.clone() else {
            continue;
        };
        let named = name(&source.source);
        match banners.iter_mut().find(|banner| banner.problem == problem) {
            Some(banner) => banner.sources.push(named),
            None => banners.push(Banner {
                problem,
                sources: vec![named],
            }),
        }
    }
    banners
}

/// When the Backlog was last read whole: the oldest of the sources' last
/// answers, `None` before every source answered once.
pub(crate) fn stamp(freshness: &[SourceFreshness]) -> Option<i64> {
    if freshness.is_empty() {
        return None;
    }
    freshness
        .iter()
        .map(|source| source.fetched_at)
        .collect::<Option<Vec<i64>>>()?
        .into_iter()
        .min()
}

/// Whether a source's rows are older than they should be: its last
/// refresh failed.
pub(crate) fn stale(freshness: &[SourceFreshness]) -> bool {
    freshness.iter().any(|source| source.failure.is_some())
}

/// The draft a Workspace from an issue starts with: the prompt, then a
/// token for each Attachment, on a line of their own.
pub(crate) fn seed_message(prompt: &str, attachments: &[Attachment]) -> Message {
    let mut text = prompt.trim_end().to_owned();
    let mut spans = Vec::new();
    for (at, attachment) in attachments.iter().enumerate() {
        text.push_str(if at == 0 { "\n\n" } else { " " });
        let start = text.len();
        text.push_str(&token_text(&attachment.name));
        spans.push((start..text.len(), Some(attachment)));
    }
    message(&text, spans, Vec::new())
}

#[cfg(test)]
mod tests;
