//! Which commands and tool calls change a pull request on its forge (ADR
//! 0241): a real argv parse of `gh` and `glab` command lines, with any flags
//! before the subcommand, the forge's API with a write method, and MCP tools
//! whose names say so. The monitor refreshes after the call's result, not
//! before it.

use ensemblr_policy::shell::lex::{LexMode, lex};
use serde_json::Value;

/// The `gh pr` and `glab mr` subcommands that change what the forge says.
const CHANGING_VERBS: [&str; 14] = [
    "create",
    "merge",
    "ready",
    "edit",
    "close",
    "reopen",
    "update",
    "update-branch",
    "rebase",
    "accept",
    "draft",
    "approve",
    "note",
    "revoke",
];

/// The HTTP methods that write.
const WRITE_METHODS: [&str; 4] = ["POST", "PUT", "PATCH", "DELETE"];

/// Programs that run the rest of their words as a command.
const WRAPPERS: [&str; 8] = [
    "env", "command", "time", "nohup", "sudo", "exec", "builtin", "nice",
];

/// Shells whose `-c` string is a command line of its own.
const SHELLS: [&str; 5] = ["bash", "sh", "zsh", "dash", "fish"];

/// How deep nested `bash -c` strings are read.
const MAX_DEPTH: u8 = 3;

/// Words in an MCP tool's name that make it a pull or merge request.
const REQUEST_WORDS: [&str; 4] = [
    "pull_request",
    "pullrequest",
    "merge_request",
    "mergerequest",
];

/// Words in an MCP tool's name that make it a change.
const CHANGE_WORDS: [&str; 12] = [
    "create", "merge", "edit", "update", "ready", "close", "reopen", "approve", "revoke", "note",
    "rebase", "resolve",
];

/// Whether the command line `line` runs a forge command that changes a pull
/// request.
pub(super) fn changes_pull_request(line: &str) -> bool {
    line_changes(line, 0)
}

/// Whether the tool call `tool` with `input` changes a pull request: a shell
/// command line in its input, or an MCP tool whose name says so.
pub(super) fn tool_changes_pull_request(tool: &str, input: &Value) -> bool {
    named_like_a_change(tool) || input_changes(input)
}

/// Whether `tool` is an MCP tool for a pull or merge request that creates,
/// merges, edits or marks one.
fn named_like_a_change(tool: &str) -> bool {
    let name = tool.to_ascii_lowercase().replace(['-', '.', ' '], "_");
    REQUEST_WORDS.iter().any(|word| name.contains(word))
        && CHANGE_WORDS.iter().any(|word| name.contains(word))
}

/// Whether any text in a tool call's `input` runs such a command: Claude's
/// `Bash`, Codex's and Pi's shell tools all carry the command line as a
/// string, or a list of words.
fn input_changes(input: &Value) -> bool {
    match input {
        Value::String(text) => changes_pull_request(text),
        Value::Array(items) => {
            let joined: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            changes_pull_request(&joined.join(" ")) || items.iter().any(input_changes)
        }
        Value::Object(fields) => fields.values().any(input_changes),
        _ => false,
    }
}

/// Whether `line` runs such a command, reading `bash -c` strings up to
/// [`MAX_DEPTH`] deep.
fn line_changes(line: &str, depth: u8) -> bool {
    let Ok(segments) = lex(line, LexMode::Tolerant) else {
        return false;
    };
    segments.iter().any(|segment| {
        let words: Vec<&str> = segment
            .words
            .iter()
            .filter(|word| !word.assignment)
            .map(|word| word.text.as_str())
            .collect();
        argv_changes(&words, depth)
    })
}

/// Whether the argv `words` is such a command, through wrappers and
/// shells.
fn argv_changes(words: &[&str], depth: u8) -> bool {
    let Some(start) = words.iter().position(|word| !word.is_empty()) else {
        return false;
    };
    let Some((first, rest)) = words.get(start..).and_then(<[&str]>::split_first) else {
        return false;
    };
    let program = basename(first);
    if WRAPPERS.contains(&program) || program == "timeout" {
        return argv_changes(skip_wrapper_options(program, rest), depth);
    }
    if SHELLS.contains(&program) {
        return depth < MAX_DEPTH
            && rest
                .iter()
                .position(|word| {
                    word.starts_with('-') && word.contains('c') && !word.starts_with("--")
                })
                .and_then(|at| rest.get(at + 1))
                .is_some_and(|script| line_changes(script, depth + 1));
    }
    match program {
        "gh" => gh_changes(rest),
        "glab" => glab_changes(rest),
        "nix" => {
            let after = rest
                .iter()
                .position(|word| *word == "-c" || *word == "--command");
            after
                .and_then(|at| rest.get(at + 1..))
                .is_some_and(|tail| argv_changes(tail, depth))
        }
        _ => false,
    }
}

/// The options of the wrapper `program` whose value is the word after them.
/// `env`'s list holds both BSD's (`-P`) and GNU's (`-a`, `--argv0`).
fn valued_options(program: &str) -> &'static [&'static str] {
    match program {
        "env" => &["-u", "-C", "-P", "-a", "--unset", "--chdir", "--argv0"],
        "nice" => &["-n", "--adjustment"],
        "sudo" => &[
            "-u",
            "-g",
            "-C",
            "-D",
            "-h",
            "-p",
            "-r",
            "-t",
            "-U",
            "-R",
            "-T",
            "--user",
            "--group",
            "--close-from",
            "--chdir",
            "--host",
            "--prompt",
            "--role",
            "--type",
            "--other-user",
            "--chroot",
            "--command-timeout",
        ],
        "timeout" => &["-s", "-k", "--signal", "--kill-after"],
        "time" => &["-o", "-f", "--output", "--format"],
        "exec" => &["-a"],
        _ => &[],
    }
}

/// `rest` of a wrapper's argv without the wrapper's own options and their
/// values, `env`'s assignments and `timeout`'s duration.
fn skip_wrapper_options<'a>(program: &str, rest: &'a [&'a str]) -> &'a [&'a str] {
    let valued = valued_options(program);
    let mut index = 0;
    while let Some(word) = rest.get(index) {
        let option = word.starts_with('-') && word.len() > 1;
        let assignment = program == "env" && word.contains('=') && !word.starts_with('-');
        if option || assignment {
            index += if valued.contains(word) { 2 } else { 1 };
        } else {
            break;
        }
    }
    if program == "timeout" && rest.get(index).is_some() {
        index += 1;
    }
    rest.get(index..).unwrap_or_default()
}

/// The last path segment of `program`.
fn basename(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

/// The words of `rest` that are not flags, with the value of each flag in
/// `valued` skipped.
fn positional<'a>(rest: &[&'a str], valued: &[&str]) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if valued.contains(word) {
            words.next();
        } else if !word.starts_with('-') {
            found.push(*word);
        }
    }
    found
}

/// `gh [flags] pr <verb>` or `gh [flags] api … pulls … -X <write>`.
fn gh_changes(rest: &[&str]) -> bool {
    let words = positional(rest, &["-R", "--repo", "-C", "--hostname"]);
    match words.as_slice() {
        ["pr", verb, ..] => CHANGING_VERBS.contains(verb),
        ["run", "rerun", ..] => true,
        ["api", ..] => api_writes(rest, "pulls"),
        _ => false,
    }
}

/// `glab [flags] mr <verb>` or `glab [flags] api … merge_requests … -X
/// <write>`.
fn glab_changes(rest: &[&str]) -> bool {
    let words = positional(rest, &["-R", "--repo", "-C", "--hostname", "-g", "--group"]);
    match words.as_slice() {
        ["mr" | "merge-request", verb, ..] => CHANGING_VERBS.contains(verb),
        ["ci", "retry" | "run" | "trigger", ..] => true,
        ["api", ..] => api_writes(rest, "merge_requests"),
        _ => false,
    }
}

/// Whether an `api` call's argv writes (`-X POST`, `--method=PUT`, or any
/// `-f`/`-F` field, which makes `gh` and `glab` POST) to a path naming
/// `resource`.
fn api_writes(rest: &[&str], resource: &str) -> bool {
    let mut method = None;
    let mut fields = false;
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match *word {
            "-X" | "--method" => method = words.next().copied(),
            "-f" | "-F" | "--field" | "--raw-field" | "--input" => fields = true,
            other => {
                if let Some(value) = other
                    .strip_prefix("--method=")
                    .or_else(|| other.strip_prefix("-X"))
                {
                    method = Some(value);
                }
                fields |= ["-f", "-F", "--field=", "--raw-field=", "--input="]
                    .iter()
                    .any(|prefix| other.starts_with(prefix));
            }
        }
    }
    let writes = method.map_or(fields, |method| {
        WRITE_METHODS.contains(&method.to_ascii_uppercase().as_str())
    });
    writes && rest.iter().any(|word| word.contains(resource))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{changes_pull_request, tool_changes_pull_request};

    /// Checks argv recognition of forge writes through supported shell wrappers.
    #[test]
    fn a_command_that_changes_a_pull_request_is_found_behind_flags_wrappers_and_shells() {
        for line in [
            "gh pr create --fill",
            "gh -R o/r run rerun 123",
            "glab ci retry 123",
            "glab ci run",
            "glab --hostname git.example.test ci trigger",
            "gh -R o/r pr merge 7 --squash",
            "gh --repo o/r pr ready",
            "cd app && gh pr merge 7 --squash",
            "/usr/bin/gh pr ready",
            "git push; gh pr edit --title 'x'",
            "env GH_TOKEN=x gh pr close 3",
            "timeout 30 gh pr create",
            "timeout -s KILL 30 gh pr create",
            "nice -n 5 gh pr create",
            "sudo -u bob gh pr merge 1",
            "sudo --prompt Password gh pr create",
            "sudo --host build.example gh pr merge 7",
            "env -u GH_HOST gh pr ready",
            "env -P /opt/homebrew/bin gh pr create",
            "env -a gh0 gh pr create",
            "env --argv0 gh0 gh pr create",
            "bash -lc 'gh pr create --draft'",
            "nix develop -c gh pr merge 4",
            "gh api -X POST repos/o/r/pulls -f title=x",
            "gh api repos/o/r/pulls/7/merge --method PUT",
            "glab mr create --fill",
            "glab mr accept 3",
            "glab mr note 3 --message hi",
            "glab mr approve 3",
            "glab mr rebase 3",
            "glab --hostname git.example.test mr update 3 --title x",
            "glab api projects/42/merge_requests/3 -f title=x",
            "glab api projects/42/merge_requests/3 -ftitle=x",
            "glab api projects/42/merge_requests/3 --raw-field=title=x",
            "glab api projects/42/merge_requests/3/merge -XPUT",
            "glab -R g/s/p mr merge 3",
            "glab api -X PUT projects/1/merge_requests/3/merge",
        ] {
            assert!(changes_pull_request(line), "{line}");
        }
    }

    #[test]
    fn a_read_or_a_lookalike_is_not_a_change() {
        for line in [
            "gh pr view 7",
            "gh pr checks",
            "gh pr list --state all",
            "echo gh pr create",
            "ghpr create",
            "gh api repos/o/r/pulls",
            "gh api -X GET repos/o/r/pulls",
            "gh api -X POST repos/o/r/issues -f title=x",
            "glab mr view 3",
            "glab api projects/1/merge_requests",
            "git commit -m 'gh pr merge'",
        ] {
            assert!(!changes_pull_request(line), "{line}");
        }
    }

    #[test]
    fn a_tool_call_changes_one_by_its_command_or_by_its_mcp_name() {
        assert!(tool_changes_pull_request(
            "Bash",
            &json!({"command": "gh pr create --draft"})
        ));
        assert!(tool_changes_pull_request(
            "shell",
            &json!({"command": ["bash", "-lc", "gh pr close 3"]})
        ));
        assert!(tool_changes_pull_request(
            "shell",
            &json!({"command": ["gh", "pr", "merge"]})
        ));
        assert!(tool_changes_pull_request(
            "mcp__github__create_pull_request",
            &json!({})
        ));
        assert!(tool_changes_pull_request(
            "mcp__gitlab__merge_merge_request",
            &json!({})
        ));
        assert!(!tool_changes_pull_request(
            "mcp__github__get_pull_request",
            &json!({})
        ));
        assert!(!tool_changes_pull_request(
            "Write",
            &json!({"file_path": "gh/pr/create.md", "content": 3})
        ));
    }
}
