//! Builder A: Infisical in the daemon (plan §2.7). A Machine Identity is
//! this Machine's: its instance and client id in `infisical_accounts`, its
//! client secret in the keyring, its access token in memory only. A
//! Workspace's Secrets link is its worktree's `[infisical]` when that names
//! a project its Project's checkout links or the user linked through
//! Ensemblr, else the `[infisical]` in its Project's checkout, else that
//! checkout's `.infisical.json` (Detected, never written) unless dismissed
//! here (ADR 0175); the
//! Machine Identity that resolves it is the user's choice here, else the
//! one whose instance matches. A link's `site_url` is only matched, never
//! sent a request.
//!
//! Every terminal, run or setup script and compute-queue
//! job resolves its link live as it launches, concurrent resolutions of
//! one scope sharing one request, five seconds end to end; the last good
//! values are kept in the keyring as the fallback, used with
//! `infisical_fallback_used`, and a resolution never fails a launch.
//! Native chats never get these values.
//!
//! - `accounts`: the Machine Identities, their logins and tokens, and the
//!   projects they reach.
//! - `link`: a Workspace's link, where it comes from and which account
//!   resolves it; the local choice and dismissal.
//! - `resolve`: the live resolution at launch and its fallback.
//!
//! The frozen surface the other parts use: [`accounts`] (the feed).

pub(crate) mod account;
mod link;
mod resolve;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_infisical::{AccessToken, Client, Scope};
use ensemblr_protocol::{
    Failure, InfisicalAccountInfo, InfisicalProblem, IntegrationsFailure, IntegrationsRequest,
    Response,
};

use crate::shared::Shared;
use crate::state::lock;

pub(crate) use link::approve;
pub(crate) use resolve::{resolve, resolve_for_project};

/// How long adding, checking or listing may take.
const ASK_DEADLINE: Duration = Duration::from_secs(15);

/// How long a launch's resolution may take, end to end.
const RESOLVE_DEADLINE: Duration = Duration::from_secs(5);

/// How long before Infisical's expiry a token is no longer used.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

/// The Machine Identities' access tokens, the clients, the resolutions in
/// flight, and the names each Workspace's last resolution gave.
#[derive(Debug, Default)]
pub(crate) struct Infisical {
    /// Each account's access token and until when it is used.
    tokens: Mutex<HashMap<InfisicalAccountId, (AccessToken, Instant)>>,
    /// One client per instance and deadline.
    clients: Mutex<HashMap<(String, Duration), Arc<Client>>>,
    /// The resolutions running, by account and scope: each caller waits
    /// for the one running.
    running: Mutex<HashMap<(InfisicalAccountId, Scope), resolve::Waiting>>,
    /// The variables' names each Workspace's last resolution gave.
    names: Mutex<HashMap<WorkspaceId, Vec<String>>>,
    /// The worktree links already warned about, by Workspace, project id
    /// and site, so each is logged once.
    ignored: Mutex<HashSet<(WorkspaceId, String, String)>>,
}

impl Infisical {
    /// The client of `site` whose calls answer within `deadline`.
    fn client(&self, site: &str, deadline: Duration) -> Result<Arc<Client>, Failure> {
        let mut clients = lock(&self.clients);
        if let Some(client) = clients.get(&(site.to_owned(), deadline)) {
            return Ok(Arc::clone(client));
        }
        let client = Arc::new(Client::new(site, deadline).map_err(failure)?);
        clients.insert((site.to_owned(), deadline), Arc::clone(&client));
        Ok(client)
    }

    /// The names `workspace`'s last resolution gave.
    fn names(&self, workspace: WorkspaceId) -> Vec<String> {
        lock(&self.names)
            .get(&workspace)
            .cloned()
            .unwrap_or_default()
    }

    /// Whether this is the first time `workspace`'s worktree link to
    /// `project_id` at `site` is ignored.
    fn first_ignored(&self, workspace: WorkspaceId, project_id: &str, site: &str) -> bool {
        lock(&self.ignored).insert((workspace, project_id.to_owned(), site.to_owned()))
    }
}

/// The answer to one of Infisical's requests.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    use IntegrationsRequest as R;
    match request {
        R::InfisicalAddAccount {
            label,
            site_url,
            client_id,
            client_secret,
        } => account::add(shared, label, &site_url, &client_id, &client_secret).await,
        R::InfisicalCheckAccount { account } => account::check(shared, account).await,
        R::InfisicalRemoveAccount { account } => account::remove(shared, account).await,
        R::InfisicalProjects => Ok(account::projects(shared).await),
        R::InfisicalLinkStatus { workspace } => link::status(shared, workspace),
        R::ChooseInfisicalAccount { project, account } => link::choose(shared, project, account),
        R::DismissDetectedInfisical { project } => link::dismiss(shared, project),
        _ => Err(Failure::Unsupported),
    }
}

/// Every Machine Identity on this Machine.
pub(crate) fn accounts(shared: &Shared) -> Vec<InfisicalAccountInfo> {
    account::rows(shared)
        .into_iter()
        .map(account::Row::info)
        .collect()
}

/// The Machine Identity `account`, with its client secret, for another
/// Environment (ADR 0191).
pub(crate) async fn export(
    shared: &Shared,
    account: InfisicalAccountId,
) -> Result<ensemblr_protocol::SignInExport, Failure> {
    account::export(shared, account).await
}

/// The code for a client's `error`.
fn failure(error: ensemblr_infisical::Error) -> Failure {
    use ensemblr_infisical::Error as E;
    Failure::Integrations(match error {
        E::InsecureUrl => IntegrationsFailure::InfisicalInsecureUrl,
        E::Unauthorized => IntegrationsFailure::InfisicalAuthFailed,
        E::Unreachable | E::Unexpected => IntegrationsFailure::InfisicalUnreachable,
    })
}

/// Why a Machine Identity couldn't answer: Infisical's word, or the
/// keyring's before Infisical was asked. Only Infisical refuses the
/// credentials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
enum Trouble {
    /// Infisical's answer, or none.
    #[error(transparent)]
    Infisical(#[from] ensemblr_infisical::Error),
    /// The keyring didn't answer, so the client secret couldn't be read.
    #[error("the keyring couldn't give the client secret")]
    Keyring,
    /// The keyring answered without the client secret.
    #[error("the keyring holds no client secret for it")]
    SecretMissing,
}

impl Trouble {
    /// Whether Infisical refused the access token, which a new login may
    /// cure.
    const fn refused(self) -> bool {
        matches!(
            self,
            Self::Infisical(ensemblr_infisical::Error::Unauthorized)
        )
    }
}

/// The pane's word for `trouble`.
const fn problem(trouble: Trouble) -> InfisicalProblem {
    match trouble {
        Trouble::Infisical(ensemblr_infisical::Error::Unauthorized) => InfisicalProblem::AuthFailed,
        Trouble::Infisical(_) => InfisicalProblem::Unreachable,
        Trouble::Keyring => InfisicalProblem::KeyringUnavailable,
        Trouble::SecretMissing => InfisicalProblem::SecretMissing,
    }
}

/// Runs `work` with `client` on the blocking pool: the client blocks.
async fn blocking<T: Send + 'static>(
    client: Arc<Client>,
    work: impl FnOnce(&Client) -> Result<T, ensemblr_infisical::Error> + Send + 'static,
) -> Result<T, ensemblr_infisical::Error> {
    tokio::task::spawn_blocking(move || work(&client))
        .await
        .unwrap_or(Err(ensemblr_infisical::Error::Unreachable))
}
