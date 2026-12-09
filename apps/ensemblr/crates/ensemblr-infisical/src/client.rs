//! The three calls, over one `ureq` agent whose deadline covers the whole
//! answer, its body included, so a stalled body can't hang a launch
//! (Ensemblr 0.2's ADR 0051 §4). Only the status and the fields named here
//! are read; a body never reaches an [`Error`].

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use ensemblr_secrets::Secret;
use serde::Deserialize;
use zeroize::Zeroizing;

use crate::{Error, normalize};

/// The most an answer may hold.
const MAX_ANSWER: u64 = 16 * 1024 * 1024;

/// A client of one instance.
pub struct Client {
    site: String,
    agent: ureq::Agent,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("site", &self.site)
            .finish_non_exhaustive()
    }
}

/// The longest a token is taken to live, a day: an instance's answer
/// past it (up to `u64::MAX` seconds) would overflow the clock a caller
/// adds it to, and a refused token is logged in again anyway.
const MAX_LIFETIME: Duration = Duration::from_hours(24);

/// A Machine Identity's access token: kept in memory only, never shown.
#[derive(Clone)]
pub struct AccessToken {
    token: Secret,
    /// How long Infisical said it lives, at most a day.
    pub expires_in: Duration,
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessToken")
            .field("expires_in", &self.expires_in)
            .finish_non_exhaustive()
    }
}

impl AccessToken {
    /// The token `token`, living `expires_in`: tests' and fakes'.
    #[must_use]
    pub const fn new(token: Secret, expires_in: Duration) -> Self {
        Self { token, expires_in }
    }

    fn bearer(&self) -> Zeroizing<String> {
        Zeroizing::new(format!(
            "Bearer {}",
            self.token.as_str().unwrap_or_default()
        ))
    }
}

/// A project a Machine Identity reaches.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Project {
    /// Infisical's id of it.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its environments.
    #[serde(default)]
    pub environments: Vec<Environment>,
}

/// One of a project's environments.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Environment {
    /// Its slug: `dev`.
    pub slug: String,
    /// Its name.
    pub name: String,
}

/// Which secrets: a project's environment, at a path, its subfolders too
/// when `recursive`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Scope {
    /// The project's id.
    pub project_id: String,
    /// The environment's slug.
    pub environment: String,
    /// The folder, `/` for the top.
    pub path: String,
    /// Its subfolders too.
    pub recursive: bool,
}

/// A scope's secrets.
#[derive(Debug, Default)]
pub struct Secrets {
    /// Each name and its value, a folder's own over what it imports, in
    /// name order.
    pub values: Vec<(String, Secret)>,
    /// The names whose values Infisical hides from this identity: skipped.
    pub hidden: Vec<String>,
}

impl Client {
    /// A client of the instance `site`, every call answering within
    /// `deadline`. Disables proxying for loopback HTTP so credentials stay
    /// on the host. Disables redirects so credentials stay on the instance.
    ///
    /// # Errors
    ///
    /// [`Error::InsecureUrl`] when `site` isn't an instance's address.
    pub fn new(site: &str, deadline: Duration) -> Result<Self, Error> {
        let site = normalize(site)?;
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(deadline))
            .http_status_as_error(false)
            .max_redirects(0)
            .user_agent(concat!("ensemblr/", env!("CARGO_PKG_VERSION")));
        let config = if site.starts_with("http://") {
            config.proxy(None)
        } else {
            config
        };
        let agent = config.build().into();
        Ok(Self { site, agent })
    }

    /// Logs the Machine Identity `client_id` in with `client_secret`.
    ///
    /// # Errors
    ///
    /// [`Error::Unauthorized`] when Infisical refuses it, else as every
    /// call.
    pub fn login(&self, client_id: &str, client_secret: &str) -> Result<AccessToken, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Login {
            access_token: String,
            expires_in: u64,
        }
        let body = Zeroizing::new(
            serde_json::to_vec(&serde_json::json!({
                "clientId": client_id,
                "clientSecret": client_secret,
            }))
            .map_err(|_| Error::Unexpected)?,
        );
        let answer = self
            .agent
            .post(format!("{}/api/v1/auth/universal-auth/login", self.site))
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .send(&body[..]);
        let body = read(answer)?;
        let login: Login = serde_json::from_slice(&body).map_err(|_| Error::Unexpected)?;
        Ok(AccessToken {
            token: Secret::from(login.access_token),
            expires_in: lifetime(login.expires_in),
        })
    }

    /// Every Secrets Management project `token`'s identity reaches, each
    /// with its environments: `/api/v1/projects`, or `/api/v1/workspace`
    /// when an older instance has no such route. A KMS, certificate or
    /// other kind of project holds no secrets, so it isn't one.
    ///
    /// # Errors
    ///
    /// As every call.
    pub fn projects(&self, token: &AccessToken) -> Result<Vec<Project>, Error> {
        match self.projects_at(token, "v1/projects") {
            Err(Missing::NotFound) => self.projects_at(token, "v1/workspace"),
            other => other,
        }
        .map_err(Missing::error)
    }

    fn projects_at(&self, token: &AccessToken, endpoint: &str) -> Result<Vec<Project>, Missing> {
        #[derive(Deserialize)]
        struct Projects {
            #[serde(alias = "workspaces")]
            projects: Vec<Listed>,
        }
        #[derive(Deserialize)]
        struct Listed {
            #[serde(flatten)]
            project: Project,
            /// Its kind; an instance older than project kinds has none.
            #[serde(default, rename = "type")]
            kind: Option<String>,
        }
        let answer = self
            .agent
            .get(format!("{}/api/{endpoint}", self.site))
            .header("Accept", "application/json")
            .header("Authorization", token.bearer().as_str())
            .call();
        let body = read_or_missing(answer)?;
        let projects: Projects =
            serde_json::from_slice(&body).map_err(|_| Missing::Error(Error::Unexpected))?;
        Ok(projects
            .projects
            .into_iter()
            .filter(|listed| listed.kind.as_deref().is_none_or(|kind| kind == SECRETS))
            .map(|listed| listed.project)
            .collect())
    }

    /// The secrets of `scope`, references expanded: `/api/v4/secrets`, or
    /// `/api/v3/secrets/raw` when an older instance has no v4.
    ///
    /// # Errors
    ///
    /// As every call.
    pub fn secrets(&self, token: &AccessToken, scope: &Scope) -> Result<Secrets, Error> {
        match self.secrets_at(token, scope, &V4) {
            Err(Missing::NotFound) => self.secrets_at(token, scope, &V3),
            other => other,
        }
        .map_err(Missing::error)
    }

    fn secrets_at(
        &self,
        token: &AccessToken,
        scope: &Scope,
        endpoint: &SecretsEndpoint,
    ) -> Result<Secrets, Missing> {
        let recursive = if scope.recursive { "true" } else { "false" };
        let answer = self
            .agent
            .get(format!("{}/api/{}", self.site, endpoint.path))
            .query(endpoint.project, &scope.project_id)
            .query("environment", &scope.environment)
            .query("secretPath", &scope.path)
            .query("recursive", recursive)
            .query("expandSecretReferences", "true")
            .query(endpoint.imports, "true")
            .header("Accept", "application/json")
            .header("Authorization", token.bearer().as_str())
            .call();
        let body = read_or_missing(answer)?;
        let answer: SecretsAnswer =
            serde_json::from_slice(&body).map_err(|_| Missing::Error(Error::Unexpected))?;
        Ok(answer.into_secrets())
    }
}

/// A Secrets Management project's `type`.
const SECRETS: &str = "secret-manager";

/// One of the routes that list a scope's secrets, with the names its query
/// gives the project and the imports.
struct SecretsEndpoint {
    path: &'static str,
    project: &'static str,
    imports: &'static str,
}

/// Today's route.
const V4: SecretsEndpoint = SecretsEndpoint {
    path: "v4/secrets",
    project: "projectId",
    imports: "includeImports",
};

/// An older instance's: without `include_imports` it leaves out what a
/// folder imports.
const V3: SecretsEndpoint = SecretsEndpoint {
    path: "v3/secrets/raw",
    project: "workspaceId",
    imports: "include_imports",
};

/// A route's refusal: missing, so an older one is asked.
enum Missing {
    NotFound,
    Error(Error),
}

impl Missing {
    const fn error(self) -> Error {
        match self {
            Self::NotFound => Error::Unexpected,
            Self::Error(error) => error,
        }
    }
}

#[derive(Deserialize)]
struct SecretsAnswer {
    #[serde(default)]
    secrets: Vec<RawSecret>,
    #[serde(default)]
    imports: Vec<Import>,
}

#[derive(Deserialize)]
struct Import {
    #[serde(default)]
    secrets: Vec<RawSecret>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(clippy::struct_field_names, reason = "Infisical's own names")]
struct RawSecret {
    secret_key: String,
    #[serde(default)]
    secret_value: Option<String>,
    #[serde(default)]
    secret_value_hidden: bool,
}

impl SecretsAnswer {
    /// The values, a folder's own over the ones it imports, by name: one
    /// winner per name, then hidden or not, so a hidden own secret also
    /// keeps out an import of the same name.
    fn into_secrets(self) -> Secrets {
        // `None` for a value hidden from this identity.
        let mut winners: BTreeMap<String, Option<Secret>> = BTreeMap::new();
        let imported = self.imports.into_iter().flat_map(|import| import.secrets);
        for raw in imported.chain(self.secrets) {
            let value = if raw.secret_value_hidden {
                None
            } else if let Some(value) = raw.secret_value {
                Some(Secret::from(value))
            } else {
                continue;
            };
            winners.insert(raw.secret_key, value);
        }
        let mut secrets = Secrets::default();
        for (name, value) in winners {
            match value {
                Some(value) => secrets.values.push((name, value)),
                None => secrets.hidden.push(name),
            }
        }
        secrets
    }
}

/// The whole body of a 2xx answer, or [`Missing::NotFound`] for a 404.
fn read_or_missing(
    answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Zeroizing<Vec<u8>>, Missing> {
    match answer {
        Ok(mut answer) if answer.status().as_u16() == 404 => {
            drop(answer.body_mut().read_to_vec());
            Err(Missing::NotFound)
        }
        answer => read(answer).map_err(Missing::Error),
    }
}

/// The whole body of a 2xx answer.
fn read(
    answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    let mut answer = answer.map_err(|_| Error::Unreachable)?;
    let status = answer.status().as_u16();
    let body = answer
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER)
        .read_to_vec()
        .map(Zeroizing::new)
        .map_err(|_| Error::Unreachable)?;
    match status {
        200..=299 => Ok(body),
        401 | 403 => Err(Error::Unauthorized),
        408 | 429 | 500..=599 => Err(Error::Unreachable),
        _ => Err(Error::Unexpected),
    }
}

/// `seconds` from a login's `expiresIn`, at most [`MAX_LIFETIME`].
fn lifetime(seconds: u64) -> Duration {
    Duration::from_secs(seconds).min(MAX_LIFETIME)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{SecretsAnswer, lifetime};

    #[test]
    fn a_huge_lifetime_is_cut_to_a_day_so_the_clock_can_take_it() {
        assert_eq!(lifetime(7200), Duration::from_secs(7200));
        assert_eq!(lifetime(u64::MAX), Duration::from_hours(24));
        assert!(Instant::now().checked_add(lifetime(u64::MAX)).is_some());
    }

    #[test]
    fn a_folders_own_secrets_win_over_imports_and_hidden_ones_are_skipped() {
        let answer: SecretsAnswer = serde_json::from_str(
            r#"{"secrets": [
                    {"secretKey": "API_KEY", "secretValue": "own"},
                    {"secretKey": "HIDDEN", "secretValue": "", "secretValueHidden": true}
                ],
                "imports": [{"secretPath": "/shared", "secrets": [
                    {"secretKey": "API_KEY", "secretValue": "imported"},
                    {"secretKey": "SHARED", "secretValue": "shared"}
                ]}]}"#,
        )
        .unwrap();

        let secrets = answer.into_secrets();
        let values: Vec<(&str, &str)> = secrets
            .values
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str().unwrap()))
            .collect();
        assert_eq!(values, [("API_KEY", "own"), ("SHARED", "shared")]);
        assert_eq!(secrets.hidden, ["HIDDEN"]);
    }

    #[test]
    fn a_hidden_own_secret_keeps_out_an_import_and_a_visible_one_unhides_it() {
        let answer: SecretsAnswer = serde_json::from_str(
            r#"{"secrets": [
                    {"secretKey": "DB_URL", "secretValue": "", "secretValueHidden": true},
                    {"secretKey": "API_URL", "secretValue": "own"}
                ],
                "imports": [{"secretPath": "/shared", "secrets": [
                    {"secretKey": "DB_URL", "secretValue": "staging"},
                    {"secretKey": "API_URL", "secretValue": "", "secretValueHidden": true}
                ]}]}"#,
        )
        .unwrap();

        let secrets = answer.into_secrets();
        let values: Vec<(&str, &str)> = secrets
            .values
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str().unwrap()))
            .collect();
        assert_eq!(values, [("API_URL", "own")]);
        assert_eq!(secrets.hidden, ["DB_URL"]);
    }
}
