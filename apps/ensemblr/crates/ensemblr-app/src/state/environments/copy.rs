//! Copying one Environment's settings and sign-ins to another (phase 19 §7.2,
//! §7.3, §7.4): what a copy would write, and the requests that do it. The
//! secret passes through the app once, never kept; Linear gets its own
//! authorization on the target instead of copied tokens.

use ensemblr_client::FleetView;
use ensemblr_client::across::{self, AcrossError};
use ensemblr_client::integrations::{KeyringState, SignInExport, SignInRef};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::EnvironmentId;
use ensemblr_core::config::copy::copyable;
use ensemblr_core::config::resolve::{Resolved, Source};
use ensemblr_core::integrations::InfisicalAccountId;

/// The host the GitLab row starts with.
pub(crate) const DEFAULT_GITLAB_HOST: &str = "gitlab.com";

/// What "Copy settings to…" would do: how many values it writes, and which
/// it leaves because they belong to one computer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CopyPlan {
    /// The values the user set that travel.
    pub(crate) count: usize,
    /// The keys of values the user set that stay: a theme, a font, a path to
    /// a program.
    pub(crate) left_out: Vec<&'static str>,
}

impl CopyPlan {
    /// The plan for `values`, a config's resolved settings.
    pub(crate) fn of(values: &[Resolved]) -> Self {
        let mut plan = Self::default();
        for set in values.iter().filter(|set| set.source == Source::Config) {
            if copyable(set.id) {
                plan.count += 1;
            } else {
                plan.left_out.push(set.id.key());
            }
        }
        plan
    }
}

/// The plan for `from`'s config as it stands.
///
/// # Errors
///
/// When `from` can't be reached or refuses.
pub(crate) async fn plan(from: &Client) -> Result<CopyPlan, ClientError> {
    let followed = from.subscribe_config().await?;
    let limit = from.automation_host().await?.limit;
    let plan = CopyPlan::of(&followed.start().values);
    Ok(CopyPlan {
        count: plan.count + usize::from(limit.is_some()),
        ..plan
    })
}

/// A sign-in that can be copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum What {
    /// A Kaneo credential copied without rotation.
    Kaneo {
        account: ensemblr_core::integrations::KaneoAccountId,
        label: String,
        expires_at: Option<i64>,
    },
    /// `gh`'s token for github.com.
    Gh,
    /// `glab`'s token for one GitLab host.
    Glab {
        /// The host the user typed, as `host_of` read it.
        host: String,
    },
    /// One Machine Identity.
    Infisical {
        /// Its id on the source.
        account: InfisicalAccountId,
        /// What the user calls it.
        label: String,
    },
    /// A fresh Linear authorization for the target.
    Linear,
}

/// The host `typed` names: a bare host or a URL, without scheme, path or
/// trailing slash, in lower case. `None` for nothing, or for what has a space
/// in it.
pub(crate) fn host_of(typed: &str) -> Option<String> {
    let trimmed = typed.trim();
    let without_scheme = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let host = without_scheme.split('/').next().unwrap_or_default();
    (!host.is_empty() && !host.contains(char::is_whitespace)).then(|| host.to_lowercase())
}

/// Copies `glab`'s token for `host` from `from` to `to`: `ExportSignIn { Glab }`
/// on `from`, `ImportGlabToken` on `to`. The token is held in memory for this
/// call and never logged or kept.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails, or `from` answers
/// with another sign-in.
pub(crate) async fn copy_glab(from: &Client, host: &str, to: &Client) -> Result<(), AcrossError> {
    let export = from
        .export_sign_in(SignInRef::Glab {
            host: host.to_owned(),
        })
        .await?;
    let SignInExport::Glab { host, token, .. } = export else {
        return Err(ClientError::Unexpected.into());
    };
    to.import_glab_token(host, token).await?;
    Ok(())
}

/// Whether the Environments `from` and `to` are both members of `view`'s
/// Fleet, which shares their Linear, Kaneo and Infisical accounts itself
/// (ADR 0259). `false` while there is no Fleet view.
pub(crate) fn same_fleet(view: Option<&FleetView>, from: EnvironmentId, to: EnvironmentId) -> bool {
    view.filter(|view| view.me.is_some()).is_some_and(|view| {
        let member = |id| {
            view.list
                .members
                .values()
                .any(|member| member.environment == id)
        };
        member(from) && member(to)
    })
}

/// The sign-ins of `held` to offer: all of them, or for a target in the
/// source's Fleet (`same_fleet`) only the forges', which the Fleet doesn't
/// share.
pub(crate) fn offered(held: &[What], same_fleet: bool) -> Vec<What> {
    held.iter()
        .filter(|what| !same_fleet || matches!(what, What::Gh | What::Glab { .. }))
        .cloned()
        .collect()
}

/// What `from` has to copy, and how `to` keeps secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SignIns {
    /// Every sign-in `from` holds.
    pub(crate) what: Vec<What>,
}

/// The sign-ins `from` holds: `gh`, `glab` and Linear always offer themselves, each
/// Machine Identity by its label.
///
/// # Errors
///
/// When `from` can't be reached or refuses.
pub(crate) async fn sign_ins(from: &Client) -> Result<SignIns, ClientError> {
    let info = from.integrations_overview().await?;
    let mut what = vec![
        What::Gh,
        What::Glab {
            host: DEFAULT_GITLAB_HOST.to_owned(),
        },
        What::Linear,
    ];
    what.extend(info.infisical.into_iter().map(|account| What::Infisical {
        account: account.id,
        label: account.label,
    }));
    what.extend(info.kaneo.iter().map(|account| What::Kaneo {
        account: account.id,
        label: crate::strings::integrations::kaneo::account_name(account, &info.kaneo),
        expires_at: account.expires_at,
    }));
    Ok(SignIns { what })
}

/// Whether `to` keeps secrets in the weaker file store: the dialog repeats
/// the Integrations pane's warning (ADR 0191).
///
/// # Errors
///
/// When `to` can't be reached or refuses.
pub(crate) async fn keeps_in_file(to: &Client) -> Result<bool, ClientError> {
    Ok(matches!(
        to.integrations_overview().await?.keyring,
        KeyringState::WeakFile
    ))
}

/// Copies `what` from `from` to `to`. `own` is this computer's Environment,
/// whose daemon catches Linear's callback; `open_url` opens Linear's page in
/// the browser here.
///
/// # Errors
///
/// When an Environment fails.
pub(crate) async fn copy_sign_in(
    own: &Client,
    from: &Client,
    what: &What,
    to: &Client,
    open_url: impl FnOnce(&str) + Send,
) -> Result<(), AcrossError> {
    match what {
        What::Kaneo { account, .. } => {
            let export = from
                .export_sign_in(SignInRef::Kaneo { account: *account })
                .await?;
            to.import_kaneo_sign_in(export).await?;
            Ok(())
        }
        What::Gh => across::copy_gh(from, to).await,
        What::Glab { host } => copy_glab(from, host, to).await,
        What::Infisical { account, .. } => across::copy_infisical(from, *account, to).await,
        What::Linear => across::linear_sign_in_for(own, to, open_url)
            .await
            .map(|_account| ()),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::config::spec::SettingId;
    use serde_json::json;

    use super::*;

    fn set(id: SettingId, source: Source) -> Resolved {
        Resolved {
            id,
            value: json!(true),
            source,
            locked: false,
        }
    }

    #[test]
    fn only_what_the_user_set_counts_and_machine_bound_values_are_named_as_left_out() {
        let values = [
            set(SettingId::DefaultModel, Source::Config),
            set(SettingId::FollowUpBehavior, Source::Config),
            set(SettingId::Theme, Source::Config),
            set(SettingId::Language, Source::BuiltIn),
        ];
        let plan = CopyPlan::of(&values);
        assert_eq!(plan.count, 2);
        assert_eq!(plan.left_out, [SettingId::Theme.key()]);
    }

    #[test]
    fn a_pasted_url_or_bare_host_becomes_the_host() {
        assert_eq!(host_of("gitlab.com"), Some("gitlab.com".to_owned()));
        assert_eq!(
            host_of(" https://Git.Acme.dev/group/repo "),
            Some("git.acme.dev".to_owned())
        );
        assert_eq!(
            host_of("git.acme.dev:8443"),
            Some("git.acme.dev:8443".to_owned())
        );
    }

    #[test]
    fn nothing_or_a_phrase_is_no_host() {
        assert_eq!(host_of("   "), None);
        assert_eq!(host_of("my gitlab"), None);
    }
}
