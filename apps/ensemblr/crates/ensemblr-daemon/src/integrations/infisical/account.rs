//! The Machine Identities: `infisical_accounts` without their client
//! secrets, which are in the keyring, stored only once a login with them
//! worked; their access tokens in memory, used until a minute before
//! Infisical's expiry and logged in again once on a refusal; and the
//! projects they reach, merged, an account that can't list dropping out by
//! name. A row says how its last login went, whoever asked for it, so a
//! failure clears itself once one works; a keyring that can't give the
//! client secret is its own problem, never Infisical's refusal.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_infisical::{AccessToken, Client, normalize};
use ensemblr_protocol::{
    Failure, InfisicalAccountInfo, InfisicalEnvironment, InfisicalNarrowed, InfisicalProblem,
    InfisicalProject, IntegrationsFailure, IntegrationsResponse, Response, SecretValue,
};
use ensemblr_secrets::Secret;
use rusqlite::{OptionalExtension as _, params};

use super::{ASK_DEADLINE, EXPIRY_MARGIN, Trouble, blocking, failure, problem};
use crate::fleet::items::{self, Change};
use crate::integrations::{feed, local::keys};
use crate::shared::Shared;
use crate::state::{State, lock};
use crate::store::StoreError;

/// A Machine Identity's row.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub(super) id: InfisicalAccountId,
    label: String,
    pub(super) site_url: String,
    client_id: String,
    checked_at: Option<i64>,
    problem: Option<InfisicalProblem>,
}

impl Row {
    pub(super) fn info(self) -> InfisicalAccountInfo {
        InfisicalAccountInfo {
            id: self.id,
            label: self.label,
            site_url: self.site_url,
            client_id: self.client_id,
            checked_at: self.checked_at,
            problem: self.problem,
        }
    }
}

const fn problem_text(problem: InfisicalProblem) -> &'static str {
    match problem {
        InfisicalProblem::AuthFailed => "auth_failed",
        InfisicalProblem::Unreachable => "unreachable",
        InfisicalProblem::KeyringUnavailable => "keyring_unavailable",
        InfisicalProblem::SecretMissing => "secret_missing",
    }
}

fn problem_of(text: &str) -> Option<InfisicalProblem> {
    match text {
        "auth_failed" => Some(InfisicalProblem::AuthFailed),
        "unreachable" => Some(InfisicalProblem::Unreachable),
        "keyring_unavailable" => Some(InfisicalProblem::KeyringUnavailable),
        "secret_missing" => Some(InfisicalProblem::SecretMissing),
        _ => None,
    }
}

fn internal(error: &StoreError) -> Failure {
    tracing::warn!(%error, "the Machine Identities couldn't be read or written");
    Failure::Internal
}

/// What names a Machine Identity and says when it was added.
pub(crate) struct Identity {
    /// Its id here.
    pub(crate) id: InfisicalAccountId,
    /// What the user calls it.
    pub(crate) label: String,
    /// Its instance.
    pub(crate) site_url: String,
    /// Its client id.
    pub(crate) client_id: String,
    /// When it was added, in milliseconds since the epoch.
    pub(crate) added_at: i64,
}

/// Every Machine Identity of `shared`, for what a Fleet shares.
pub(crate) fn identities(shared: &Shared) -> Vec<Identity> {
    let read = shared.state.store().read(|sql| {
        let mut statement = sql.prepare(
            "SELECT id, label, site_url, client_id, added_at \
             FROM infisical_accounts ORDER BY added_at, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    });
    let rows = read.unwrap_or_else(|error| {
        tracing::warn!(%error, "the Machine Identities couldn't be read");
        Vec::new()
    });
    rows.into_iter()
        .filter_map(|(id, label, site_url, client_id, added_at)| {
            Some(Identity {
                id: id.parse().ok()?,
                label,
                site_url,
                client_id,
                added_at,
            })
        })
        .collect()
}

/// Returns identities from `shared` without hiding failed reads or invalid ids.
/// # Errors
/// Returns a storage or decoding failure.
pub(crate) fn try_identities(shared: &Shared) -> Result<Vec<Identity>, StoreError> {
    let rows = shared.state.store().read(|sql| {
        let mut statement = sql.prepare(
            "SELECT id, label, site_url, client_id, added_at \
             FROM infisical_accounts ORDER BY added_at, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })?;
    rows.into_iter()
        .map(|(id, label, site_url, client_id, added_at)| {
            Ok(Identity {
                id: id
                    .parse()
                    .map_err(|_| StoreError::Encode("invalid account id".into()))?,
                label,
                site_url,
                client_id,
                added_at,
            })
        })
        .collect()
}

/// Removes `account`, and every Project's choice of it, in the transaction
/// `sql`.
///
/// # Errors
///
/// Returns the database's failure.
pub(crate) fn delete_rows(
    sql: &rusqlite::Transaction<'_>,
    account: InfisicalAccountId,
) -> Result<(), StoreError> {
    let id = account.to_string();
    sql.execute("DELETE FROM infisical_accounts WHERE id = ?1", [&id])?;
    sql.execute("DELETE FROM infisical_choices WHERE account = ?1", [&id])?;
    Ok(())
}

/// Every Machine Identity, oldest first.
pub(super) fn rows(shared: &Shared) -> Vec<Row> {
    let read = shared.state.store().read(|sql| {
        let mut statement = sql.prepare(
            "SELECT id, label, site_url, client_id, checked_at, check_failure \
             FROM infisical_accounts ORDER BY added_at, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<i64>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    });
    let rows = read.unwrap_or_else(|error| {
        tracing::warn!(%error, "the Machine Identities couldn't be read");
        Vec::new()
    });
    rows.into_iter()
        .filter_map(|(id, label, site_url, client_id, checked_at, failure)| {
            Some(Row {
                id: id.parse().ok()?,
                label,
                site_url,
                client_id,
                checked_at,
                problem: failure.as_deref().and_then(problem_of),
            })
        })
        .collect()
}

/// The Machine Identity `account`.
pub(super) fn row(shared: &Shared, account: InfisicalAccountId) -> Result<Row, Failure> {
    rows(shared)
        .into_iter()
        .find(|row| row.id == account)
        .ok_or(Failure::Integrations(
            IntegrationsFailure::UnknownInfisicalAccount { account },
        ))
}

/// Logs `client_id` in at `site` with `secret`.
async fn login(
    client: Arc<Client>,
    client_id: &str,
    secret: &Secret,
) -> Result<AccessToken, ensemblr_infisical::Error> {
    let client_id = client_id.to_owned();
    let secret = secret.clone();
    blocking(client, move |client| {
        client.login(&client_id, secret.as_str().unwrap_or_default())
    })
    .await
}

/// Keeps `token` for `account` until a minute before it expires.
fn keep(shared: &Shared, account: InfisicalAccountId, token: AccessToken) {
    let until = Instant::now() + token.expires_in.saturating_sub(EXPIRY_MARGIN);
    lock(&shared.integrations.infisical.tokens).insert(account, (token, until));
}

/// Forgets `account`'s token, as Infisical refused it.
pub(crate) fn forget_token(shared: &Shared, account: InfisicalAccountId) {
    lock(&shared.integrations.infisical.tokens).remove(&account);
}

/// `account`'s access token: the one kept while it is good, else a new
/// login with the client secret in the keyring, whose outcome the row
/// keeps.
pub(super) async fn token(
    shared: &Shared,
    row: &Row,
    deadline: Duration,
) -> Result<AccessToken, Trouble> {
    let kept = lock(&shared.integrations.infisical.tokens)
        .get(&row.id)
        .filter(|(_, until)| Instant::now() < *until)
        .map(|(token, _)| token.clone());
    if let Some(token) = kept {
        return Ok(token);
    }
    let logged_in = fresh(shared, row, deadline).await;
    record(shared, row, logged_in.as_ref().err().copied());
    let token = logged_in?;
    keep(shared, row.id, token.clone());
    Ok(token)
}

/// A new login for `row` with its client secret.
async fn fresh(shared: &Shared, row: &Row, deadline: Duration) -> Result<AccessToken, Trouble> {
    let secret = match shared
        .integrations
        .keyring
        .get(&keys::infisical_client_secret(row.id))
        .await
    {
        Ok(Some(secret)) => secret,
        Ok(None) => return Err(Trouble::SecretMissing),
        Err(_) => return Err(Trouble::Keyring),
    };
    let client = shared
        .integrations
        .infisical
        .client(&row.site_url, deadline)
        .map_err(|_| ensemblr_infisical::Error::InsecureUrl)?;
    Ok(login(client, &row.client_id, &secret).await?)
}

/// `account`, for another Environment (ADR 0191): its row and its client
/// secret from the keyring. The one place a client secret leaves the daemon.
pub(super) async fn export(
    shared: &Shared,
    account: InfisicalAccountId,
) -> Result<ensemblr_protocol::SignInExport, Failure> {
    let row = row(shared, account)?;
    let secret = match shared
        .integrations
        .keyring
        .get(&keys::infisical_client_secret(account))
        .await
    {
        Ok(Some(secret)) => secret,
        Ok(None) => {
            return Err(Failure::Integrations(
                IntegrationsFailure::UnknownInfisicalAccount { account },
            ));
        }
        Err(_) => {
            let keyring = match shared.integrations.keyring.state() {
                ensemblr_protocol::KeyringState::Unavailable { problem } => problem,
                _ => ensemblr_protocol::KeyringProblem::NoKeyring,
            };
            return Err(Failure::Integrations(
                IntegrationsFailure::KeyringUnavailable { keyring },
            ));
        }
    };
    let info = row.info();
    Ok(ensemblr_protocol::SignInExport::Infisical {
        label: info.label,
        site_url: info.site_url,
        client_id: info.client_id,
        client_secret: SecretValue::new(secret.as_str().unwrap_or_default().to_owned()),
    })
}

/// Keeps how `row`'s last login went, when that changed, and tells the
/// pane.
fn record(shared: &Shared, row: &Row, trouble: Option<Trouble>) {
    let problem = trouble.map(problem);
    if problem == row.problem {
        return;
    }
    if let Some(trouble) = trouble {
        tracing::info!(account = %row.id, %trouble, "a Machine Identity couldn't log in");
    }
    let now = chrono::Utc::now().timestamp_millis();
    let written = shared.state.store().local(|sql| {
        sql.execute(
            "UPDATE infisical_accounts SET checked_at = ?2, check_failure = ?3 WHERE id = ?1",
            params![row.id.to_string(), now, problem.map(problem_text)],
        )?;
        Ok(())
    });
    match written {
        Ok(()) => feed::changed(shared),
        Err(error) => tracing::warn!(%error, "a Machine Identity's check couldn't be kept"),
    }
}

/// The item the Fleet shares for the Machine Identity `client_id` at
/// `site_url`.
fn item(site_url: &str, client_id: &str) -> ItemKey {
    ItemKey::Infisical {
        site_url: site_url.to_owned(),
        client_id: client_id.to_owned(),
    }
}

/// Adds the identity `client_id` at `site_url` to `shared` using `client_secret`,
/// with optional `label`, after logging in. Returns the integrations info.
/// In a Fleet the account goes to every member.
/// # Errors
/// Returns invalid identity, service, keyring or storage failures.
pub(super) async fn add(
    shared: &Arc<Shared>,
    label: Option<String>,
    site_url: &str,
    client_id: &str,
    client_secret: &SecretValue,
) -> Result<Response, Failure> {
    let site = normalize(site_url).map_err(failure)?;
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err(Failure::Integrations(
            IntegrationsFailure::InfisicalAuthFailed,
        ));
    }
    let secret = Secret::from(client_secret.expose().to_owned());
    let client = shared.integrations.infisical.client(&site, ASK_DEADLINE)?;
    let token = login(client, client_id, &secret).await.map_err(failure)?;
    let turn = shared.fleet.items.lock().await;
    let fleet_identities = if items::me(shared).is_some() {
        Some(try_identities(shared).map_err(|_| Failure::Internal)?)
    } else {
        None
    };
    let existing = match &fleet_identities {
        Some(identities) => identities
            .iter()
            .find(|row| row.site_url == site && row.client_id == client_id)
            .map(|row| row.id),
        None => rows(shared)
            .into_iter()
            .find(|row| row.site_url == site && row.client_id == client_id)
            .map(|row| row.id),
    };
    let id = existing.unwrap_or_else(|| InfisicalAccountId::from_uuid(uuid::Uuid::now_v7()));
    let label = label
        .map(|label| label.trim().to_owned())
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| host(&site));
    let now = chrono::Utc::now().timestamp_millis();
    let identities = fleet_identities.unwrap_or_else(|| identities(shared));
    let added_at = identities
        .iter()
        .find(|identity| identity.id == id)
        .map_or(now, |identity| identity.added_at);
    let change = Change {
        key: item(&site, client_id),
        me: items::me(shared),
        deleted: false,
        existing: existing.is_some(),
        fresh: added_at,
    };
    shared
        .integrations
        .keyring
        .set_and_commit(
            &keys::infisical_client_secret(id),
            &format!("Infisical {label}"),
            &secret,
            || {
                shared
                    .state
                    .store()
                    .local(|sql| {
                        sql.execute(
                            "INSERT INTO infisical_accounts \
                             (id, label, site_url, client_id, checked_at, check_failure, added_at) \
                             VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6) ON CONFLICT (id) DO UPDATE SET \
                             label = excluded.label, checked_at = excluded.checked_at, check_failure = NULL",
                            params![id.to_string(), label, site, client_id, now, added_at],
                        )?;
                        change.record(sql, Some(&id.to_string()))
                    })
                    .map_err(|error| internal(&error))
            },
        )
        .await?;
    drop(turn);
    crate::fleet::share_soon(shared);
    drop(secret);
    keep(shared, id, token);
    tracing::info!(account = %id, "a Machine Identity was added");
    feed::changed(shared);
    Ok(feed::overview(shared))
}

/// The host of `site`, a Machine Identity's label by default.
fn host(site: &str) -> String {
    let rest = site.split_once("://").map_or(site, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest).to_owned()
}

/// `InfisicalCheckAccount`: logs in again and says how it went → the info.
/// A keyring that didn't answer is asked again first, its unlock prompt
/// too, as the user asked.
pub(super) async fn check(
    shared: &Shared,
    account: InfisicalAccountId,
) -> Result<Response, Failure> {
    let row = row(shared, account)?;
    forget_token(shared, account);
    drop(shared.integrations.keyring.retry().await);
    let outcome = token(shared, &row, ASK_DEADLINE).await;
    let failure = outcome.err().map(problem);
    let now = chrono::Utc::now().timestamp_millis();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE infisical_accounts SET checked_at = ?2, check_failure = ?3 WHERE id = ?1",
                params![account.to_string(), now, failure.map(problem_text)],
            )?;
            Ok(())
        })
        .map_err(|error| internal(&error))?;
    feed::changed(shared);
    Ok(feed::overview(shared))
}

/// `InfisicalRemoveAccount`: its row, its client secret and its fallbacks
/// go, and every Project's choice of it → the info. In a Fleet it goes from
/// every member.
pub(super) async fn remove(
    shared: &Arc<Shared>,
    account: InfisicalAccountId,
) -> Result<Response, Failure> {
    let turn = shared.fleet.items.lock().await;
    let held = row(shared, account)?;
    let change = Change {
        key: item(&held.site_url, &held.client_id),
        me: items::me(shared),
        deleted: true,
        existing: true,
        fresh: 0,
    };
    shared
        .integrations
        .keyring
        .delete_prefix_and_commit(&keys::infisical_all(account), || {
            shared
                .state
                .store()
                .local(|sql| {
                    delete_rows(sql, account)?;
                    change.record(sql, None)
                })
                .map_err(|error| internal(&error))
        })
        .await?;
    drop(turn);
    crate::fleet::share_soon(shared);
    forget_token(shared, account);
    tracing::info!(%account, "a Machine Identity was removed");
    feed::changed(shared);
    Ok(feed::overview(shared))
}

/// `InfisicalProjects`: every account's projects, each tagged with it.
pub(super) async fn projects(shared: &Shared) -> Response {
    let mut projects = Vec::new();
    let mut narrowed = Vec::new();
    for row in rows(shared) {
        match listed(shared, &row).await {
            Ok(found) => projects.extend(found.into_iter().map(|project| {
                InfisicalProject {
                    account: row.id,
                    id: project.id,
                    name: project.name,
                    environments: project
                        .environments
                        .into_iter()
                        .map(|environment| InfisicalEnvironment {
                            slug: environment.slug,
                            name: environment.name,
                        })
                        .collect(),
                }
            })),
            Err(error) => narrowed.push(InfisicalNarrowed {
                account: row.id,
                label: row.label.clone(),
                problem: problem(error),
            }),
        }
    }
    Response::Integrations(IntegrationsResponse::InfisicalProjects { projects, narrowed })
}

/// `row`'s projects, logging in again once when its token is refused.
async fn listed(shared: &Shared, row: &Row) -> Result<Vec<ensemblr_infisical::Project>, Trouble> {
    let client = shared
        .integrations
        .infisical
        .client(&row.site_url, ASK_DEADLINE)
        .map_err(|_| ensemblr_infisical::Error::InsecureUrl)?;
    for attempt in 0..2 {
        let token = token(shared, row, ASK_DEADLINE).await?;
        let answer = blocking(Arc::clone(&client), move |client| client.projects(&token))
            .await
            .map_err(Trouble::from);
        match answer {
            Err(trouble) if trouble.refused() && attempt == 0 => {
                forget_token(shared, row.id);
            }
            answer => return answer,
        }
    }
    Err(ensemblr_infisical::Error::Unauthorized.into())
}

/// Whether `state` has the Machine Identity `account`.
pub(super) fn exists(state: &State, account: InfisicalAccountId) -> bool {
    state
        .store()
        .read(|sql| {
            Ok(sql
                .query_row(
                    "SELECT 1 FROM infisical_accounts WHERE id = ?1",
                    [account.to_string()],
                    |_| Ok(()),
                )
                .optional()?
                .is_some())
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::paths::Places;
    use ensemblr_infisical::fake::FakeInfisical;
    use ensemblr_protocol::{Failure, InfisicalProblem, SecretValue};
    use ensemblr_secrets::{Key, Secret, Store, StoreError};

    use super::{add, check, forget_token, projects, remove, rows};
    use crate::config::Config;
    use crate::integrations::local::keys;
    use crate::shared::Shared;

    const CLIENT_ID: &str = "machine-security-test";
    const ORIGINAL: &str = "original-client-secret";
    const REPLACEMENT: &str = "replacement-client-secret";

    async fn opened() -> (tempfile::TempDir, FakeInfisical, std::sync::Arc<Shared>) {
        let temp = tempfile::tempdir().unwrap();
        let fake = FakeInfisical::start().await.unwrap();
        fake.identity(CLIENT_ID, ORIGINAL);
        let shared =
            Shared::open(Config::new(Places::under(temp.path())).without_file_watching()).unwrap();
        (temp, fake, shared)
    }

    async fn added() -> (
        tempfile::TempDir,
        FakeInfisical,
        std::sync::Arc<Shared>,
        ensemblr_core::integrations::InfisicalAccountId,
    ) {
        let (temp, fake, shared) = opened().await;
        add(
            &shared,
            Some("Test".to_owned()),
            &fake.url(),
            CLIENT_ID,
            &SecretValue::new(ORIGINAL.to_owned()),
        )
        .await
        .unwrap();
        let account = rows(&shared)[0].id;
        (temp, fake, shared, account)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_keyring_without_the_client_secret_isnt_infisical_refusing_it() {
        let (_temp, fake, shared, account) = added().await;
        shared
            .integrations
            .keyring
            .delete_prefix(&keys::infisical_all(account))
            .await
            .unwrap();

        check(&shared, account).await.unwrap();
        assert_eq!(
            rows(&shared)[0].problem,
            Some(InfisicalProblem::SecretMissing)
        );
        assert_eq!(fake.logins(), 1, "Infisical isn't asked without a secret");
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_keyring_that_stops_answering_isnt_infisical_refusing_it() {
        let (_temp, fake, shared, account) = added().await;
        // The Secret Service went away under the daemon.
        shared
            .integrations
            .keyring
            .replace_for_tests(Store::memory_failing(StoreError::NoKeyring));

        check(&shared, account).await.unwrap();
        assert_eq!(
            rows(&shared)[0].problem,
            Some(InfisicalProblem::KeyringUnavailable)
        );
        assert_eq!(fake.logins(), 1, "Infisical isn't asked without a secret");
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failure_clears_itself_once_any_login_works() {
        let (_temp, fake, shared, account) = added().await;
        // As a check kept it while the keyring didn't answer.
        shared
            .state
            .store()
            .local(|sql| {
                sql.execute(
                    "UPDATE infisical_accounts SET check_failure = 'auth_failed'",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(rows(&shared)[0].problem, Some(InfisicalProblem::AuthFailed));
        forget_token(&shared, account);

        // Listing projects logs in again, and that works.
        drop(projects(&shared).await);
        assert_eq!(rows(&shared)[0].problem, None);
        assert_eq!(fake.logins(), 2);

        fake.reject_login();
        forget_token(&shared, account);
        drop(projects(&shared).await);
        assert_eq!(rows(&shared)[0].problem, Some(InfisicalProblem::AuthFailed));
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_account_insert_removes_the_provisional_client_secret() {
        let (_temp, fake, shared) = opened().await;
        shared
            .state
            .store()
            .local(|sql| {
                sql.execute_batch(
                    "CREATE TRIGGER fail_account_insert BEFORE INSERT ON infisical_accounts \
                     BEGIN SELECT RAISE(ABORT, 'test insert failure'); END;",
                )?;
                Ok(())
            })
            .unwrap();

        let answer = add(
            &shared,
            Some("Test".to_owned()),
            &fake.url(),
            CLIENT_ID,
            &SecretValue::new(ORIGINAL.to_owned()),
        )
        .await;
        assert_eq!(answer, Err(Failure::Internal));
        assert_eq!(
            shared
                .integrations
                .keyring
                .delete_prefix(&Key::new("infisical:"))
                .await
                .unwrap(),
            0
        );
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_account_update_restores_the_previous_client_secret() {
        let (_temp, fake, shared) = opened().await;
        add(
            &shared,
            Some("Test".to_owned()),
            &fake.url(),
            CLIENT_ID,
            &SecretValue::new(ORIGINAL.to_owned()),
        )
        .await
        .unwrap();
        let account = rows(&shared)[0].id;
        shared
            .state
            .store()
            .local(|sql| {
                sql.execute_batch(
                    "CREATE TRIGGER fail_account_update BEFORE UPDATE ON infisical_accounts \
                     BEGIN SELECT RAISE(ABORT, 'test update failure'); END;",
                )?;
                Ok(())
            })
            .unwrap();
        fake.identity(CLIENT_ID, REPLACEMENT);

        let answer = add(
            &shared,
            Some("Changed".to_owned()),
            &fake.url(),
            CLIENT_ID,
            &SecretValue::new(REPLACEMENT.to_owned()),
        )
        .await;
        assert_eq!(answer, Err(Failure::Internal));
        let kept = shared
            .integrations
            .keyring
            .get(&keys::infisical_client_secret(account))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(kept.as_str(), Some(ORIGINAL));
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_account_delete_restores_its_client_secret_and_fallbacks() {
        let (_temp, fake, shared) = opened().await;
        add(
            &shared,
            Some("Test".to_owned()),
            &fake.url(),
            CLIENT_ID,
            &SecretValue::new(ORIGINAL.to_owned()),
        )
        .await
        .unwrap();
        let account = rows(&shared)[0].id;
        let fallback = keys::infisical_fallback(account, "scope");
        shared
            .integrations
            .keyring
            .set(
                &fallback,
                "fallback",
                &Secret::from("cached-value".to_owned()),
            )
            .await
            .unwrap();
        shared
            .state
            .store()
            .local(|sql| {
                sql.execute_batch(
                    "CREATE TRIGGER fail_account_delete BEFORE DELETE ON infisical_accounts \
                     BEGIN SELECT RAISE(ABORT, 'test delete failure'); END;",
                )?;
                Ok(())
            })
            .unwrap();

        assert_eq!(remove(&shared, account).await, Err(Failure::Internal));
        assert!(rows(&shared).iter().any(|row| row.id == account));
        let client = shared
            .integrations
            .keyring
            .get(&keys::infisical_client_secret(account))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(client.as_str(), Some(ORIGINAL));
        let cached = shared
            .integrations
            .keyring
            .get(&fallback)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(cached.as_str(), Some("cached-value"));
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_keyring_cleanup_failure_keeps_the_account_for_retry() {
        let (_temp, fake, shared) = opened().await;
        add(
            &shared,
            Some("Test".to_owned()),
            &fake.url(),
            CLIENT_ID,
            &SecretValue::new(ORIGINAL.to_owned()),
        )
        .await
        .unwrap();
        let account = rows(&shared)[0].id;
        shared
            .integrations
            .keyring
            .replace_for_tests(Store::memory_failing(StoreError::NoKeyring));

        assert!(remove(&shared, account).await.is_err());
        assert!(rows(&shared).iter().any(|row| row.id == account));
        shared.close();
    }
}
