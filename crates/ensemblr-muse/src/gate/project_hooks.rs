//! The repository's own hooks, listed and switched off.

use serde_json::Value;

/// The kinds `hook/list` gives hooks a repository can't write. Another kind,
/// one a newer Muse adds included, is treated as the repository's.
const NOT_THE_REPOSITORYS: [&str; 3] = ["user", "managed", "plugin"];

/// What a start settled for the check after its session starts: the
/// repository's hooks it switched off, by their keys, and whether it added our
/// MCP server.
#[derive(Debug, Default)]
pub(crate) struct ProjectHooks {
    switched_off: Vec<String>,
    own_server: bool,
}

/// The keys of the hooks in a `hook/list` result that may be the repository's.
///
/// Takes the result and returns the keys.
///
/// # Errors
///
/// What is wrong with a list that can't be read, to show the user.
fn repository_keys(listed: &Value) -> Result<Vec<String>, String> {
    let unreadable = || "Muse didn't list its hooks in a form that can be checked.".to_owned();
    let rows = listed
        .get("hooks")
        .and_then(Value::as_array)
        .ok_or_else(unreadable)?;
    let mut keys = Vec::new();
    for row in rows {
        let kind = row.get("handlerKind").and_then(Value::as_str);
        let key = row.get("key").and_then(Value::as_str);
        let (Some(kind), Some(key)) = (kind, key) else {
            return Err(unreadable());
        };
        if !NOT_THE_REPOSITORYS.contains(&kind) {
            keys.push(key.to_owned());
        }
    }
    Ok(keys)
}

impl ProjectHooks {
    /// The hooks to switch off, from the `hook/list` result of a process that
    /// doesn't trust the repository.
    ///
    /// Takes the result and returns the hooks.
    ///
    /// # Errors
    ///
    /// What is wrong with a list that can't be read.
    pub(crate) fn discovered(listed: &Value) -> Result<Self, String> {
        Ok(Self {
            switched_off: repository_keys(listed)?,
            own_server: false,
        })
    }

    /// These hooks, for a start that added our MCP server when `added`.
    ///
    /// Takes whether it did.
    pub(crate) fn expecting_own_server(mut self, added: bool) -> Self {
        self.own_server = added;
        self
    }

    /// Whether the start added our MCP server.
    pub(crate) const fn expects_own_server(&self) -> bool {
        self.own_server
    }

    /// The keys switched off.
    pub(crate) fn keys(&self) -> &[String] {
        &self.switched_off
    }

    /// Checks a session's `hook/list` result against the hooks switched off.
    ///
    /// Keys are compared, because Muse still lists a switched-off hook as
    /// `enabled`.
    ///
    /// Takes the result.
    ///
    /// # Errors
    ///
    /// Why the session mustn't run: a repository hook that isn't switched off,
    /// or a list that can't be read.
    pub(crate) fn check(&self, listed: &Value) -> Result<(), String> {
        match repository_keys(listed)?
            .into_iter()
            .find(|key| !self.switched_off.contains(key))
        {
            Some(key) => Err(format!(
                "A hook of this repository would run beside Ensemblr's checks: {key}. Start the \
                 Session again."
            )),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::ProjectHooks;

    /// One `hook/list` row, as Muse 1.5.5 writes it.
    ///
    /// Takes the origin and key, and returns the row.
    fn row(kind: &str, key: &str) -> Value {
        json!({"key": key, "event": "preToolUse", "handlerKind": kind, "enabled": true})
    }

    /// A `hook/list` result holding `rows`.
    ///
    /// Takes the rows and returns the result.
    fn listed(rows: &[Value]) -> Value {
        json!({"hooks": rows})
    }

    #[test]
    fn a_switched_off_repository_hook_passes_though_muse_still_lists_it_enabled() {
        let discovered = ProjectHooks::discovered(&listed(&[
            row("project", "/r/.muse/hooks.json:pre_tool_use:def-1"),
            row("user", "/c/settings.json:pre_tool_use:def-2"),
        ]))
        .expect("readable");

        assert_eq!(
            discovered.keys(),
            ["/r/.muse/hooks.json:pre_tool_use:def-1"]
        );
        assert_eq!(
            discovered.check(&listed(&[row(
                "project",
                "/r/.muse/hooks.json:pre_tool_use:def-1"
            )])),
            Ok(())
        );
        assert_eq!(discovered.check(&listed(&[])), Ok(()));
    }

    #[test]
    fn a_hook_that_wasnt_switched_off_is_refused() {
        let discovered =
            ProjectHooks::discovered(&listed(&[row("project", "old")])).expect("readable");

        for kind in ["project", "workspace"] {
            let refusal = discovered.check(&listed(&[row(kind, "new")]));
            assert!(
                refusal.is_err_and(|reason| reason.contains("new")),
                "{kind}"
            );
        }
    }

    #[test]
    fn a_list_that_cant_be_read_is_refused() {
        for unreadable in [
            json!({}),
            json!({"hooks": "none"}),
            json!({"hooks": [{"key": "k"}]}),
            json!({"hooks": [{"handlerKind": "project"}]}),
        ] {
            assert!(
                ProjectHooks::discovered(&unreadable).is_err(),
                "{unreadable}"
            );
            assert!(
                ProjectHooks::default().check(&unreadable).is_err(),
                "{unreadable}"
            );
        }
    }
}
