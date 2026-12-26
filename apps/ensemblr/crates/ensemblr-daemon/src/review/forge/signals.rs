//! Which commands and tool calls change a pull request on its forge (ADR
//! 0241): a real argv parse of `gh` and `glab` command lines, with any flags
//! before the subcommand, the forge's API with a write method, and MCP tools
//! whose names say so. The monitor refreshes after the call's result, not
//! before it.

use ensemblr_policy::shell::{LexMode, lex};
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

/// Programs that run the rest of their words as a command, `timeout` after a
/// duration.
const WRAPPERS: [&str; 9] = [
    "env", "command", "time", "nohup", "sudo", "exec", "builtin", "nice", "timeout",
];

/// Shells whose `-c` string is a command line of its own.
const SHELLS: [&str; 5] = ["bash", "sh", "zsh", "dash", "fish"];

/// How deep nested scripts are read.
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

/// Whether `line`, whose shell nesting is `depth` deep, runs such a command.
/// The words the lexer marks as assignments are left out.
fn line_changes(line: &str, depth: u8) -> bool {
    lex(line, LexMode::Tolerant).is_ok_and(|segments| {
        segments.iter().any(|segment| {
            let words: Vec<&str> = segment
                .words
                .iter()
                .filter(|word| !word.assignment)
                .map(|word| word.text.as_str())
                .collect();
            argv_changes(&words, depth)
        })
    })
}

/// Whether `script`, found in a command whose shell nesting is `depth` deep,
/// runs such a command. One nested past [`MAX_DEPTH`] isn't read.
fn script_changes(script: &str, depth: u8) -> bool {
    depth < MAX_DEPTH && line_changes(script, depth + 1)
}

/// Whether `word`, which may be an option's value in a command whose shell
/// nesting is `depth` deep, is a script that runs such a command: only one
/// that holds a blank is read as a script.
fn value_changes(word: &str, depth: u8) -> bool {
    word.contains(char::is_whitespace) && script_changes(word, depth)
}

/// Whether the argv `words`, whose shell nesting is `depth` deep, is such a
/// command, through wrappers, shells and `nix … -c`.
///
/// No table says which wrapper options take a value, so the word after an
/// option is read both as that value and as the program, and as a script
/// when it holds a blank (`env -S`, a shell's `-c`). The script reading comes
/// first: a script may start with a dash or hold a `=`. A shell's `+x` counts
/// as an option. A misread costs one needless refresh, a missed change waits
/// for the next periodic one (ADR 0277).
fn argv_changes(mut words: &[&str], depth: u8) -> bool {
    let mut after_option = false;
    let mut wrapper = "";
    while let Some((&word, rest)) = words.split_first() {
        words = rest;
        let doubtful = std::mem::take(&mut after_option);
        if doubtful && value_changes(word, depth) {
            return true;
        }
        if word.starts_with(['-', '+']) {
            after_option = !matches!(word, "-" | "--");
            continue;
        }
        if word.is_empty() {
            continue;
        }
        match basename(word) {
            name if forge_changes(name, rest) => return true,
            _ if sets_variable(wrapper, word) => {}
            name if WRAPPERS.contains(&name) => wrapper = name,
            "nix" => match position_of_command(rest) {
                Some(at) => {
                    words = rest.get(at..).unwrap_or_default();
                    wrapper = "";
                }
                None if doubtful => {}
                None => return false,
            },
            _ if doubtful => {}
            name if SHELLS.contains(&name) => {
                return shell_script(rest).is_some_and(|script| script_changes(script, depth));
            }
            _ if wrapper == "timeout" => wrapper = "",
            _ => return false,
        }
    }
    false
}

/// Whether `wrapper`, the program that runs the words after it, takes `word`
/// as a variable to set (`NAME=value`) before the command. `env` takes any
/// word with a `=`, a path included; `sudo` takes an absolute path as the
/// program.
fn sets_variable(wrapper: &str, word: &str) -> bool {
    word.contains('=')
        && match wrapper {
            "env" => true,
            "sudo" => !word.starts_with('/'),
            _ => false,
        }
}

/// Where the command `nix` runs starts in its arguments `rest`: past `-c` or
/// `--command`, or `None` when it has neither.
fn position_of_command(rest: &[&str]) -> Option<usize> {
    rest.iter()
        .position(|word| matches!(*word, "-c" | "--command"))
        .map(|at| at + 1)
}

/// The script a shell run with the arguments `rest` is given by `-c`, alone
/// or in a cluster such as `-lc`, if it is.
fn shell_script<'a>(rest: &[&'a str]) -> Option<&'a str> {
    let at = rest
        .iter()
        .position(|word| word.starts_with('-') && word.contains('c') && !word.starts_with("--"))?;
    rest.get(at + 1).copied()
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

/// Whether `program`, run with the arguments `rest`, is a forge's CLI making
/// such a change.
fn forge_changes(program: &str, rest: &[&str]) -> bool {
    match program {
        "gh" => gh_changes(rest),
        "glab" => glab_changes(rest),
        _ => false,
    }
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
            "env my-name=x gh pr close 3",
            "timeout 30 gh pr create",
            "timeout -s KILL 30 gh pr create",
            "nice -n 5 gh pr create",
            "sudo -u bob gh pr merge 1",
            "sudo --prompt Password gh pr create",
            "sudo --host b gh pr merge 7",
            "sudo -p Password= gh pr create",
            "sudo -u bob GH_HOST=example.org gh pr create",
            "sudo -E echo gh pr create",
            "env -P /opt/homebrew/bin gh pr create",
            "env --argv0 gh0 gh pr create",
            "env -a name=value gh pr create",
            "env -S 'gh pr create --fill'",
            "fish -c 'gh pr create'",
            "sudo GH_HOST=example.org gh pr create",
            "sudo -E bash -lc 'gh pr create'",
            "sudo -E bash -lc 'gh pr create --title=hello --fill'",
            "sudo -E bash -c 'GH_HOST=example.org gh pr create'",
            "sudo -E /bin/bash +x -c 'gh pr create --title=hello'",
            "sudo -E bash -c '-x; gh pr create'",
            "env -i bash -c 'gh pr create --title=hello'",
            "timeout -k 5 30 sh -c 'gh pr create --title=hello'",
            "env 'a/b=c' gh pr create",
            "env '/a=b' gh pr create",
            "env -i 'a/b=c d' X=y gh pr create",
            "env 'a/b=/bin/bash' gh pr create",
            "env NIX=/run/bin/nix gh pr close 3 -c done",
            "env 'a/b=c' bash -c 'gh pr create --title=hello'",
            "env '/opt/a=b/bin/gh' pr create",
            "/opt/a=b/bin/gh pr create",
            "'a=b/bin/gh' pr create",
            "sudo '/opt/a=b/bin/nix' develop -c gh pr create",
            "sudo 'a/b=c' gh pr create",
            "sudo 'GH_HOST=example.org' gh pr create",
            "sudo -E nix develop -c gh pr create",
            "nix --offline develop -c sudo -u bob gh pr create",
            "env '/opt/My Tools/bin/gh' pr create",
            "sudo -E '/opt/My Tools/bin/gh' pr create",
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

    /// Checks that a command that only reads from the forge, or only names a
    /// change in its arguments, doesn't count as one.
    #[test]
    fn a_read_or_a_lookalike_is_not_a_change() {
        for line in [
            "gh pr view 7",
            "gh pr checks",
            "gh pr list --state all",
            "echo gh pr create",
            "sudo echo gh pr create",
            "sudo -E bash -lc 'gh pr view 7 --json=title'",
            "env 'a/b=c' echo gh pr create",
            "env 'a/b=c' gh pr view 7",
            "env 'NOTE=run gh pr create' make",
            "/opt/a=b/bin/echo gh pr create",
            "timeout 30 echo gh pr create",
            "sudo -u bob git commit -m 'gh pr merge'",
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
