//! Repository keys accepted by the machine commands.

use ensemblr_client::Client;
use ensemblr_core::project_key;

use crate::{CliError, refs};

/// Resolves `projects` to unique origin keys, preserving missing and ambiguous Project errors.
/// Returns canonical repository keys, or a usage or daemon error.
pub(super) async fn resolve(client: &Client, projects: &[String]) -> Result<Vec<String>, CliError> {
    let mut keys = Vec::new();
    for typed in projects {
        let key = if let Some(key) = canonical(typed) {
            key
        } else {
            let known = client.list_projects().await?;
            let id = refs::pick(
                typed,
                known.iter().map(|it| (it.id, it.name.as_str())),
                "Project",
                "ensemblr project list",
            )?;
            known
                .iter()
                .find(|it| it.id == id)
                .and_then(|it| it.origin.as_deref())
                .and_then(canonical)
                .ok_or_else(|| {
                    CliError::Usage(format!(
                        "Project {typed:?} has no readable origin; it follows the default Machine"
                    ))
                })?
        };
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    Ok(keys)
}

/// Reads a canonical `host/path` from `text`, returning none for URLs and local paths.
fn canonical(text: &str) -> Option<String> {
    let (host, path) = text.split_once('/')?;
    if host.is_empty()
        || host.starts_with('.')
        || host.contains(['@', '?', '#'])
        || path
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
        || text.contains(['?', '#'])
    {
        return None;
    }
    let normalized = project_key::normalize(&format!("https://{text}"))?;
    (normalized == text.to_lowercase()).then_some(normalized)
}

#[cfg(test)]
mod tests {
    use super::canonical;

    /// Canonical repository keys work without treating local paths as hosts.
    #[test]
    fn canonical_keys_work_without_a_clone_and_local_paths_do_not() {
        assert_eq!(
            canonical("git.example.test/group/sub/website"),
            Some("git.example.test/group/sub/website".to_owned())
        );
        for invalid in [
            "./website",
            "../website",
            "/srv/website",
            "https://git.test/a/b",
            "git.test/a?token=x",
            "git.test/a#branch",
            "git.test/a/../b",
            "git.test/a//b",
        ] {
            assert_eq!(canonical(invalid), None, "{invalid}");
        }
    }
}
