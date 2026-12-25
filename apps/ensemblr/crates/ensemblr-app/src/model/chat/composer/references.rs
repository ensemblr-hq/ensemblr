//! The `#` popup's rows: the Workspace's own pull request and issue, the
//! Project's pull requests, and Tracker issues (the Backlog's, and what the
//! daemon finds in Linear and GitHub), in every state, narrowed and ordered
//! by what follows `#` ([`super::matching`]) and by where each stands; and
//! what a pick attaches to the message: a link to its page, as a chip.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use ensemblr_client::{IssueInfo, PullRequestInfo, PullRequestState};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, IssueState, TrackerIssue};
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::{ProjectId, Source, Tracker};

use super::POPUP_MAX;
use super::matching::Query;

/// Where a pull request stands, as its row's mark shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PullState {
    /// Open.
    Open,
    /// A draft.
    Draft,
    /// Merged.
    Merged,
    /// Closed without merging.
    Closed,
}

impl PullState {
    /// The state a Workspace's pull request pill says.
    const fn of_pill(pill: PrPill) -> Self {
        match pill {
            PrPill::Draft => Self::Draft,
            PrPill::Merged => Self::Merged,
            PrPill::Closed => Self::Closed,
            PrPill::Open
            | PrPill::Checking
            | PrPill::Failing
            | PrPill::Conflicting
            | PrPill::Ready => Self::Open,
        }
    }
}

/// What a `#` row names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReferenceKind {
    /// A Linear issue.
    LinearIssue,
    /// A Kaneo issue.
    KaneoIssue,
    /// A GitHub issue.
    GithubIssue,
    /// A GitLab issue.
    GitlabIssue,
    /// A GitHub pull request, and where it stands.
    PullRequest(PullState),
    /// A GitLab merge request, and where it stands.
    MergeRequest(PullState),
}

impl ReferenceKind {
    /// The forge the row is of: `None` for Linear's issues, which have no
    /// forge.
    pub(crate) const fn forge(self) -> Option<Forge> {
        match self {
            Self::LinearIssue | Self::KaneoIssue => None,
            Self::GithubIssue | Self::PullRequest(_) => Some(Forge::Github),
            Self::GitlabIssue | Self::MergeRequest(_) => Some(Forge::Gitlab),
        }
    }
}

/// A Tracker issue, pull request or merge request, as a `#` row shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reference {
    /// What it is.
    pub(crate) kind: ReferenceKind,
    /// `TSC-326`, `#42` for an issue or a pull request, `!42` for a merge request.
    pub(crate) identifier: String,
    /// Its title.
    pub(crate) title: String,
    /// Its page.
    pub(crate) url: String,
    /// A Linear issue's organization, the tag merged lists carry.
    pub(crate) organization: Option<String>,
    /// An issue's state, which orders the rows (a closed GitHub issue's
    /// is `Completed`); `None` for a pull request, whose kind says it, and
    /// for the Workspace's own issue.
    pub(crate) state: Option<IssueState>,
    /// A Linear issue's state as its team names it (`In Progress`), for
    /// its tag; empty when there is none.
    pub(crate) state_name: String,
}

impl Reference {
    /// `issue`'s row.
    fn of_issue(issue: &TrackerIssue) -> Self {
        Self {
            kind: match issue.key.source() {
                IssueSource::Linear => ReferenceKind::LinearIssue,
                IssueSource::Kaneo => ReferenceKind::KaneoIssue,
                IssueSource::Github => ReferenceKind::GithubIssue,
                IssueSource::Gitlab => ReferenceKind::GitlabIssue,
            },
            identifier: issue.identifier.clone(),
            title: issue.title.clone(),
            url: issue.url.clone(),
            organization: issue.owner.as_ref().map(|owner| owner.name.clone()),
            state: Some(issue.state),
            state_name: issue.state_name.clone(),
        }
    }

    /// `issue`'s row, one of the Project's forge issues: GitLab's when the
    /// daemon says so, else GitHub's.
    fn of_github(issue: &IssueInfo) -> Self {
        Self {
            kind: match issue.forge {
                Some(Forge::Gitlab) => ReferenceKind::GitlabIssue,
                Some(Forge::Github) | None => ReferenceKind::GithubIssue,
            },
            identifier: format!("#{}", issue.number),
            title: issue.title.clone(),
            url: issue.url.clone(),
            organization: None,
            state: Some(if issue.closed {
                IssueState::Completed
            } else {
                IssueState::Open
            }),
            state_name: String::new(),
        }
    }

    /// `pull`'s row, a merge request on GitLab, whose number reads `!42`. A
    /// closed draft is closed.
    fn of_pull(pull: &PullRequestInfo) -> Self {
        let state = match (pull.state, pull.draft) {
            (PullRequestState::Merged, _) => PullState::Merged,
            (PullRequestState::Closed, _) => PullState::Closed,
            (PullRequestState::Open, true) => PullState::Draft,
            (PullRequestState::Open, false) => PullState::Open,
        };
        let (kind, mark) = match pull.forge {
            Some(Forge::Gitlab) => (ReferenceKind::MergeRequest(state), '!'),
            Some(Forge::Github) | None => (ReferenceKind::PullRequest(state), '#'),
        };
        Self {
            kind,
            identifier: format!("{mark}{}", pull.number),
            title: pull.title.clone(),
            url: pull.url.clone(),
            organization: None,
            state: None,
            state_name: String::new(),
        }
    }

    /// Its forge number: an issue's, a pull request's or a merge request's.
    pub(crate) fn number(&self) -> Option<&str> {
        match self.kind {
            ReferenceKind::LinearIssue | ReferenceKind::KaneoIssue => None,
            ReferenceKind::GithubIssue
            | ReferenceKind::GitlabIssue
            | ReferenceKind::PullRequest(_)
            | ReferenceKind::MergeRequest(_) => self
                .identifier
                .strip_prefix('#')
                .or_else(|| self.identifier.strip_prefix('!')),
        }
    }

    /// What picking it attaches in place of the `#` word: a link to its
    /// page, its chip named `TSC-326`, `#42`, `PR #42` or `MR !42`. The prompt
    /// gives the agent a Markdown link to follow (`message::block`).
    pub(crate) fn attachment(&self) -> Attachment {
        let (kind, name) = match self.kind {
            ReferenceKind::LinearIssue => (AttachmentKind::LinearIssue, self.identifier.clone()),
            ReferenceKind::KaneoIssue => (AttachmentKind::KaneoIssue, self.identifier.clone()),
            ReferenceKind::GithubIssue => (AttachmentKind::GithubIssue, self.identifier.clone()),
            ReferenceKind::GitlabIssue => (AttachmentKind::GitlabIssue, self.identifier.clone()),
            ReferenceKind::MergeRequest(_) => (
                AttachmentKind::MergeRequest,
                format!("MR {}", self.identifier),
            ),
            ReferenceKind::PullRequest(_) => (
                AttachmentKind::PullRequest,
                format!("PR {}", self.identifier),
            ),
        };
        Attachment {
            kind,
            name,
            path: PathBuf::from(&self.url),
            bytes: 0,
            preview: None,
        }
    }
}

/// The marks a link's chip and a `#` row show: Linear's, an open forge
/// issue (GitHub's and GitLab's share it), a pull or merge request (whose
/// `#` row shows its state's instead).
pub(crate) const LINEAR_MARK: &str = "icons/linear.svg";
/// See [`LINEAR_MARK`].
pub(crate) const ISSUE_MARK: &str = "icons/circle-dot.svg";
/// See [`LINEAR_MARK`].
pub(crate) const PULL_MARK: &str = "icons/git-pull-request.svg";

/// What the daemon found for `#` beyond the Backlog: its lists when the
/// popup opened, and its search hits for what was typed since.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Found {
    /// Linear issues across every account: started, unstarted, the most
    /// recently updated in every state, and hits.
    pub(crate) linear: Vec<TrackerIssue>,
    /// The Project's GitHub issues, open and closed, assigned or not.
    pub(crate) github: Vec<IssueInfo>,
    /// The Project's pull requests, in every state.
    pub(crate) pulls: Vec<PullRequestInfo>,
}

impl Found {
    /// `self` with `more`'s rows added; a page both have keeps its copy
    /// updated last, `more`'s on a tie, so a late answer can't take a row
    /// back to an older state.
    pub(crate) fn merged(self, more: Self) -> Self {
        Self {
            linear: merge(self.linear, more.linear, |issue| {
                (&issue.url, &issue.updated_at)
            }),
            github: merge(self.github, more.github, |issue| {
                (&issue.url, &issue.updated_at)
            }),
            pulls: merge(self.pulls, more.pulls, |pull| (&pull.url, &pull.updated_at)),
        }
    }
}

/// `old`'s rows whose page `new` hasn't or holds an older copy of, then
/// `new`'s other rows; `key` gives a row's page and time (RFC 3339 in UTC,
/// whose text sorts as the time does).
fn merge<T>(old: Vec<T>, new: Vec<T>, key: impl Fn(&T) -> (&String, &String)) -> Vec<T> {
    let fresh: HashMap<String, String> = new
        .iter()
        .map(|row| (key(row).0.clone(), key(row).1.clone()))
        .collect();
    let kept: Vec<T> = old
        .into_iter()
        .filter(|row| {
            let (page, at) = key(row);
            fresh.get(page).is_none_or(|newer| at > newer)
        })
        .collect();
    let newer_here: HashSet<String> = kept
        .iter()
        .map(|row| key(row).0.clone())
        .filter(|page| fresh.contains_key(page))
        .collect();
    kept.into_iter()
        .chain(
            new.into_iter()
                .filter(|row| !newer_here.contains(key(row).0)),
        )
        .collect()
}

/// The Workspace's own pull request and issue, which `#` lists first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Own {
    /// Its branch's pull request.
    pub(crate) pull: Option<Reference>,
    /// The issue it was made from.
    pub(crate) issue: Option<Reference>,
}

/// The Workspace's pull or merge request `number` on `forge`, whose pill is
/// `pill`: its page and title from the ones listed (`pulls`), else from
/// `source` when the Workspace was made from it. `None` when neither has it.
pub(crate) fn own_pull(
    number: u64,
    forge: Option<Forge>,
    pill: Option<PrPill>,
    source: Option<&Source>,
    pulls: &[PullRequestInfo],
) -> Option<Reference> {
    let (url, title) = match pulls.iter().find(|listed| listed.number == number) {
        Some(listed) => (listed.url.clone(), listed.title.clone()),
        None => match source? {
            Source::PullRequest {
                number: made_from,
                url,
                title,
                ..
            } if *made_from == number => (url.clone(), title.clone()),
            _ => return None,
        },
    };
    let state = pill.map_or(PullState::Open, PullState::of_pill);
    let (kind, mark) = match forge {
        Some(Forge::Gitlab) => (ReferenceKind::MergeRequest(state), '!'),
        Some(Forge::Github) | None => (ReferenceKind::PullRequest(state), '#'),
    };
    Some(Reference {
        kind,
        identifier: format!("{mark}{number}"),
        title,
        url,
        organization: None,
        state: None,
        state_name: String::new(),
    })
}

/// The issue the Workspace was made from, by its `source`.
pub(crate) fn own_issue(source: &Source) -> Option<Reference> {
    let Source::Issue {
        title,
        url,
        tracker,
    } = source
    else {
        return None;
    };
    let (kind, identifier) = match tracker {
        Tracker::Linear(linked) => (ReferenceKind::LinearIssue, linked.identifier.clone()),
        Tracker::Github { number, .. } => (ReferenceKind::GithubIssue, format!("#{number}")),
        Tracker::Gitlab { iid, .. } => (ReferenceKind::GitlabIssue, format!("#{iid}")),
        Tracker::Kaneo(linked) => (ReferenceKind::KaneoIssue, linked.key.clone()),
        Tracker::Other => return None,
    };
    Some(Reference {
        kind,
        identifier,
        title: title.clone(),
        url: url.clone(),
        organization: None,
        state: None,
        state_name: String::new(),
    })
}

/// The `#` rows for `query`, at most [`POPUP_MAX`], each page once. Rows
/// are ordered by how well they match (`Query::tier`); then the
/// Workspace's own pull request and issue lead; then by where each stands
/// ([`standing`]): issues from Backlog to Canceled, then pull requests
/// from drafts to closed; then the issues `project` takes (the Backlog's,
/// then `found`'s) before the Linear issues of every other Project. A
/// GitHub issue of another Project's repository stays off.
pub(crate) fn references(
    own: &Own,
    backlog: &[TrackerIssue],
    found: &Found,
    project: Option<ProjectId>,
    query: &str,
) -> Vec<Reference> {
    let query = Query::parse(query);
    let taken =
        |issue: &TrackerIssue| project.is_some_and(|project| issue.takers.contains(&project));
    // Each row's lead: the Workspace's own pull request, then its issue;
    // and rank: another Project's Linear issue after this Project's rows of
    // the same standing. The own rows have no time, so any listed copy of
    // them shows instead.
    let own = (own.pull.iter().map(|row| (0, row)))
        .chain(own.issue.iter().map(|row| (1, row)))
        .map(|(lead, row)| Candidate::new(lead, 0, "", row.clone()));
    let pulls = (found.pulls.iter())
        .map(|pull| Candidate::new(2, 0, &pull.updated_at, Reference::of_pull(pull)));
    let issues = backlog
        .iter()
        .chain(&found.linear)
        .filter(|issue| taken(issue) || issue.key.source() == IssueSource::Linear)
        .map(|issue| {
            let rank = u8::from(!taken(issue));
            Candidate::new(2, rank, &issue.updated_at, Reference::of_issue(issue))
        });
    let github = (found.github.iter())
        .map(|issue| Candidate::new(2, 0, &issue.updated_at, Reference::of_github(issue)));
    let mut rows: Vec<((u8, u8, u8, u8), Reference)> =
        each_once(own.chain(pulls).chain(issues).chain(github))
            .into_iter()
            .filter_map(
                |Candidate {
                     lead, rank, row, ..
                 }| {
                    Some(((query.tier(&row)?, lead, standing(&row), rank), row))
                },
            )
            .collect();
    rows.sort_by_key(|(order, _)| *order);
    rows.into_iter()
        .map(|(_, row)| row)
        .take(POPUP_MAX)
        .collect()
}

/// A `#` row before it is ordered, and the time its source last changed.
struct Candidate<'a> {
    lead: u8,
    rank: u8,
    updated: &'a str,
    row: Reference,
}

impl<'a> Candidate<'a> {
    const fn new(lead: u8, rank: u8, updated: &'a str, row: Reference) -> Self {
        Self {
            lead,
            rank,
            updated,
            row,
        }
    }
}

/// Each page once, where it was first met: ordered by the best lead and
/// rank any copy of it has, and shown as the copy updated last, since the
/// Backlog's copy can lag the lists `#` asked for. Times are RFC 3339 in
/// UTC, so their text sorts as they do; a tie keeps the first copy.
fn each_once<'a>(candidates: impl Iterator<Item = Candidate<'a>>) -> Vec<Candidate<'a>> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut rows: Vec<Candidate<'a>> = Vec::new();
    for candidate in candidates {
        if let Some(kept) = at
            .get(&candidate.row.url)
            .and_then(|&index| rows.get_mut(index))
        {
            kept.lead = kept.lead.min(candidate.lead);
            kept.rank = kept.rank.min(candidate.rank);
            if candidate.updated > kept.updated {
                kept.updated = candidate.updated;
                kept.row = candidate.row;
            }
        } else {
            at.insert(candidate.row.url.clone(), rows.len());
            rows.push(candidate);
        }
    }
    rows
}

/// Where `row` stands in `#`'s order: Linear's workflow from Triage and
/// Backlog to Completed and Canceled (a GitHub issue open as unstarted,
/// closed as completed), then pull requests: drafts, open, merged, closed.
const fn standing(row: &Reference) -> u8 {
    match (row.kind, row.state) {
        (ReferenceKind::PullRequest(state) | ReferenceKind::MergeRequest(state), _) => {
            match state {
                PullState::Draft => 6,
                PullState::Open => 7,
                PullState::Merged => 8,
                PullState::Closed => 9,
            }
        }
        (_, Some(IssueState::Triage)) => 0,
        (_, Some(IssueState::Backlog)) => 1,
        (_, Some(IssueState::Unstarted | IssueState::Open) | None) => 2,
        (_, Some(IssueState::Started)) => 3,
        (_, Some(IssueState::Completed)) => 4,
        (_, Some(IssueState::Canceled)) => 5,
    }
}

#[cfg(test)]
mod tests;
