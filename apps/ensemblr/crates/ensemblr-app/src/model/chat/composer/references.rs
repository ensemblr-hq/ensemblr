//! The `#` popup's rows: the Workspace's own pull request and issue, the
//! Project's open pull requests, and open Tracker issues (the Backlog's,
//! and what the daemon finds in Linear and GitHub), narrowed and ordered
//! by what follows `#` ([`super::matching`]); and what a pick attaches to
//! the message: a link to its page, as a chip.

use std::collections::HashSet;
use std::path::PathBuf;

use ensemblr_client::{IssueInfo, PullRequestInfo};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::integrations::{IssueSource, TrackerIssue};
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::{ProjectId, Source, Tracker};

use super::POPUP_MAX;
use super::matching::Query;

/// Where a pull request stands, as its row's mark shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReferenceKind {
    /// A Linear issue.
    LinearIssue,
    /// A GitHub issue.
    GithubIssue,
    /// A GitHub pull request, and where it stands.
    PullRequest(PullState),
}

/// A Tracker issue or a pull request, as a `#` row shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reference {
    /// What it is.
    pub(crate) kind: ReferenceKind,
    /// `TSC-326`, or `#42`.
    pub(crate) identifier: String,
    /// Its title.
    pub(crate) title: String,
    /// Its page.
    pub(crate) url: String,
    /// A Linear issue's organization, the tag merged lists carry.
    pub(crate) organization: Option<String>,
}

impl Reference {
    /// `issue`'s row.
    fn of_issue(issue: &TrackerIssue) -> Self {
        Self {
            kind: match issue.key.source() {
                IssueSource::Linear => ReferenceKind::LinearIssue,
                IssueSource::Github => ReferenceKind::GithubIssue,
            },
            identifier: issue.identifier.clone(),
            title: issue.title.clone(),
            url: issue.url.clone(),
            organization: issue.organization_name.clone(),
        }
    }

    /// `issue`'s row, one of the Project's GitHub issues.
    fn of_github(issue: &IssueInfo) -> Self {
        Self {
            kind: ReferenceKind::GithubIssue,
            identifier: format!("#{}", issue.number),
            title: issue.title.clone(),
            url: issue.url.clone(),
            organization: None,
        }
    }

    /// `pull`'s row.
    fn of_pull(pull: &PullRequestInfo) -> Self {
        let state = if pull.draft {
            PullState::Draft
        } else {
            PullState::Open
        };
        Self {
            kind: ReferenceKind::PullRequest(state),
            identifier: format!("#{}", pull.number),
            title: pull.title.clone(),
            url: pull.url.clone(),
            organization: None,
        }
    }

    /// Its GitHub number: a pull request's or a GitHub issue's.
    pub(crate) fn number(&self) -> Option<&str> {
        match self.kind {
            ReferenceKind::LinearIssue => None,
            ReferenceKind::GithubIssue | ReferenceKind::PullRequest(_) => {
                self.identifier.strip_prefix('#')
            }
        }
    }

    /// What picking it attaches in place of the `#` word: a link to its
    /// page, its chip named `TSC-326`, `#42`, or `PR #42`. The prompt
    /// gives the agent a Markdown link to follow (`message::block`).
    pub(crate) fn attachment(&self) -> Attachment {
        let (kind, name) = match self.kind {
            ReferenceKind::LinearIssue => (AttachmentKind::LinearIssue, self.identifier.clone()),
            ReferenceKind::GithubIssue => (AttachmentKind::GithubIssue, self.identifier.clone()),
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

/// The marks a link's chip and a `#` row show: Linear's, GitHub's open
/// issue, a pull request (whose `#` row shows its state's instead).
pub(crate) const LINEAR_MARK: &str = "icons/linear.svg";
/// See [`LINEAR_MARK`].
pub(crate) const ISSUE_MARK: &str = "icons/circle-dot.svg";
/// See [`LINEAR_MARK`].
pub(crate) const PULL_MARK: &str = "icons/git-pull-request.svg";

/// What the daemon found for `#` beyond the Backlog: its lists when the
/// popup opened, and its search hits for what was typed since.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Found {
    /// Linear issues across every account: started, unstarted, and hits.
    pub(crate) linear: Vec<TrackerIssue>,
    /// The Project's open GitHub issues, assigned or not.
    pub(crate) github: Vec<IssueInfo>,
    /// The Project's open pull requests.
    pub(crate) pulls: Vec<PullRequestInfo>,
}

impl Found {
    /// `self` with `more`'s rows added; a row of a page already here takes
    /// `more`'s place.
    pub(crate) fn merged(self, more: Self) -> Self {
        Self {
            linear: merge(self.linear, more.linear, |issue| &issue.url),
            github: merge(self.github, more.github, |issue| &issue.url),
            pulls: merge(self.pulls, more.pulls, |pull| &pull.url),
        }
    }
}

/// `old`'s rows whose page `new` hasn't, then `new`'s.
fn merge<T>(old: Vec<T>, new: Vec<T>, page: impl Fn(&T) -> &String) -> Vec<T> {
    let fresh: HashSet<String> = new.iter().map(|row| page(row).clone()).collect();
    old.into_iter()
        .filter(|row| !fresh.contains(page(row)))
        .chain(new)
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

/// The Workspace's pull request `number`, whose pill is `pill`: its page
/// and title from the open ones listed (`pulls`), else from `source` when
/// the Workspace was made from it. `None` when neither has it.
pub(crate) fn own_pull(
    number: u64,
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
    Some(Reference {
        kind: ReferenceKind::PullRequest(pill.map_or(PullState::Open, PullState::of_pill)),
        identifier: format!("#{number}"),
        title,
        url,
        organization: None,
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
        Tracker::Github { number } => (ReferenceKind::GithubIssue, format!("#{number}")),
        Tracker::Other => return None,
    };
    Some(Reference {
        kind,
        identifier,
        title: title.clone(),
        url: url.clone(),
        organization: None,
    })
}

/// The `#` rows for `query`, at most [`POPUP_MAX`], each page once. Rows
/// are ordered by how well they match (`Query::tier`), then by where
/// they come from: the Workspace's own pull request and issue, the
/// Project's open pull requests, the open issues `project` takes (the
/// Backlog's, then `found`'s), then the open Linear issues of every other
/// Project. A GitHub issue of another Project's repository stays off.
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
    let own = own
        .pull
        .iter()
        .chain(&own.issue)
        .map(|row| (0, row.clone()));
    let pulls = found.pulls.iter().map(|pull| (1, Reference::of_pull(pull)));
    let issues = backlog
        .iter()
        .chain(&found.linear)
        .filter(|issue| !issue.state.is_terminal())
        .filter(|issue| taken(issue) || issue.key.source() == IssueSource::Linear)
        .map(|issue| (if taken(issue) { 2 } else { 3 }, Reference::of_issue(issue)));
    let github = found
        .github
        .iter()
        .map(|issue| (2, Reference::of_github(issue)));
    let mut rows: Vec<(u8, u8, Reference)> = own
        .chain(pulls)
        .chain(issues)
        .chain(github)
        .filter_map(|(rank, row)| Some((query.tier(&row)?, rank, row)))
        .collect();
    rows.sort_by_key(|(tier, rank, _)| (*tier, *rank));
    let mut seen = HashSet::new();
    rows.into_iter()
        .map(|(_, _, row)| row)
        .filter(|row| seen.insert(row.url.clone()))
        .take(POPUP_MAX)
        .collect()
}

#[cfg(test)]
mod tests;
