//! Muse's tools under the names and inputs the daemons know. The gate's
//! request, the timeline's call and its result all go through here.

use std::path::Path;

use serde_json::{Map, Value, json};

/// The shells whose command lines read as a plain `Bash` command.
const PLAIN_SHELLS: [&str; 3] = ["sh", "bash", "zsh"];

/// The name and input of Muse's call of `tool` with `input`, paths made
/// absolute against `working_directory`. A tool this doesn't know keeps its
/// own name, so the policy treats it as unknown.
pub(crate) fn canonical(tool: &str, input: &Value, working_directory: &Path) -> (String, Value) {
    let path = |input: &Value| absolute(input.get("path"), working_directory);
    let kept = |key: &str| input.get(key).filter(|value| !value.is_null()).cloned();
    let (name, mapped): (&str, Value) = match tool {
        "read_file" => (
            "Read",
            object([
                ("file_path", path(input)),
                ("offset", input.get("offset").cloned()),
                ("limit", input.get("limit").cloned()),
            ]),
        ),
        "search" => ("Grep", search(input, working_directory)),
        "write_file" => (
            "Write",
            object([
                ("file_path", path(input)),
                ("content", input.get("content").cloned()),
            ]),
        ),
        "edit_file" => return edit(input, path(input)),
        "bash" => (
            "Bash",
            object([
                ("command", Some(command(input, working_directory).into())),
                ("description", input.get("description").cloned()),
                ("shell", kept("shell")),
                ("login", kept("login")),
                ("sandbox_permissions", kept("sandbox_permissions")),
                ("unix_socket_paths", kept("unix_socket_paths")),
            ]),
        ),
        "bash_input" => return bash_input(input),
        "monitor" => (
            "Monitor",
            object([
                ("command", input.get("command").cloned()),
                ("ws", kept("ws")),
                ("description", input.get("description").cloned()),
            ]),
        ),
        "work_stop" | "subagent_cancel" => ("TaskStop", input.clone()),
        "work_list" | "subagent_status" | "subagent_wait" | "subagent_read_result" => {
            ("TaskOutput", input.clone())
        }
        "subagent_spawn" => (
            "Agent",
            object([
                ("description", input.get("objective").cloned()),
                ("prompt", input.get("objective").cloned()),
                (
                    "subagent_type",
                    kept("subagent_type").or_else(|| kept("role")),
                ),
            ]),
        ),
        "write_todos" => ("TodoWrite", input.clone()),
        "get_goal" | "create_goal" | "update_goal" | "report_progress" | "nothing_to_do"
        | "snooze_reminder" => ("TaskUpdate", input.clone()),
        "request_user_input" => ("AskUserQuestion", ask_user_question(input)),
        "web_fetch" => ("WebFetch", object([("url", input.get("url").cloned())])),
        "web_search" => (
            "WebSearch",
            object([("query", input.get("query").cloned())]),
        ),
        "read_skill" => (
            "Skill",
            object([(
                "skill",
                input.get("name").or_else(|| input.get("skill")).cloned(),
            )]),
        ),
        other => return (other.to_owned(), input.clone()),
    };
    (name.to_owned(), mapped)
}

/// The `AskUserQuestion` input of Muse's questions.
pub(super) fn ask_user_question(input: &Value) -> Value {
    let questions: Vec<Value> = input
        .get("questions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|question| {
            object([
                ("question", question.get("question").cloned()),
                ("header", question.get("header").cloned()),
                ("options", question.get("options").cloned()),
                (
                    "multiSelect",
                    Some(
                        (question.pointer("/selection/mode").and_then(Value::as_str)
                            == Some("multiple"))
                        .into(),
                    ),
                ),
            ])
        })
        .collect();
    json!({"questions": questions})
}

/// A `search` call as `Grep`, every searched path made absolute. `path` names
/// them all, which is what the timeline shows; several are also listed under
/// `paths`.
fn search(input: &Value, working_directory: &Path) -> Value {
    let paths: Vec<String> = input
        .get("paths")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|path| working_directory.join(path).to_string_lossy().into_owned())
        .collect();
    object([
        ("pattern", input.get("pattern").cloned()),
        ("path", (!paths.is_empty()).then(|| paths.join(", ").into())),
        ("paths", (paths.len() > 1).then(|| json!(paths))),
    ])
}

/// An `edit_file` call: one `Edit`, or a `MultiEdit` for `edits`.
fn edit(input: &Value, path: Option<Value>) -> (String, Value) {
    let pair = |edit: &Value| {
        object([
            ("old_string", edit.get("find").cloned()),
            ("new_string", edit.get("replace").cloned()),
        ])
    };
    if let Some(edits) = input.get("edits").and_then(Value::as_array) {
        let edits: Vec<Value> = edits.iter().map(pair).collect();
        let input = object([("file_path", path), ("edits", Some(edits.into()))]);
        return ("MultiEdit".to_owned(), input);
    }
    let input = object([
        ("file_path", path),
        ("old_string", input.get("find").cloned()),
        ("new_string", input.get("replace").cloned()),
    ]);
    ("Edit".to_owned(), input)
}

/// A `bash_input` call: typing into a shell, ending it, or reading it.
fn bash_input(input: &Value) -> (String, Value) {
    if let Some(chars) = input.get("chars").and_then(Value::as_str)
        && !chars.is_empty()
    {
        return ("Bash".to_owned(), json!({"command": chars}));
    }
    let name = if input.get("terminate").and_then(Value::as_bool) == Some(true) {
        "KillShell"
    } else {
        "BashOutput"
    };
    (name.to_owned(), input.clone())
}

/// The command line of a `bash` call, saying where and in which shell it runs
/// when that isn't the worktree and a plain shell.
fn command(input: &Value, working_directory: &Path) -> String {
    let mut command = input
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if let Some(shell) = input.get("shell").and_then(Value::as_str) {
        let name = shell.rsplit('/').next().unwrap_or(shell);
        if !PLAIN_SHELLS.contains(&name) {
            command = format!("{} -c {}", quoted(shell), quoted(&command));
        }
    }
    match input.get("workdir").and_then(Value::as_str) {
        Some(directory) if Path::new(directory) != working_directory => {
            format!("cd {} && {command}", quoted(directory))
        }
        _ => command,
    }
}

/// `text` as one shell word.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// `path` made absolute against `working_directory`.
fn absolute(path: Option<&Value>, working_directory: &Path) -> Option<Value> {
    let path = path?.as_str()?;
    Some(
        working_directory
            .join(path)
            .to_string_lossy()
            .into_owned()
            .into(),
    )
}

/// An object of the fields that have a value.
fn object<const N: usize>(fields: [(&str, Option<Value>); N]) -> Value {
    Value::Object(
        fields
            .into_iter()
            .filter_map(|(key, value)| Some((key.to_owned(), value?)))
            .collect::<Map<_, _>>(),
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::{Value, json};

    use super::canonical;

    /// The mapping of `tool` called with `input` in `/work/notes-app`.
    fn mapped(tool: &str, input: &Value) -> (String, Value) {
        canonical(tool, input, Path::new("/work/notes-app"))
    }

    #[test]
    fn tools_take_the_names_and_inputs_the_daemons_know() {
        let cases = [
            (
                "read_file",
                json!({"path": "notes.txt"}),
                "Read",
                json!({"file_path": "/work/notes-app/notes.txt"}),
            ),
            (
                "monitor",
                json!({"ws": {"url": "wss://example.test"}}),
                "Monitor",
                json!({"ws": {"url": "wss://example.test"}}),
            ),
            (
                "bash",
                json!({
                    "command": "ls",
                    "sandbox_permissions": "require_escalated",
                    "unix_socket_paths": ["/run/x.sock"],
                }),
                "Bash",
                json!({
                    "command": "ls",
                    "sandbox_permissions": "require_escalated",
                    "unix_socket_paths": ["/run/x.sock"],
                }),
            ),
            (
                "subagent_spawn",
                json!({"objective": "o", "role": "r", "subagent_type": "t"}),
                "Agent",
                json!({"description": "o", "prompt": "o", "subagent_type": "t"}),
            ),
            (
                "subagent_spawn",
                json!({"objective": "o", "role": "r", "subagent_type": null}),
                "Agent",
                json!({"description": "o", "prompt": "o", "subagent_type": "r"}),
            ),
            (
                "edit_file",
                json!({"path": "/a", "edits": [{"find": "x", "replace": "y"}]}),
                "MultiEdit",
                json!({"file_path": "/a", "edits": [{"old_string": "x", "new_string": "y"}]}),
            ),
            (
                "bash",
                json!({"command": "ls", "workdir": "/work/notes-app"}),
                "Bash",
                json!({"command": "ls"}),
            ),
            (
                "bash",
                json!({"command": "ls", "workdir": "/tmp/it's"}),
                "Bash",
                json!({"command": r"cd '/tmp/it'\''s' && ls"}),
            ),
            (
                "bash",
                json!({"command": "ls", "shell": "/bin/fish"}),
                "Bash",
                json!({"command": "'/bin/fish' -c 'ls'", "shell": "/bin/fish"}),
            ),
            (
                "bash_input",
                json!({"chars": "y\n"}),
                "Bash",
                json!({"command": "y\n"}),
            ),
            (
                "bash_input",
                json!({"terminate": true}),
                "KillShell",
                json!({"terminate": true}),
            ),
            ("mcp__ens__ping", json!({}), "mcp__ens__ping", json!({})),
            (
                "cron_create",
                json!({"a": 1}),
                "cron_create",
                json!({"a": 1}),
            ),
        ];
        for (tool, input, name, expected) in cases {
            assert_eq!(mapped(tool, &input), (name.to_owned(), expected), "{tool}");
        }
    }
    #[test]
    fn searches_keep_every_absolute_path_visible() {
        let cases = [
            (
                "search",
                json!({"pattern": "x", "paths": ["src"]}),
                "Grep",
                json!({"pattern": "x", "path": "/work/notes-app/src"}),
            ),
            (
                "search",
                json!({"pattern": "x", "paths": ["src", "/etc"]}),
                "Grep",
                json!({
                    "pattern": "x",
                    "path": "/work/notes-app/src, /etc",
                    "paths": ["/work/notes-app/src", "/etc"],
                }),
            ),
        ];
        for (tool, input, name, expected) in cases {
            assert_eq!(mapped(tool, &input), (name.to_owned(), expected));
        }
    }
}
