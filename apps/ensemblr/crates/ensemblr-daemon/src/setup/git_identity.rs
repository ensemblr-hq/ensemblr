//! What the daemon does for git once `gh` is signed in (ADR 0199):
//! `gh auth setup-git`, so pushes over HTTPS use `gh`'s token, and, when the
//! user has no global git identity at all, the one GitHub knows them by.
//! A name or an email the user already set is never touched.

use std::ffi::OsStr;
use std::time::Duration;

use serde::Deserialize;

use crate::config::Config;
use crate::spawn;

/// How long each of these commands gets.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Why the identity was left alone when an include might hold it.
const INCLUDES_NOTE: &str = "Signed in. Your git config includes other files, so Ensemblr left your git name and email alone. Set them with `git config --global user.name \"Your Name\"` and `user.email`.";

#[derive(Debug, Deserialize)]
struct User {
    login: String,
    id: u64,
    name: Option<String>,
}

impl User {
    /// The account's name, or its login when it has none.
    fn display(&self) -> &str {
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.login)
    }

    /// GitHub's private address for the account.
    fn noreply(&self) -> String {
        format!("{}+{}@users.noreply.github.com", self.id, self.login)
    }
}

/// Whether git in `config` has no global identity to keep, so one may be
/// written. An include may hold the identity (`includeIf` only inside its own
/// repositories, which we can't see from here), so a config that has one and no
/// name or email is left alone rather than overridden.
///
/// # Errors
///
/// [`INCLUDES_NOTE`] when only includes could set one, so nothing we can read
/// does, or what reading git's config failed with.
async fn lacks_identity(config: &Config) -> Result<bool, String> {
    if global(config, &["--includes", "--get", "user.name"])
        .await?
        .is_some()
        || global(config, &["--includes", "--get", "user.email"])
            .await?
            .is_some()
    {
        return Ok(false);
    }
    if global(config, &["--get-regexp", "^include"])
        .await?
        .is_some()
    {
        return Err(INCLUDES_NOTE.to_owned());
    }
    Ok(true)
}

/// Sets git in `config` up to use the GitHub sign-in, and writes the account's
/// identity when there is none; what went wrong, in a line, if something did.
pub(super) async fn after_sign_in(config: &Config) -> Result<(), String> {
    let setup = text(config, &config.gh, ["auth", "setup-git"]).await?;
    tracing::debug!(output = %setup, "gh auth setup-git");
    if !lacks_identity(config).await? {
        return Ok(());
    }
    let json = text(config, &config.gh, ["api", "user"]).await?;
    let user: User = serde_json::from_str(&json)
        .map_err(|error| format!("couldn't read your GitHub account: {error}"))?;
    for (key, value) in [
        ("user.name", user.display().to_owned()),
        ("user.email", user.noreply()),
    ] {
        text(
            config,
            &config.git,
            ["config", "--global", key, value.as_str()],
        )
        .await?;
    }
    Ok(())
}

/// What `git config --global <query>` prints, if it finds anything.
async fn global(config: &Config, query: &[&str]) -> Result<Option<String>, String> {
    let key = query.last().copied().unwrap_or_default();
    let mut command = spawn::command(config, &config.git);
    command
        .envs(config.git_env.iter().map(|(name, value)| (name, value)))
        .args(["config", "--global"])
        .args(query);
    let output = tokio::time::timeout(TIMEOUT, command.output())
        .await
        .map_err(|_| format!("git took too long to read {key}"))?
        .map_err(|error| format!("couldn't run git: {error}"))?;
    // Exit 1 is "not set"; anything else is a real failure.
    match output.status.code() {
        Some(0) => Ok(
            Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
                .filter(|value| !value.is_empty()),
        ),
        Some(1) => Ok(None),
        _ => Err(format!(
            "git couldn't read {key}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

/// `program args`, its standard output when it succeeds.
async fn text<I, S>(config: &Config, program: &std::path::Path, args: I) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = spawn::command(config, program);
    command
        .envs(config.git_env.iter().map(|(name, value)| (name, value)))
        .args(args);
    let output = tokio::time::timeout(TIMEOUT, command.output())
        .await
        .map_err(|_| format!("{} took too long", program.display()))?
        .map_err(|error| format!("couldn't run {}: {error}", program.display()))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(format!(
            "{} failed: {}",
            program.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod tests;

/// Reads `host`'s GitLab identity using `config`, filling only a wholly absent global identity.
/// Uses commit email, then public email, and leaves git unchanged with a note when neither exists.
/// Returns an error when the account or git config cannot be read or written.
pub(crate) async fn after_glab_sign_in(config: &Config, host: &str) -> Result<(), String> {
    if !lacks_identity(config).await? {
        return Ok(());
    }
    let answer = crate::glab::api(config, host, "GET", "user", &[], None)
        .await
        .map_err(|_| "Couldn't read your GitLab account".to_owned())?;
    if !answer.ok() {
        return Err("Couldn't read your GitLab account".into());
    }
    let user: serde_json::Value = serde_json::from_slice(&answer.body)
        .map_err(|_| "Couldn't read your GitLab account".to_owned())?;
    let name = user
        .get("name")
        .and_then(serde_json::Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .or_else(|| user.get("username").and_then(serde_json::Value::as_str));
    let email = ["commit_email", "public_email"]
        .into_iter()
        .find_map(|field| {
            user.get(field)
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|email| !email.is_empty())
        });
    if email.is_none() {
        tracing::info!(
            "GitLab has no commit email or public email; global git identity was left unchanged. Set user.name and user.email with git config --global."
        );
    }
    if let (Some(name), Some(email)) = (name, email) {
        for (key, value) in [("user.name", name), ("user.email", email)] {
            text(config, &config.git, ["config", "--global", key, value]).await?;
        }
    }
    Ok(())
}
