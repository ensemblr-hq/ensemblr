//! What Open repository's address field takes, as plain data: a GitHub or
//! GitLab URL, `owner/repo`, a nested `group/sub/project`, `host/group/project`,
//! an ssh or scp address, or any other git URL. The forge is detected from the
//! host and the signed-in forges; the text goes to the daemon as typed, but for
//! a bare path, which gets the host it belongs to.

use ensemblr_core::forge::{
    Forge, ForgeSetting, GITHUB_HOST, GITLAB_HOST as DEFAULT_GITLAB_HOST, classify,
};
use ensemblr_core::project_key::{host_and_path, takes_ssh_user};
use ensemblr_core::setup::{CheckId, SetupReport};

use super::signed_in::signed_in_hosts;

/// A forge host the user is signed in to, whose repositories the dialog lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Source {
    /// Which forge it is.
    pub(crate) forge: Forge,
    /// Its host, lowercased.
    pub(crate) host: String,
}

impl Source {
    /// GitHub, on `github.com`.
    pub(crate) fn github() -> Self {
        Self {
            forge: Forge::Github,
            host: GITHUB_HOST.to_owned(),
        }
    }

    /// A GitLab on `host`.
    pub(crate) fn gitlab(host: &str) -> Self {
        Self {
            forge: Forge::Gitlab,
            host: host.to_ascii_lowercase(),
        }
    }

    /// What cloning the listed repository at `path` on this host asks the
    /// daemon: its host and path, never a made-up address.
    pub(super) fn clone_operand(&self, path: &str) -> Operand {
        Operand::Hosted {
            host: self.host.clone(),
            path: path.to_owned(),
        }
    }
}

/// The forges the user is signed in to, GitHub first, then one entry for
/// each GitLab host `glab` has an account on.
///
/// # Arguments
///
/// * `report`: the latest Setup report, if the daemon sent one.
/// * `unsaid`: whether GitHub counts as signed in while there is no report,
///   or none of its `gh` check.
pub(super) fn sources(report: Option<&SetupReport>, unsaid: bool) -> Vec<Source> {
    let github = report
        .and_then(|report| report.checks.iter().find(|c| c.id == CheckId::GhSignedIn))
        .map_or(unsaid, |check| check.state.passes());
    github
        .then(Source::github)
        .into_iter()
        .chain(
            signed_in_hosts(report)
                .iter()
                .map(|host| Source::gitlab(host)),
        )
        .collect()
}

/// What a clone is asked of the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Operand {
    /// The text the user typed or pasted, exactly as written: the daemon reads
    /// it as an explicit address.
    Typed(String),
    /// A repository found on a host, by that host and its path: the daemon
    /// picks the CLI, the user's SSH preference and the clone address.
    Hosted {
        /// The forge host.
        host: String,
        /// The repository's path, every group segment included.
        path: String,
    },
}

/// A repository the address names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Typed {
    /// The text as the daemon is given it when `explicit`; the path otherwise.
    pub(super) target: String,
    /// The forge it is on, when the host says: `None` for a plain git host.
    pub(super) forge: Option<Forge>,
    /// Its host, lowercased.
    pub(super) host: String,
    /// Its path, every group segment included.
    pub(super) path: String,
    /// Whether the text names its own host (a URL, an scp address or
    /// `host/path`): the user's operand, which a listed row never stands in for.
    pub(super) explicit: bool,
}

impl Typed {
    /// What cloning this repository asks the daemon: the text as typed when it
    /// names its own host, the host and path of a bare path.
    pub(super) fn operand(&self) -> Operand {
        if self.explicit {
            Operand::Typed(self.target.clone())
        } else {
            Operand::Hosted {
                host: self.host.clone(),
                path: self.path.clone(),
            }
        }
    }

    /// Whether the repository at `path` on `source` is this one.
    pub(super) fn is(&self, source: &Source, path: &str) -> bool {
        self.host == source.host && self.path.eq_ignore_ascii_case(path)
    }
}

/// The repository `text` names, or `None` when it names none.
///
/// # Arguments
///
/// * `text`: what the user typed or pasted.
/// * `gitlab_hosts`: the GitLab hosts the user is signed in to, so a first
///   segment that is one of them reads as a host even without a dot.
/// * `github`: whether `gh` is signed in.
pub(super) fn parse(text: &str, gitlab_hosts: &[String], github: bool) -> Option<Typed> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) || text.starts_with('-') {
        return None;
    }
    let names_user = text
        .split('/')
        .next()
        .is_some_and(|first| first.contains('@'));
    if text.contains("://") || names_user {
        return from_url(text, gitlab_hosts);
    }
    let (first, rest) = text.split_once('/')?;
    let first = first.to_ascii_lowercase();
    if first.contains('.')
        || first == "localhost"
        || gitlab_hosts
            .iter()
            .any(|host| host.eq_ignore_ascii_case(&first))
    {
        let target_path = page_free(rest);
        let typed = hosted(first, target_path, gitlab_hosts)?;
        return Some(Typed {
            target: format!("{}/{}", typed.host, typed.path),
            explicit: true,
            ..typed
        });
    }
    bare(text, gitlab_hosts, github)
}

/// The repository `text` names, an https or ssh address or an scp-like one,
/// its forge told with `gitlab_hosts`. `None` for another scheme, and for an
/// SSH user the daemon refuses.
fn from_url(text: &str, gitlab_hosts: &[String]) -> Option<Typed> {
    if let Some((scheme, _)) = text.split_once("://")
        && !matches!(scheme.to_ascii_lowercase().as_str(), "https" | "ssh")
    {
        return None;
    }
    if !takes_ssh_user(text) {
        return None;
    }
    let (host, path) = host_and_path(text)?;
    let typed = hosted(host, page_free(&path), gitlab_hosts)?;
    let target = text.split("/-/").next().unwrap_or(text).to_owned();
    Some(Typed {
        target,
        explicit: true,
        ..typed
    })
}

/// A path without a host: GitHub's `owner/name`, or a GitLab project.
fn bare(text: &str, gitlab_hosts: &[String], github: bool) -> Option<Typed> {
    let path = page_free(text.trim_matches('/'));
    if !path.split('/').all(fine_segment) {
        return None;
    }
    let gitlab_host = gitlab_hosts
        .first()
        .map_or(DEFAULT_GITLAB_HOST, String::as_str);
    match path.split('/').count() {
        2 if github || gitlab_hosts.is_empty() => Some(Typed {
            target: path.clone(),
            forge: Some(Forge::Github),
            host: GITHUB_HOST.to_owned(),
            path,
            explicit: false,
        }),
        2.. => Some(Typed {
            target: path.clone(),
            forge: Some(Forge::Gitlab),
            host: gitlab_host.to_owned(),
            path,
            explicit: false,
        }),
        _ => None,
    }
}

/// The repository at `path` on `host`, when both are well formed and a forge's
/// host has a path its forge has.
fn hosted(host: String, path: String, gitlab_hosts: &[String]) -> Option<Typed> {
    if !fine_host(&host) || !path.split('/').all(fine_segment) {
        return None;
    }
    let forge = classify(&format!("{host}/{path}"), ForgeSetting::Auto, gitlab_hosts)
        .map(|(forge, _, _)| forge);
    let forge_host = host == GITHUB_HOST
        || host == DEFAULT_GITLAB_HOST
        || gitlab_hosts
            .iter()
            .any(|known| known.eq_ignore_ascii_case(&host));
    if forge.is_none() && forge_host {
        return None;
    }
    Some(Typed {
        target: String::new(),
        forge,
        host,
        path,
        explicit: false,
    })
}

/// `path` without its `.git`, its trailing slashes and a browser page's
/// `/-/…` part.
fn page_free(path: &str) -> String {
    path.split("/-/")
        .next()
        .unwrap_or_default()
        .trim_matches('/')
        .trim_end_matches(".git")
        .to_owned()
}

/// Whether `host` is a host name, with an optional port. The `.` or `..` that
/// starts a local path is none.
fn fine_host(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with('.')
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
    use ensemblr_core::setup::{Check, CheckState, Fact, HostAccount, Role, TokenSource};

    use super::*;

    fn hosts(list: &[&str]) -> Vec<String> {
        list.iter().map(|host| (*host).to_owned()).collect()
    }

    fn typed(text: &str, gitlab: &[&str], github: bool) -> Option<Typed> {
        parse(text, &hosts(gitlab), github)
    }

    #[test]
    fn owner_and_name_is_github_unless_only_gitlab_is_signed_in() {
        let want = Some(Forge::Github);
        let got = typed("octocat/hello", &[], false).expect("a repository");
        assert_eq!((got.forge, got.target.as_str()), (want, "octocat/hello"));
        assert_eq!(got.host, "github.com");
        let both = typed("octocat/hello", &["gitlab.com"], true).expect("a repository");
        assert_eq!((both.forge, both.target.as_str()), (want, "octocat/hello"));
        let gitlab =
            typed("acme/api", &["git.corp.example", "gitlab.com"], false).expect("a repository");
        assert_eq!(gitlab.forge, Some(Forge::Gitlab));
        assert_eq!(
            gitlab.operand(),
            Operand::Hosted {
                host: "git.corp.example".to_owned(),
                path: "acme/api".to_owned()
            }
        );
    }

    #[test]
    fn a_nested_group_path_goes_to_the_first_gitlab_host_or_gitlab_com() {
        let got = typed("acme/platform/api", &[], true).expect("a repository");
        assert_eq!(got.forge, Some(Forge::Gitlab));
        assert_eq!(got.host, "gitlab.com");
        assert!(!got.explicit, "a bare path is never an explicit address");
        let own = typed("acme/platform/api", &["git.corp.example"], true).expect("a repository");
        assert_eq!(own.host, "git.corp.example");
        assert!(!own.explicit);
    }

    #[test]
    fn a_host_in_front_of_the_path_stays_and_is_classified() {
        let got = typed("gitlab.com/acme/platform/tools/api", &[], false).expect("a repository");
        assert_eq!(got.forge, Some(Forge::Gitlab));
        assert_eq!(got.target, "gitlab.com/acme/platform/tools/api");
        let own = typed("code/team/app", &["code"], false).expect("a repository");
        assert_eq!(
            (own.forge, own.host.as_str()),
            (Some(Forge::Gitlab), "code")
        );
        let hub = typed("github.com/octocat/hello", &[], false).expect("a repository");
        assert_eq!(hub.forge, Some(Forge::Github));
        let plain = typed("git.sr.ht/~sam/tool", &[], false);
        assert_eq!(plain, None, "~ is no path character");
        let plain = typed("git.example.org/sam/tool", &[], false).expect("a repository");
        assert_eq!(
            (plain.forge, plain.host.as_str()),
            (None, "git.example.org")
        );
    }

    #[test]
    fn urls_go_as_typed_without_their_page_part() {
        let want = "https://gitlab.com/acme/platform/api.git";
        let got = typed(want, &[], false).expect("a repository");
        assert_eq!(
            (got.forge, got.target.as_str()),
            (Some(Forge::Gitlab), want)
        );
        assert_eq!(got.path, "acme/platform/api");
        let page = typed(
            "https://gitlab.com/acme/platform/api/-/merge_requests/4",
            &[],
            false,
        )
        .expect("a repository");
        assert_eq!(page.target, "https://gitlab.com/acme/platform/api");
        for ssh in [
            "git@gitlab.com:acme/platform/api.git",
            "ssh://git@gitlab.com/acme/platform/api",
            "org-123@gitlab.com:acme/platform/api.git",
            ".bot@gitlab.com:acme/platform/api.git",
            "ssh://a.b_c@gitlab.com/acme/platform/api",
        ] {
            let got = typed(ssh, &[], false).expect("a repository");
            assert_eq!((got.forge, got.target.as_str()), (Some(Forge::Gitlab), ssh));
        }
        for hub in [
            "https://github.com/octocat/hello",
            "org-123@github.com:octocat/hello.git",
            ".bot@github.com:octocat/hello.git",
        ] {
            let got = typed(hub, &[], false).expect("a repository");
            assert_eq!((got.forge, got.target.as_str()), (Some(Forge::Github), hub));
            assert_eq!(got.operand(), Operand::Typed(hub.to_owned()));
        }
    }

    #[test]
    fn a_self_managed_or_unknown_host_is_accepted() {
        let own = typed(
            "https://git.corp.example/team/app.git",
            &["git.corp.example"],
            false,
        )
        .expect("a repository");
        assert_eq!(own.forge, Some(Forge::Gitlab));
        let plain =
            typed("https://git.example.org/sam/tool.git", &[], false).expect("a repository");
        assert_eq!(plain.forge, None);
        assert_eq!(plain.target, "https://git.example.org/sam/tool.git");
        let rootless = typed("me@git.example.org:tool.git", &[], false).expect("a repository");
        assert_eq!(rootless.target, "me@git.example.org:tool.git");
    }

    #[test]
    fn bad_input_names_no_repository() {
        for bad in [
            "",
            "acme",
            "acme/",
            "has space/x",
            "acme//api",
            "acme/.hidden",
            "https://gitlab.com/acme",
            "gitlab.com/acme",
            "https://github.com/acme/api/extra",
            "acme/ap!",
            "file:///tmp/x/y",
            "http://git.example.org/sam/tool",
            "-oProxyCommand/x",
            "-oProxyCommand=x@github.com:acme/api",
            "ssh://-oProxyCommand=x@github.com/acme/api",
            "a$b@github.com:acme/api",
            "org-123@github.com/acme/api",
            ".bot@github.com/acme/api",
            "./repo",
            "../repo",
            "./bot@github.com:acme/api",
            "../bot@github.com:acme/api",
        ] {
            assert_eq!(typed(bad, &[], true), None, "{bad:?}");
        }
    }

    #[test]
    fn the_signed_in_forges_are_github_first_then_each_gitlab_host() {
        let account = |host: &str| HostAccount {
            host: host.to_owned(),
            user: None,
            source: TokenSource::Stored,
        };
        let check = |id, state, facts| Check {
            id,
            state,
            role: Role::Needed,
            fixes: Vec::new(),
            facts,
            checked_at_ms: None,
            relevant: true,
        };
        let report = SetupReport {
            checks: vec![
                check(CheckId::GhSignedIn, CheckState::Passed, Vec::new()),
                check(
                    CheckId::GlabSignedIn,
                    CheckState::Passed,
                    vec![Fact::Accounts(vec![
                        account("gitlab.com"),
                        account("Git.Corp.Example"),
                    ])],
                ),
            ],
            ..SetupReport::default()
        };
        assert_eq!(
            sources(Some(&report), false),
            [
                Source::github(),
                Source::gitlab("gitlab.com"),
                Source::gitlab("git.corp.example")
            ]
        );
        let signed_out = SetupReport {
            checks: vec![check(CheckId::GhSignedIn, CheckState::Pending, Vec::new())],
            ..SetupReport::default()
        };
        assert_eq!(sources(Some(&signed_out), false), Vec::new());
        assert_eq!(sources(None, false), Vec::new());
    }
}
