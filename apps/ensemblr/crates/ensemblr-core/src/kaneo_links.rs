//! Recognizes Kaneo pages only beneath a connected instance's web address.
use crate::integrations::{KaneoAccountId, KaneoIssueId, KaneoOrganizationId, KaneoProjectId};

/// The identity carried by either supported Kaneo link shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KaneoLink {
    /// A ticket lookup, scoped by organization slug.
    Ticket {
        /// URL organization slug.
        organization: String,
        /// Ticket key.
        key: String,
    },
    /// The older dashboard page, carrying opaque ids.
    Ids {
        /// Organization id.
        organization: KaneoOrganizationId,
        /// Project id.
        project: KaneoProjectId,
        /// Issue id.
        issue: KaneoIssueId,
    },
}

/// Parses `url` beneath `web`, ignoring its query and fragment; returns its identity.
/// A different instance or an unsupported path returns none, retaining the caller's Other link.
#[must_use]
pub fn parse(web: &str, url: &str) -> Option<KaneoLink> {
    let clean = url.split(['?', '#']).next()?;
    let path = clean
        .strip_prefix(web.trim_end_matches('/'))?
        .strip_prefix('/')?;
    let parts: Vec<_> = path.trim_end_matches('/').split('/').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || *part == "." || *part == "..")
    {
        return None;
    }
    match parts.as_slice() {
        [organization, "task", key] | [organization, "task", key, _] => {
            let (prefix, number) = key.rsplit_once('-')?;
            if prefix.is_empty() || number.is_empty() || !number.bytes().all(|c| c.is_ascii_digit())
            {
                return None;
            }
            Some(KaneoLink::Ticket {
                organization: (*organization).into(),
                key: (*key).into(),
            })
        }
        [
            "dashboard",
            "workspace",
            organization,
            "project",
            project,
            "task",
            issue,
        ] => Some(KaneoLink::Ids {
            organization: KaneoOrganizationId::new(*organization),
            project: KaneoProjectId::new(*project),
            issue: KaneoIssueId::new(*issue),
        }),
        _ => None,
    }
}

/// Resolves `url` against connected `accounts`; unmatched addresses stay Other links.
#[must_use]
pub fn for_accounts(
    accounts: &[(KaneoAccountId, String)],
    url: &str,
) -> Option<(KaneoAccountId, KaneoLink)> {
    accounts
        .iter()
        .find_map(|(id, web)| parse(web, url).map(|link| (*id, link)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies both page shapes ignore query and fragment; takes no inputs and returns nothing.
    #[test]
    fn both_page_shapes_ignore_query_and_fragment() {
        assert_eq!(
            parse(
                "https://example.test/kaneo",
                "https://example.test/kaneo/acme/task/KAN-12/title?x=1#note"
            ),
            Some(KaneoLink::Ticket {
                organization: "acme".into(),
                key: "KAN-12".into()
            })
        );
        assert_eq!(
            parse(
                "https://example.test",
                "https://example.test/dashboard/workspace/org/project/proj/task/issue#note"
            ),
            Some(KaneoLink::Ids {
                organization: KaneoOrganizationId::new("org"),
                project: KaneoProjectId::new("proj"),
                issue: KaneoIssueId::new("issue")
            })
        );
    }

    /// Verifies unrelated instances and lookalike hosts stay other links; takes no inputs and returns nothing.
    #[test]
    fn unrelated_instances_and_lookalike_hosts_stay_other_links() {
        assert!(
            parse(
                "https://example.test",
                "https://example.test.evil/acme/task/KAN-1"
            )
            .is_none()
        );
        assert!(for_accounts(&[], "https://example.test/acme/task/KAN-1").is_none());
        assert!(
            parse(
                "https://example.test",
                "https://example.test/acme/task/not-a-ticket"
            )
            .is_none()
        );
    }
}
