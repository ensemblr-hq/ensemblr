//! What a runner lacks to read the issues a pickup takes: a tracker's
//! connection, a forge's CLI, or its sign-in.

use ensemblr_client::PickupNotice;
use ensemblr_client::integrations::SourceProblem;
use ensemblr_core::integrations::IssueSource;

/// What stands between a pickup and its issues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Lack {
    /// The tracker isn't connected there.
    Tracker(IssueSource),
    /// The CLI that reads the forge's issues isn't installed there.
    Cli(IssueSource),
    /// The forge's CLI isn't signed in to `host`.
    Forge {
        source: IssueSource,
        host: Option<String>,
    },
}

/// The name of the CLI that reads the issues of the forge `source`.
pub(crate) const fn cli(source: IssueSource) -> &'static str {
    match source {
        IssueSource::Gitlab => "glab",
        _ => "gh",
    }
}

/// The command that signs `source`'s CLI in to `host`.
pub(crate) fn sign_in_command(source: IssueSource, host: Option<&str>) -> String {
    match (source, host) {
        (IssueSource::Gitlab, Some(host)) => format!("glab auth login --hostname {host}"),
        (IssueSource::Gitlab, None) => "glab auth login".to_owned(),
        (_, Some(host)) if host != "github.com" => format!("gh auth login --hostname {host}"),
        _ => "gh auth login".to_owned(),
    }
}

/// The first thing `notices` say is lacking; `forge_host` is the repository's,
/// for a notice that names none.
pub(crate) fn lack(notices: &[PickupNotice], forge_host: Option<&str>) -> Option<Lack> {
    let signed_out = |source, host: Option<String>| {
        let host = host
            .filter(|host| !host.is_empty())
            .or_else(|| forge_host.map(str::to_owned));
        Lack::Forge { source, host }
    };
    notices.iter().find_map(|notice| match notice {
        PickupNotice::NotConnected { tracker } => Some(match tracker {
            IssueSource::Linear | IssueSource::Kaneo => Lack::Tracker(*tracker),
            IssueSource::Github | IssueSource::Gitlab => signed_out(*tracker, None),
        }),
        PickupNotice::Unread { tracker, problem } => match problem {
            SourceProblem::GhMissing | SourceProblem::GlabMissing => Some(Lack::Cli(*tracker)),
            SourceProblem::GhNotAuthenticated => Some(signed_out(*tracker, None)),
            SourceProblem::GlabNotAuthenticated { host } => {
                Some(signed_out(*tracker, Some(host.clone())))
            }
            _ => None,
        },
        _ => None,
    })
}
