//! Pi's built-in tools under the names and arguments Claude Code's have,
//! so approval, Grants and Outputs read them as they read Claude's.
//!
//! | Pi | Claude Code's |
//! | --- | --- |
//! | `read {path, offset, limit}` | `Read {file_path, offset, limit}` |
//! | `write {path, content}` | `Write {file_path, content}` |
//! | `edit {path, edits: [{oldText, newText}]}` | `MultiEdit {file_path, edits: [{old_string, new_string}]}` |
//! | `bash {command, timeout}` (seconds) | `Bash {command, timeout}` (milliseconds) |
//! | `grep {pattern, path, glob}` | `Grep {pattern, path, glob}` |
//! | `find {pattern, path}` | `Glob {pattern, path}` |
//! | `ls {path}` | `LS {path}` |
//!
//! Paths become absolute the way Pi resolves them: a leading `@` is
//! dropped, `~` is the user's home, and anything relative is under the
//! working directory. MCP tools are already `mcp__<server>__<tool>`; they,
//! `AskUserQuestion` and every other tool keep their name and arguments.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// Where a relative path is resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Paths {
    /// The session's working directory.
    pub(crate) working_directory: PathBuf,
    /// The user's home, for `~`; `None` leaves `~` paths as they are.
    pub(crate) home: Option<PathBuf>,
}

impl Paths {
    /// `path` made absolute, as Pi's tools resolve it.
    fn absolute(&self, path: &str) -> String {
        let path = path.strip_prefix('@').unwrap_or(path);
        let resolved = match (path, &self.home, path.strip_prefix("~/")) {
            ("~", Some(home), _) => home.clone(),
            (_, Some(home), Some(rest)) => home.join(rest),
            (path, ..) if Path::new(path).is_absolute() => PathBuf::from(path),
            (path, ..) if path.starts_with('~') => PathBuf::from(path),
            (path, ..) => self.working_directory.join(path),
        };
        resolved.to_string_lossy().into_owned()
    }
}

/// The tool and arguments the daemon knows a call of Pi's `name` with
/// `input` as.
pub(crate) fn translate(name: &str, input: &Value, paths: &Paths) -> (String, Value) {
    let field = |key: &str| input.get(key).filter(|value| !value.is_null());
    let path = |key: &str| {
        field(key)
            .and_then(Value::as_str)
            .map(|path| paths.absolute(path))
    };
    let mut out = Map::new();
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            out.insert(key.to_owned(), value);
        }
    };
    let renamed = match name {
        "read" => {
            put("file_path", path("path").map(Value::from));
            put("offset", field("offset").cloned());
            put("limit", field("limit").cloned());
            "Read"
        }
        "write" => {
            put("file_path", path("path").map(Value::from));
            put("content", field("content").cloned());
            "Write"
        }
        "edit" => {
            put("file_path", path("path").map(Value::from));
            put("edits", Some(Value::Array(edits(input))));
            "MultiEdit"
        }
        "bash" => {
            put("command", field("command").cloned());
            let millis = field("timeout")
                .and_then(Value::as_f64)
                .map(|seconds| (seconds * 1000.0).round());
            put("timeout", millis.map(Value::from));
            "Bash"
        }
        "grep" => {
            put("pattern", field("pattern").cloned());
            put("path", path("path").map(Value::from));
            put("glob", field("glob").cloned());
            "Grep"
        }
        "find" => {
            put("pattern", field("pattern").cloned());
            put("path", path("path").map(Value::from));
            "Glob"
        }
        "ls" => {
            let listed = path("path")
                .unwrap_or_else(|| paths.working_directory.to_string_lossy().into_owned());
            put("path", Some(listed.into()));
            "LS"
        }
        other => return (other.to_owned(), input.clone()),
    };
    (renamed.to_owned(), Value::Object(out))
}

/// An edit's replacements as `MultiEdit`'s, including the single
/// `oldText`/`newText` older Pi models still send at the top level.
fn edits(input: &Value) -> Vec<Value> {
    let replacement = |edit: &Value| {
        json!({
            "old_string": edit.get("oldText").cloned().unwrap_or(Value::Null),
            "new_string": edit.get("newText").cloned().unwrap_or(Value::Null),
        })
    };
    let mut edits: Vec<Value> = input
        .get("edits")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(replacement)
        .collect();
    if input.get("oldText").is_some() {
        edits.push(replacement(input));
    }
    edits
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Paths, translate};

    fn paths() -> Paths {
        Paths {
            working_directory: "/work".into(),
            home: Some("/home/user".into()),
        }
    }

    #[test]
    fn pis_tools_take_claude_codes_names_and_arguments() {
        let cases = [
            (
                "read",
                json!({"path": "a.txt", "offset": 3, "limit": null}),
                "Read",
                json!({"file_path": "/work/a.txt", "offset": 3}),
            ),
            (
                "write",
                json!({"path": "/tmp/b", "content": "hi\n"}),
                "Write",
                json!({"file_path": "/tmp/b", "content": "hi\n"}),
            ),
            (
                "edit",
                json!({"path": "~/c.md", "edits": [{"oldText": "a", "newText": "b"}]}),
                "MultiEdit",
                json!({"file_path": "/home/user/c.md",
                       "edits": [{"old_string": "a", "new_string": "b"}]}),
            ),
            (
                "edit",
                json!({"path": "@d", "oldText": "x", "newText": "y"}),
                "MultiEdit",
                json!({"file_path": "/work/d", "edits": [{"old_string": "x", "new_string": "y"}]}),
            ),
            (
                "bash",
                json!({"command": "sleep 30", "timeout": 1.5}),
                "Bash",
                json!({"command": "sleep 30", "timeout": 1500.0}),
            ),
            (
                "bash",
                json!({"command": "ls", "timeout": null}),
                "Bash",
                json!({"command": "ls"}),
            ),
            (
                "grep",
                json!({"pattern": "fn", "path": "src", "glob": "*.rs", "limit": 5}),
                "Grep",
                json!({"pattern": "fn", "path": "/work/src", "glob": "*.rs"}),
            ),
            (
                "find",
                json!({"pattern": "*.md"}),
                "Glob",
                json!({"pattern": "*.md"}),
            ),
            ("ls", json!({}), "LS", json!({"path": "/work"})),
            (
                "mcp__computer_use__screenshot",
                json!({"x": 1}),
                "mcp__computer_use__screenshot",
                json!({"x": 1}),
            ),
        ];
        for (name, input, renamed, translated) in cases {
            assert_eq!(
                translate(name, &input, &paths()),
                (renamed.to_owned(), translated),
                "{name} {input}"
            );
        }
    }

    #[test]
    fn a_tilde_stays_when_the_home_is_unknown() {
        let paths = Paths {
            working_directory: "/work".into(),
            home: None,
        };

        let (_, input) = translate("read", &json!({"path": "~/x"}), &paths);

        assert_eq!(input, json!({"file_path": "~/x"}));
    }
}
