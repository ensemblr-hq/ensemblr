//! Create from…'s Issues filters as plain data: the organizations and
//! projects of the issues a repository takes, Linear's and Kaneo's alike,
//! and which rows a choice keeps. The lists come from the rows of the
//! Backlog the destination's own Environment follows, so a Machine's
//! sign-ins never have to be known to this one.

use std::collections::BTreeMap;

use ensemblr_core::integrations::{TrackerIssue, TrackerKey};

/// A tracker that has organizations and projects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Service {
    /// Linear.
    Linear,
    /// Kaneo.
    Kaneo,
}

impl Service {
    /// The path of this service's mark.
    pub(crate) const fn icon(self) -> &'static str {
        match self {
            Self::Linear => "icons/linear.svg",
            Self::Kaneo => "icons/kaneo.svg",
        }
    }

    /// The service's own name.
    pub(crate) const fn name(self) -> ensemblr_lang::Msg {
        match self {
            Self::Linear => crate::strings::onboarding::LINEAR,
            Self::Kaneo => crate::strings::integrations::kaneo::NAME,
        }
    }
}

/// An organization of one service: Linear's workspace or Kaneo's
/// organization, by the id its issues' keys carry.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct IssueOrganization {
    /// Whose.
    pub(crate) service: Service,
    /// Its id.
    pub(crate) id: String,
}

impl IssueOrganization {
    /// The organization `issue` belongs to; none for a GitHub or GitLab issue.
    pub(crate) fn of(issue: &TrackerIssue) -> Option<Self> {
        let (service, id) = match &issue.key {
            TrackerKey::Linear { organization, .. } => (Service::Linear, organization.as_str()),
            TrackerKey::Kaneo { organization, .. } => (Service::Kaneo, organization.as_str()),
            TrackerKey::Github { .. } | TrackerKey::Gitlab { .. } => return None,
        };
        Some(Self {
            service,
            id: id.to_owned(),
        })
    }

    /// Linear's organization `id`.
    #[cfg(test)]
    pub(crate) fn linear(id: &str) -> Self {
        Self {
            service: Service::Linear,
            id: id.to_owned(),
        }
    }
}

/// A project of one organization: a Linear project by its name, a Kaneo
/// project by its id, so two organizations' projects of one name stay two.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct IssueProject {
    /// Its organization.
    pub(crate) organization: IssueOrganization,
    /// What names it within the organization.
    pub(crate) id: String,
}

impl IssueProject {
    /// The project `issue` belongs to: none for a GitHub or GitLab issue and
    /// for one outside any project. A Linear team is not a project.
    pub(crate) fn of(issue: &TrackerIssue) -> Option<Self> {
        let organization = IssueOrganization::of(issue)?;
        let id = match organization.service {
            Service::Linear => issue.project_name.clone()?,
            Service::Kaneo => issue.container.as_ref()?.id.clone(),
        };
        Some(Self { organization, id })
    }

    /// Linear's project `name` of the organization `organization`.
    #[cfg(test)]
    pub(crate) fn linear(organization: &str, name: &str) -> Self {
        Self {
            organization: IssueOrganization::linear(organization),
            id: name.to_owned(),
        }
    }
}

/// The name `issue`'s organization goes by: its owner's, else its id.
fn organization_name(issue: &TrackerIssue, organization: &IssueOrganization) -> String {
    issue
        .owner
        .as_ref()
        .map(|owner| owner.name.as_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(organization.id.as_str())
        .to_owned()
}

/// Every organization among `issues`, once each, with the name it goes by,
/// by that name. Two of one name carry their id, as two Kaneo
/// organizations can share one.
pub(crate) fn organizations<'a>(
    issues: impl IntoIterator<Item = &'a TrackerIssue>,
) -> Vec<(IssueOrganization, String)> {
    let mut found: BTreeMap<IssueOrganization, String> = BTreeMap::new();
    for issue in issues {
        if let Some(organization) = IssueOrganization::of(issue) {
            let name = organization_name(issue, &organization);
            found.entry(organization).or_insert(name);
        }
    }
    let shared = |name: &str, service: Service| {
        found
            .iter()
            .filter(|(other, other_name)| other.service == service && other_name.as_str() == name)
            .count()
            > 1
    };
    let mut choices: Vec<_> = found
        .iter()
        .map(|(organization, name)| {
            let label = if shared(name, organization.service) {
                format!("{name} · {}", organization.id)
            } else {
                name.clone()
            };
            (organization.clone(), label)
        })
        .collect();
    choices.sort_by(|(_, one), (_, other)| one.cmp(other));
    choices
}

/// Every project among `issues` within `organization`, or within every
/// organization when none is chosen, once each, with its label, by label.
/// A label leads with its organization when `qualified`: several
/// organizations are in play and none is chosen.
pub(crate) fn projects<'a>(
    issues: impl IntoIterator<Item = &'a TrackerIssue>,
    organization: Option<&IssueOrganization>,
    qualified: bool,
) -> Vec<(IssueProject, String)> {
    let mut found: BTreeMap<IssueProject, (String, Option<String>)> = BTreeMap::new();
    for issue in issues {
        let (Some(project), Some(name)) = (IssueProject::of(issue), issue.project_name.as_deref())
        else {
            continue;
        };
        if organization.is_some_and(|chosen| *chosen != project.organization) {
            continue;
        }
        let label = match (&issue.owner, qualified && organization.is_none()) {
            (Some(owner), true) => format!("{} · {name}", owner.name),
            _ => name.to_owned(),
        };
        let key = issue
            .container
            .as_ref()
            .map(|container| container.key.clone());
        found.entry(project).or_insert((label, key));
    }
    let mut choices = told_apart(&found);
    choices.sort_by(|(_, one), (_, other)| one.cmp(other));
    choices
}

/// Each project of `found` with its label, given `(label, key)`. Projects of
/// one service that would read alike also carry their key, or their id where
/// the keys are equal too.
fn told_apart(
    found: &BTreeMap<IssueProject, (String, Option<String>)>,
) -> Vec<(IssueProject, String)> {
    let alike = |project: &IssueProject, label: &str, key: Option<&Option<String>>| {
        found
            .iter()
            .filter(|(other, (other_label, other_key))| {
                other.organization.service == project.organization.service
                    && other_label == label
                    && key.is_none_or(|key| other_key == key)
            })
            .count()
            > 1
    };
    found
        .iter()
        .map(|(project, (label, key))| {
            let suffix = if !alike(project, label, None) {
                None
            } else if alike(project, label, Some(key)) {
                Some(project.id.as_str())
            } else {
                key.as_deref()
            };
            let label =
                suffix.map_or_else(|| label.clone(), |suffix| format!("{label} · {suffix}"));
            (project.clone(), label)
        })
        .collect()
}

/// Whether `issue` stays under the chosen `organization` and `project`.
/// With neither chosen every issue does, a forge's and a projectless one
/// included; with one chosen only an issue of it does.
pub(crate) fn keeps(
    issue: &TrackerIssue,
    organization: Option<&IssueOrganization>,
    project: Option<&IssueProject>,
) -> bool {
    organization.is_none_or(|chosen| IssueOrganization::of(issue).as_ref() == Some(chosen))
        && project.is_none_or(|chosen| IssueProject::of(issue).as_ref() == Some(chosen))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::integrations::{
        IssueContainer, IssueOwner, IssueState, KaneoOrganizationId, LinearIssueId,
        LinearOrganizationId, TrackerIssue, TrackerKey,
    };

    use super::{IssueOrganization, IssueProject, Service, keeps, organizations, projects};

    /// An issue of `key` owned by `owner` in project `project`, as
    /// `(container id, name)` for Kaneo or a name alone for Linear.
    fn issue(key: TrackerKey, owner: &str, project: Option<(&str, &str)>) -> TrackerIssue {
        let kaneo = matches!(key, TrackerKey::Kaneo { .. });
        TrackerIssue {
            key,
            identifier: "X-1".to_owned(),
            title: "An issue".to_owned(),
            url: String::new(),
            container: project.filter(|_| kaneo).map(|(id, name)| IssueContainer {
                id: id.to_owned(),
                key: "KAN".to_owned(),
                name: name.to_owned(),
            }),
            project_name: project.map(|(_, name)| name.to_owned()),
            priority: 0,
            state: IssueState::Unstarted,
            state_name: String::new(),
            assignee: None,
            viewer: None,
            owner: Some(IssueOwner {
                id: String::new(),
                name: owner.to_owned(),
            }),
            account: None,
            takers: Vec::new(),
            updated_at: String::new(),
        }
    }

    /// A Linear issue of `organization`, owned by `owner`, in `project` when given.
    fn linear(organization: &str, owner: &str, project: Option<&str>) -> TrackerIssue {
        issue(
            TrackerKey::Linear {
                organization: LinearOrganizationId::new(organization),
                issue: LinearIssueId::new("i"),
            },
            owner,
            project.map(|name| ("", name)),
        )
    }

    /// A Kaneo issue of `organization`, owned by `owner`, in `project` as `(id, name)`.
    fn kaneo(organization: &str, owner: &str, project: Option<(&str, &str)>) -> TrackerIssue {
        issue(
            TrackerKey::Kaneo {
                organization: KaneoOrganizationId::new(organization),
                key: "KAN-1".to_owned(),
            },
            owner,
            project,
        )
    }

    /// A GitHub issue, which has no organization.
    fn github() -> TrackerIssue {
        issue(
            TrackerKey::Github {
                repo: "o/r".to_owned(),
                number: 1,
            },
            "",
            None,
        )
    }

    #[test]
    fn linear_and_kaneo_organizations_are_listed_together_each_once() {
        let issues = [
            linear("lin-a", "Acme", None),
            linear("lin-a", "Acme", None),
            kaneo("kan-b", "Beta", None),
            github(),
        ];
        assert_eq!(
            organizations(&issues),
            [
                (IssueOrganization::linear("lin-a"), "Acme".to_owned()),
                (
                    IssueOrganization {
                        service: Service::Kaneo,
                        id: "kan-b".to_owned()
                    },
                    "Beta".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn two_organizations_of_one_name_carry_their_ids() {
        let issues = [kaneo("k1", "Same", None), kaneo("k2", "Same", None)];
        let labels: Vec<_> = organizations(&issues)
            .into_iter()
            .map(|(_, label)| label)
            .collect();
        assert_eq!(labels, ["Same · k1", "Same · k2"]);
    }

    #[test]
    fn a_linear_project_is_keyed_by_its_name_and_a_kaneo_one_by_its_id() {
        let issues = [
            linear("lin-a", "Acme", Some("Nimbus")),
            kaneo("kan-b", "Beta", Some(("p-1", "Nimbus"))),
            kaneo("kan-b", "Beta", Some(("p-2", "Nimbus"))),
            linear("lin-a", "Acme", None),
        ];
        let choices = projects(&issues, None, true);
        assert_eq!(choices.len(), 3, "equal names don't merge across ids");
        let labels: std::collections::BTreeSet<_> =
            choices.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(labels.len(), 3, "and each can be told apart: {labels:?}");
        assert!(choices.iter().any(|(project, label)| *project
            == IssueProject::linear("lin-a", "Nimbus")
            && label == "Acme · Nimbus"));
        let chosen = IssueOrganization::linear("lin-a");
        let within = projects(&issues, Some(&chosen), true);
        assert_eq!(
            within,
            [(IssueProject::linear("lin-a", "Nimbus"), "Nimbus".to_owned())]
        );
    }

    #[test]
    fn all_keeps_forge_and_projectless_rows_and_a_choice_keeps_only_its_own() {
        let nimbus = linear("lin-a", "Acme", Some("Nimbus"));
        let bare = linear("lin-a", "Acme", None);
        let board = kaneo("kan-b", "Beta", Some(("p-1", "Board")));
        let forge = github();
        let all = [&nimbus, &bare, &board, &forge];
        assert!(all.iter().all(|issue| keeps(issue, None, None)));
        let acme = IssueOrganization::linear("lin-a");
        let kept: Vec<_> = all
            .iter()
            .filter(|issue| keeps(issue, Some(&acme), None))
            .collect();
        assert_eq!(kept.len(), 2);
        let project = IssueProject::linear("lin-a", "Nimbus");
        assert!(keeps(&nimbus, Some(&acme), Some(&project)));
        assert!(!keeps(&bare, Some(&acme), Some(&project)));
        assert!(!keeps(&forge, None, Some(&project)));
    }
}
