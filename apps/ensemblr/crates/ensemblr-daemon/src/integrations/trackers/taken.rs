//! Which Tracker issues a live Workspace was created for: what the Backlog
//! leaves out, and what issue pickup never starts twice (ADR 0271, 0275, 0281).

use std::collections::HashSet;

use ensemblr_core::forge::{Forge, ForgeIssue, parse_issue_url};
use ensemblr_core::integrations::{KaneoIssueRef, LinearIssueId, LinearOrganizationId, TrackerKey};
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::{Lifecycle, ProjectId, Source, Tracker, Workspace, WorkspaceId};
use ensemblr_protocol::IssuePage;

use super::store::{self, GithubRow};
use crate::shared::Shared;

/// One issue's identity.
#[derive(Debug, Clone, PartialEq)]
enum IssueId {
    /// A Linear issue, by its organization and Linear's own id.
    Linear(LinearOrganizationId, LinearIssueId),
    /// A Kaneo issue. Kaneo's own id tells two apart; its key can change.
    Kaneo(KaneoIssueRef),
    /// A GitHub or GitLab issue.
    Forge(ForgeIssue),
}

impl IssueId {
    /// The identity of the issue `tracker` names, whose page is `url`; `None`
    /// for an issue elsewhere and for a forge page that can't be read.
    fn of(tracker: &Tracker, url: &str) -> Option<Self> {
        match tracker {
            Tracker::Github { id, .. } | Tracker::Gitlab { id, .. } => {
                ForgeIssue::new(url, id.clone()).map(Self::Forge)
            }
            Tracker::Linear(issue) => Some(Self::Linear(
                issue.organization.clone(),
                issue.issue.clone(),
            )),
            Tracker::Kaneo(issue) => Some(Self::Kaneo((**issue).clone())),
            Tracker::Other => None,
        }
    }

    /// Whether `self` and `other` name one issue.
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Forge(first), Self::Forge(second)) => first.is(second),
            (Self::Kaneo(first), Self::Kaneo(second)) => {
                (&first.organization, &first.issue) == (&second.organization, &second.issue)
            }
            _ => self == other,
        }
    }

    /// Whether this is the Linear or Kaneo issue `key` names.
    fn has_key(&self, key: &TrackerKey) -> bool {
        match (self, key) {
            (
                Self::Linear(own, id),
                TrackerKey::Linear {
                    organization,
                    issue,
                },
            ) => own == organization && id == issue,
            (Self::Kaneo(own), TrackerKey::Kaneo { organization, key }) => {
                own.organization == *organization && own.key == *key
            }
            _ => false,
        }
    }
}

/// Whether `first` and `second` name one issue.
pub(crate) fn same_issue(first: &LinkedIssue, second: &LinkedIssue) -> bool {
    let identity = |issue: &LinkedIssue| IssueId::of(&issue.tracker, &issue.url);
    identity(first)
        .zip(identity(second))
        .is_some_and(|(first, second)| first.is(&second))
}

/// The issues live Workspaces hold, as one look at the records found them.
#[derive(Debug, Default)]
pub(crate) struct Taken(Vec<(WorkspaceId, IssueId)>);

impl Taken {
    /// The issues the live Workspaces of `shared` hold, as `held` names each
    /// one's. `held` is asked about a Workspace linked to an issue or made for a
    /// batch, with no lock held, so it may read the records itself.
    pub(crate) fn of(shared: &Shared, held: impl Fn(&Workspace) -> Vec<LinkedIssue>) -> Self {
        let live: Vec<Workspace> = shared
            .state
            .records()
            .workspaces
            .values()
            .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
            .filter(|entry| {
                matches!(entry.workspace.source, Source::Issue { .. })
                    || !entry.workspace.issues.is_empty()
            })
            .map(|entry| entry.workspace.clone())
            .collect();
        let issues = live.iter().flat_map(|workspace| {
            held(workspace)
                .into_iter()
                .filter_map(|issue| IssueId::of(&issue.tracker, &issue.url))
                .map(|issue| (workspace.id, issue))
        });
        Self(issues.collect())
    }

    /// The Workspace that holds the issue `tracker` names at `url`.
    pub(crate) fn holder(&self, tracker: &Tracker, url: &str) -> Option<WorkspaceId> {
        self.find(&IssueId::of(tracker, url)?)
    }

    /// Whether a Workspace holds the Linear or Kaneo issue `key` names.
    pub(super) fn holds_key(&self, key: &TrackerKey) -> bool {
        self.0.iter().any(|(_, held)| held.has_key(key))
    }

    /// Whether a Workspace holds the forge issue at `url` with the forge's own
    /// `id`.
    pub(super) fn holds_forge(&self, url: &str, id: Option<String>) -> bool {
        ForgeIssue::new(url, id).is_some_and(|issue| self.find(&IssueId::Forge(issue)).is_some())
    }

    /// The Workspace that holds `issue`.
    fn find(&self, issue: &IssueId) -> Option<WorkspaceId> {
        self.0
            .iter()
            .find(|(_, held)| held.is(issue))
            .map(|(workspace, _)| *workspace)
    }
}

/// The keys the Backlog shows cached forge issues under, each beside the issue
/// it names.
#[derive(Debug, Default)]
pub(crate) struct ForgeKeys(Vec<(ForgeIssue, TrackerKey)>);

impl ForgeKeys {
    /// Reads the cached issues of `shared`'s Projects when a Workspace `wanted`
    /// picks has a forge issue in its Batch. Returns no keys otherwise, and when
    /// the store fails, which is logged.
    ///
    /// # Remarks
    ///
    /// It takes the records' lock, then the store's, one at a time: call it with
    /// neither held.
    pub(crate) fn read(shared: &Shared, wanted: impl Fn(&Workspace) -> bool) -> Self {
        let known: HashSet<ProjectId> = {
            let records = shared.state.records();
            let needed = records
                .workspaces
                .values()
                .any(|entry| wanted(&entry.workspace) && has_forge_issue(&entry.workspace.issues));
            if !needed {
                return Self::default();
            }
            records.projects.keys().copied().collect()
        };
        let rows = shared
            .state
            .store()
            .read(store::github_rows)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read the cached forge issues");
                Vec::new()
            });
        Self::of(rows.into_iter().filter(|row| known.contains(&row.project)))
    }

    /// Returns the keys of `rows`, leaving out a row whose page can't be read.
    fn of(rows: impl Iterator<Item = GithubRow>) -> Self {
        Self(
            rows.filter_map(|row| {
                let issue = ForgeIssue::new(&row.issue.url, row.issue.id.clone())?;
                Some((issue, row.key()))
            })
            .collect(),
        )
    }

    /// Returns every key the Backlog has for `issue`: Projects can spell one
    /// repository differently. Its page's key when none is cached.
    fn keys(&self, issue: &ForgeIssue, url: &str) -> Vec<TrackerKey> {
        let cached: Vec<TrackerKey> = self
            .0
            .iter()
            .filter(|(known, _)| known.is(issue))
            .map(|(_, key)| key.clone())
            .collect();
        if cached.is_empty() {
            page_key(url).into_iter().collect()
        } else {
            cached
        }
    }
}

/// Whether `issues` holds a GitHub or GitLab issue.
pub(crate) fn has_forge_issue(issues: &[LinkedIssue]) -> bool {
    issues.iter().any(is_forge_issue)
}

/// Whether `issue` is a GitHub or GitLab issue.
const fn is_forge_issue(issue: &LinkedIssue) -> bool {
    matches!(
        issue.tracker,
        Tracker::Github { .. } | Tracker::Gitlab { .. }
    )
}

/// Returns the pages of the GitHub and GitLab issues among the Batch links
/// `issues`, with the ids the forge gave them.
pub(crate) fn batch_pages(issues: &[LinkedIssue]) -> Vec<IssuePage> {
    issues
        .iter()
        .filter(|issue| is_forge_issue(issue))
        .filter_map(|issue| IssuePage::named(&issue.url, &issue.tracker))
        .collect()
}

/// Returns the key the issue page `url` spells; `None` when it is no issue's.
fn page_key(url: &str) -> Option<TrackerKey> {
    let page = parse_issue_url(url)?;
    Some(match page.forge {
        Forge::Github => TrackerKey::Github {
            repo: page.path,
            number: page.number,
        },
        Forge::Gitlab => TrackerKey::Gitlab {
            repo: format!("{}/{}", page.host, page.path),
            iid: page.number,
        },
    })
}

/// Returns the Backlog's keys of the Batch links `issues`, each once and
/// whatever the account, with forge issues found in `forge`.
pub(crate) fn batch_keys(issues: &[LinkedIssue], forge: &ForgeKeys) -> Vec<TrackerKey> {
    issues
        .iter()
        .flat_map(|issue| match IssueId::of(&issue.tracker, &issue.url) {
            Some(IssueId::Linear(organization, issue)) => vec![TrackerKey::Linear {
                organization,
                issue,
            }],
            Some(IssueId::Kaneo(issue)) => vec![TrackerKey::Kaneo {
                organization: issue.organization,
                key: issue.key,
            }],
            Some(IssueId::Forge(id)) => forge.keys(&id, &issue.url),
            None => Vec::new(),
        })
        .fold(Vec::new(), |mut keys, key| {
            if !keys.contains(&key) {
                keys.push(key);
            }
            keys
        })
}

#[cfg(test)]
mod pickup_tests {
    use super::super::github::GhIssue;
    use super::*;

    /// Checks that Batch identities distinguish organizations and collapse account duplicates.
    #[test]
    fn batch_keys_keep_organizations_separate_and_ignore_account_duplicates() {
        use ensemblr_core::integrations::{LinearIssueRef, LinearTeamId};
        let linked = |organization: &str| LinkedIssue {
            url: "https://linear.app/studio/issue/ENG-1".to_owned(),
            tracker: Tracker::Linear(Box::new(LinearIssueRef {
                organization: LinearOrganizationId::new(organization),
                issue: LinearIssueId::new("issue-1"),
                identifier: "ENG-1".to_owned(),
                team: LinearTeamId::new("team-1"),
            })),
        };
        assert_eq!(
            batch_keys(
                &[linked("studio"), linked("studio"), linked("other")],
                &ForgeKeys::default()
            ),
            vec![
                TrackerKey::Linear {
                    organization: LinearOrganizationId::new("studio"),
                    issue: LinearIssueId::new("issue-1")
                },
                TrackerKey::Linear {
                    organization: LinearOrganizationId::new("other"),
                    issue: LinearIssueId::new("issue-1")
                },
            ]
        );
    }

    /// Checks forge page spelling, URL aliases and unknown link omission.
    #[test]
    fn batch_keys_use_forge_pages_and_skip_unknown_links() {
        let github = |url: &str| LinkedIssue {
            url: url.to_owned(),
            tracker: Tracker::Github {
                number: 7,
                id: Some("I_7".to_owned()),
            },
        };
        let links = vec![
            github("https://github.com/studio/web/issues/7"),
            github("https://github.com/studio/web/issues/7?alias=1"),
            LinkedIssue {
                url: "https://git.example.test/studio/web/-/issues/9".to_owned(),
                tracker: Tracker::Gitlab { iid: 9, id: None },
            },
            LinkedIssue {
                url: "https://example.test/7".to_owned(),
                tracker: Tracker::Other,
            },
        ];
        assert_eq!(
            batch_keys(&links, &ForgeKeys::default()),
            vec![
                TrackerKey::Github {
                    repo: "studio/web".to_owned(),
                    number: 7
                },
                TrackerKey::Gitlab {
                    repo: "git.example.test/studio/web".to_owned(),
                    iid: 9
                },
            ]
        );
        let pages: Vec<_> = batch_pages(&links)
            .into_iter()
            .map(|page| (page.url, page.id))
            .collect();
        assert_eq!(
            pages,
            links[..3]
                .iter()
                .zip([Some("I_7"), Some("I_7"), None])
                .map(|(link, id)| (link.url.clone(), id.map(str::to_owned)))
                .collect::<Vec<_>>()
        );
    }

    /// Checks that a Batch issue takes the Backlog's spelling of its repository
    /// when the source's differs in case or is from before a rename.
    #[test]
    fn batch_keys_spell_a_cached_repository_as_the_backlog_does() {
        let row = |repo: &str, number: u64, id: Option<&str>, url: &str| GithubRow {
            project: ProjectId::from_uuid(uuid::Uuid::from_u128(1)),
            repo: repo.to_owned(),
            gitlab: false,
            issue: GhIssue {
                number,
                id: id.map(ToOwned::to_owned),
                title: String::new(),
                url: url.to_owned(),
                updated_at: String::new(),
            },
        };
        let linked = |number: u64, id: Option<&str>, url: &str| LinkedIssue {
            url: url.to_owned(),
            tracker: Tracker::Github {
                number,
                id: id.map(ToOwned::to_owned),
            },
        };
        let rows = [
            row(
                "Studio/Web",
                7,
                None,
                "https://github.com/studio/web/issues/7",
            ),
            row(
                "studio/old",
                8,
                Some("I_8"),
                "https://github.com/studio/new/issues/8",
            ),
            row(
                "studio/web",
                9,
                Some("I_other"),
                "https://github.com/studio/web/issues/9",
            ),
        ];
        let links = [
            linked(7, None, "https://github.com/studio/web/issues/7"),
            linked(8, Some("I_8"), "https://github.com/studio/before/issues/8"),
            linked(
                9,
                Some("I_9"),
                "https://github.com/studio/elsewhere/issues/9",
            ),
        ];
        let shown: Vec<TrackerKey> = rows[..2].iter().map(GithubRow::key).collect();
        let keys = batch_keys(&links, &ForgeKeys::of(rows.into_iter()));
        assert_eq!(keys[..2], shown);
        assert_eq!(
            keys[2..],
            [TrackerKey::Github {
                repo: "studio/elsewhere".to_owned(),
                number: 9
            }]
        );
    }
}
