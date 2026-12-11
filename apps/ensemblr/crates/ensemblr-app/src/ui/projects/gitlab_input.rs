//! What Open GitLab project's address field takes, as plain data: a
//! `host/group/project` (the group may nest: `a/b/c`), a bare
//! `group/project` on the chosen host, or an https or ssh URL, with the
//! `.git` and the `/-/…` page parts a browser's address carries left off.

use ensemblr_core::forge::{ForgeSetting, classify};
use ensemblr_core::project_key::host_and_path;
use ensemblr_core::setup::{CheckId, Fact, SetupReport};

/// The host a bare `group/project` goes to when the user has chosen none.
pub(super) const DEFAULT_HOST: &str = "gitlab.com";

/// A project the address names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Typed {
    /// Its host, lowercased.
    pub(super) host: String,
    /// Its path, every group segment included.
    pub(super) path: String,
}

impl Typed {
    /// What the clone call is given: the project's https address, which
    /// names its host whatever the account `glab` is signed in as.
    pub(super) fn clone_target(&self) -> String {
        format!("https://{}/{}", self.host, self.path)
    }

    /// The project as the typed row and the list show it.
    pub(super) fn shown(&self) -> String {
        format!("{}/{}", self.host, self.path)
    }
}

/// The hosts `glab` is signed in to, from the Setup report; none when it
/// isn't signed in or the daemon hasn't said.
///
/// # Arguments
///
/// * `report`: the latest Setup report, if the daemon sent one.
pub(super) fn signed_in_hosts(report: Option<&SetupReport>) -> Vec<String> {
    let mut hosts: Vec<String> = report
        .and_then(|report| report.checks.iter().find(|c| c.id == CheckId::GlabSignedIn))
        .into_iter()
        .flat_map(|check| check.facts.iter())
        .filter_map(|fact| match fact {
            Fact::Accounts(accounts) => Some(accounts),
            _ => None,
        })
        .flatten()
        .map(|account| account.host.to_ascii_lowercase())
        .collect();
    hosts.dedup();
    hosts
}

/// The project `text` names, or `None` when it names none.
///
/// # Arguments
///
/// * `text`: what the user typed or pasted, trimmed.
/// * `hosts`: the hosts the user is signed in to, so a first segment that
///   is one of them reads as a host even without a dot.
/// * `chosen`: the host a path without one goes to.
pub(super) fn parse(text: &str, hosts: &[String], chosen: &str) -> Option<Typed> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    let (host, path) = if text.contains("://") || text.starts_with("git@") {
        host_and_path(text)?
    } else {
        let (first, rest) = text.split_once('/')?;
        let first = first.to_ascii_lowercase();
        let is_host = first.contains('.')
            || first == "localhost"
            || hosts.iter().any(|host| host.eq_ignore_ascii_case(&first));
        if is_host {
            (
                first,
                rest.trim_matches('/').trim_end_matches(".git").to_owned(),
            )
        } else {
            (
                chosen.to_ascii_lowercase(),
                text.trim_matches('/').trim_end_matches(".git").to_owned(),
            )
        }
    };
    let path = path.split("/-/").next().unwrap_or_default().to_owned();
    if host == "github.com" || !fine_host(&host) {
        return None;
    }
    classify(&format!("{host}/{path}"), ForgeSetting::Gitlab, &[])?;
    path.split('/')
        .all(fine_segment)
        .then_some(Typed { host, path })
}

/// Whether `host` is a host name, with an optional port.
fn fine_host(host: &str) -> bool {
    !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

/// Whether `segment` is a group's or a project's name in a path.
fn fine_segment(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('.')
        && segment
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::setup::{Check, CheckState, HostAccount, Role, TokenSource};

    use super::*;

    fn typed(host: &str, path: &str) -> Typed {
        Typed {
            host: host.to_owned(),
            path: path.to_owned(),
        }
    }

    #[test]
    fn a_group_and_project_goes_to_the_chosen_host() {
        assert_eq!(
            parse("acme/api", &[], "gitlab.com"),
            Some(typed("gitlab.com", "acme/api"))
        );
        assert_eq!(
            parse("acme/api", &[], "git.corp.example"),
            Some(typed("git.corp.example", "acme/api"))
        );
    }

    #[test]
    fn nested_groups_stay_in_the_path() {
        assert_eq!(
            parse("gitlab.com/acme/platform/tools/api", &[], "gitlab.com"),
            Some(typed("gitlab.com", "acme/platform/tools/api"))
        );
        assert_eq!(
            parse("acme/platform/api", &[], "gitlab.com"),
            Some(typed("gitlab.com", "acme/platform/api"))
        );
    }

    #[test]
    fn a_self_managed_host_with_or_without_a_dot_is_a_host() {
        assert_eq!(
            parse("git.corp.example/team/app", &[], "gitlab.com"),
            Some(typed("git.corp.example", "team/app"))
        );
        let known = vec!["code".to_owned()];
        assert_eq!(
            parse("code/team/app", &known, "gitlab.com"),
            Some(typed("code", "team/app"))
        );
        assert_eq!(
            parse("code/team/app", &[], "gitlab.com"),
            Some(typed("gitlab.com", "code/team/app"))
        );
    }

    #[test]
    fn https_and_ssh_addresses_lose_their_git_suffix_and_page_part() {
        let want = Some(typed("gitlab.com", "acme/platform/api"));
        assert_eq!(
            parse("https://gitlab.com/acme/platform/api.git", &[], "x.y"),
            want
        );
        assert_eq!(
            parse("git@gitlab.com:acme/platform/api.git", &[], "x.y"),
            want
        );
        assert_eq!(
            parse("ssh://git@gitlab.com/acme/platform/api", &[], "x.y"),
            want
        );
        assert_eq!(
            parse(
                "https://gitlab.com/acme/platform/api/-/merge_requests/4",
                &[],
                "x.y"
            ),
            want
        );
    }

    #[test]
    fn bad_input_names_no_project() {
        for bad in [
            "",
            "acme",
            "acme/",
            "has space/x",
            "acme//api",
            "acme/.hidden",
            "https://github.com/acme/api",
            "https://gitlab.com/acme",
            "gitlab.com/acme",
            "acme/ap!",
            "file:///tmp/x/y",
        ] {
            assert_eq!(parse(bad, &[], "gitlab.com"), None, "{bad:?}");
        }
    }

    #[test]
    fn the_clone_target_is_the_https_address() {
        let project = typed("git.corp.example", "team/app");
        assert_eq!(project.clone_target(), "https://git.corp.example/team/app");
        assert_eq!(project.shown(), "git.corp.example/team/app");
    }

    #[test]
    fn the_signed_in_hosts_come_from_the_glab_check() {
        let account = |host: &str| HostAccount {
            host: host.to_owned(),
            user: None,
            source: TokenSource::Stored,
        };
        let mut check = Check {
            id: CheckId::GlabSignedIn,
            state: CheckState::Pending,
            role: Role::Needed,
            fixes: Vec::new(),
            facts: vec![Fact::Accounts(vec![
                account("gitlab.com"),
                account("Git.Corp.Example"),
            ])],
            checked_at_ms: None,
        };
        let report = SetupReport {
            checks: vec![check.clone()],
            ..SetupReport::default()
        };
        assert_eq!(
            signed_in_hosts(Some(&report)),
            ["gitlab.com", "git.corp.example"]
        );
        check.facts.clear();
        assert_eq!(
            signed_in_hosts(Some(&SetupReport {
                checks: vec![check],
                ..SetupReport::default()
            })),
            Vec::<String>::new()
        );
        assert_eq!(signed_in_hosts(None), Vec::<String>::new());
    }
}
