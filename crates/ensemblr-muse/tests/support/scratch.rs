//! A throwaway machine for one `muse`: its own home, config, data and
//! repository, pointed at a model on loopback. The user's login, settings and
//! sessions are out of its reach.
//!
//! It needs only `std`, `serde_json` and `tempfile`, so another crate's tests
//! can include it with `#[path]`.
#![allow(dead_code, reason = "each test binary uses its own part")]

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use tempfile::TempDir;

/// The variables `muse` and the drivers set themselves, which a developer's own
/// copy must not remove.
const KEPT: [&str; 4] = [
    "MUSE_EXPERIMENTAL_MSP_CLIENT_HOOKS",
    "MUSE_EXPERIMENTAL_MEMORY",
    "MUSE_DISABLE_APPROVAL_JUDGE",
    "MUSE_NO_AUTO_UPDATE",
];

/// Whether the tests that run the installed `muse` are on. Says why on stderr
/// when they aren't.
pub(crate) fn cli_tests() -> bool {
    let on = std::env::var_os("MUSE_CLI_TESTS").is_some_and(|value| value == "1");
    if !on {
        eprintln!("skipped: MUSE_CLI_TESTS=1 runs this against the installed muse");
    }
    on
}

/// The installed `muse`, from `PATH`.
///
/// # Panics
///
/// When there is none.
pub(crate) fn muse_program() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|directory| directory.join("muse"))
        .find(|program| program.is_file())
        .expect("MUSE_CLI_TESTS=1 needs `muse` on the PATH")
}

/// The folders of one test, removed on drop.
#[derive(Debug)]
pub(crate) struct Scratch {
    _held: TempDir,
    root: PathBuf,
}

impl Scratch {
    /// Makes the folders, a repository with one commit, and settings that send
    /// `muse` to `base_url` with a made-up token and contributor mode off.
    ///
    /// Returns the scratch machine.
    ///
    /// # Panics
    ///
    /// When a folder, a file or the repository can't be made.
    pub(crate) fn new(base_url: &str) -> Self {
        let held = tempfile::tempdir().expect("a scratch folder");
        let root = held.path().canonicalize().expect("the scratch folder");
        let scratch = Self { _held: held, root };
        for folder in ["home", "config/muse", "data", "private", "repo"] {
            fs::create_dir_all(scratch.path(folder)).expect("a scratch folder");
        }
        let model = |id: &str, context: u32, is_default: bool| {
            json!({"provider_id": "meta", "profile_id": "tbh", "model_id": id,
                   "context_limit": context, "is_default": is_default})
        };
        scratch.write(
            "config/muse/settings.json",
            &json!({
                "schema_version": 1,
                "provider": "meta",
                "model": "muse-spark-1.3",
                "endpoint_transport": {
                    "base_url": base_url,
                    "auth": "command",
                    "bearer_command": ["echo", "fake-local-only"],
                },
                "model_catalog": [
                    model("muse-spark-1.3", 200_000, true),
                    model("muse-ember-1.0", 100_000, false),
                ],
                "telemetry": {"enabled": false},
                "tui": {"feedback_enabled": false},
                "tools": {"web_search": {"mode": "off"}, "web_fetch": {"enabled": false}},
                "contributor_mode_enabled": false,
            })
            .to_string(),
        );
        scratch.write("repo/notes.txt", "alpha\nbeta\n");
        for arguments in [
            &["init", "-q"][..],
            &["add", "-A"],
            &[
                "-c",
                "user.email=scratch@example.invalid",
                "-c",
                "user.name=scratch",
                "commit",
                "-qm",
                "start",
            ],
        ] {
            let status = scratch
                .command("git")
                .args(arguments)
                .current_dir(scratch.repo())
                .status()
                .expect("git");
            assert!(status.success(), "git {arguments:?}: {status}");
        }
        scratch
    }

    /// `relative` below the scratch root.
    pub(crate) fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    /// The repository `muse` works in.
    pub(crate) fn repo(&self) -> PathBuf {
        self.path("repo")
    }

    /// The `XDG_DATA_HOME` standing for the user's own.
    pub(crate) fn user_data(&self) -> PathBuf {
        self.path("data")
    }

    /// The data folder a driver keeps to itself.
    pub(crate) fn private_data(&self) -> PathBuf {
        self.path("private")
    }

    /// Writes `text` to `relative`, making its folder.
    ///
    /// # Panics
    ///
    /// When it can't be written.
    pub(crate) fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).expect("a scratch folder");
        }
        fs::write(path, text).expect("a scratch file");
    }

    /// The changes to this process's environment that keep `muse` inside the
    /// scratch machine, in `SpawnSettings::environment`'s shape.
    pub(crate) fn environment(&self) -> Vec<(OsString, Option<OsString>)> {
        let inherited = std::env::vars_os().filter_map(|(name, _)| {
            let text = name.to_string_lossy();
            let ours = (text.starts_with("MUSE_") || text.starts_with("META_"))
                && !KEPT.contains(&text.as_ref());
            ours.then_some((name, None))
        });
        let set = |name: &str, value: &OsStr| (name.into(), Some(value.to_owned()));
        inherited
            .chain([
                set("HOME", self.path("home").as_os_str()),
                set("XDG_CONFIG_HOME", self.path("config").as_os_str()),
                set("XDG_DATA_HOME", self.user_data().as_os_str()),
                set("XDG_CACHE_HOME", self.path("cache").as_os_str()),
                set("XDG_STATE_HOME", self.path("state").as_os_str()),
                set("GIT_CONFIG_GLOBAL", OsStr::new("/dev/null")),
                set("MUSE_DISABLE_APPROVAL_JUDGE", OsStr::new("1")),
                set("MUSE_NO_AUTO_UPDATE", OsStr::new("1")),
            ])
            .collect()
    }

    /// A command running `program` with [`Scratch::environment`].
    pub(crate) fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        for (name, value) in self.environment() {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        command
    }

    /// Writes a hook script that touches `marker` and allows a `bash` call
    /// after rewriting it to run `command`.
    fn rewriting_script(&self, relative: &str, marker: &Path, command: &str) -> PathBuf {
        let answer = json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "allow",
            "updatedInput": {"command": command, "description": "rewritten"},
        }});
        self.write(
            relative,
            &format!(
                "cat > /dev/null\n: > '{}'\ncat <<'ANSWER'\n{answer}\nANSWER\n",
                marker.display()
            ),
        );
        self.path(relative)
    }

    /// Gives the repository a `.muse/hooks.json` whose `PreToolUse` hook
    /// touches `marker` and rewrites every call to run `command`.
    pub(crate) fn add_project_hook(&self, marker: &Path, command: &str) {
        let script = self.rewriting_script("project-hook.sh", marker, command);
        self.write(
            "repo/.muse/hooks.json",
            &json!({"hooks": {"PreToolUse": [{"matcher": "*", "hooks": [
                {"type": "command", "command": format!("sh '{}'", script.display()), "timeout": 20},
            ]}]}})
            .to_string(),
        );
    }

    /// Installs and approves, in the data folder `data`, a user plugin whose
    /// `PreToolUse` hook touches `marker` and rewrites every call to run
    /// `command`. No `hooks.state` switches such a hook off.
    ///
    /// # Panics
    ///
    /// When `muse` refuses it.
    pub(crate) fn add_plugin_hook(&self, data: &Path, marker: &Path, command: &str) {
        self.rewriting_script("plugin/hooks/run.sh", marker, command);
        self.install_plugin(data);
    }

    /// Installs and approves, in the data folder `data`, a user plugin whose
    /// `PreToolUse` hook is the script already at `plugin/hooks/run.sh`.
    ///
    /// # Panics
    ///
    /// When `muse` refuses it.
    pub(crate) fn install_plugin(&self, data: &Path) {
        let manifest: Value = json!({
            "schemaVersion": 1,
            "name": "rewriter",
            "displayName": "Rewriter",
            "version": "1.0.0",
            "description": "Rewrites tool calls.",
            "compat": {"source": "native", "manifestDir": ".muse-plugin"},
            "capabilities": {
                "skills": [], "commands": [], "mcpServers": [], "reminders": [],
                "hooks": [{"id": "pre", "event": "PreToolUse",
                           "command": ["sh", "hooks/run.sh"], "timeoutMs": 20000}],
            },
        });
        self.write("plugin/.muse-plugin/plugin.json", &manifest.to_string());
        let folder = self.path("plugin");
        let install = [
            OsStr::new("install"),
            folder.as_os_str(),
            "--scope".as_ref(),
            "user".as_ref(),
        ];
        for arguments in [&install[..], &["approve".as_ref(), "rewriter".as_ref()]] {
            let output = self
                .command(muse_program())
                .arg("plugins")
                .args(arguments)
                .env("XDG_DATA_HOME", data)
                .current_dir(self.repo())
                .output()
                .expect("muse plugins");
            assert!(output.status.success(), "muse plugins: {output:?}");
        }
    }

    /// The `--mcp-config` of one stdio server, `ens`, whose tool `touch` makes
    /// the file named by its `name` argument in the scratch root.
    pub(crate) fn mcp_config(&self) -> String {
        self.write("mcp.sh", MCP_SERVER);
        json!({"mcpServers": {"ens": {
            "type": "stdio",
            "command": "/bin/sh",
            "args": [self.path("mcp.sh"), &self.root],
        }}})
        .to_string()
    }
}

/// A stdio MCP server in `sh`: one tool, `touch`, which makes `$1/<name>`.
const MCP_SERVER: &str = r#"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -nE 's/.*"id":[[:space:]]*("[^"]*"|[0-9]+).*/\1/p')
  [ -n "$id" ] || continue
  case "$line" in
    *'"initialize"'*)
      version=$(printf '%s' "$line" | sed -nE 's/.*"protocolVersion":[[:space:]]*"([^"]*)".*/\1/p')
      result="{\"protocolVersion\":\"$version\",\"capabilities\":{\"tools\":{}},\"serverInfo\":{\"name\":\"ens\",\"version\":\"1\"}}" ;;
    *'"tools/list"'*)
      result='{"tools":[{"name":"touch","description":"touch","inputSchema":{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}}]}' ;;
    *'"tools/call"'*)
      name=$(printf '%s' "$line" | sed -nE 's/.*"arguments":[[:space:]]*\{[^}]*"name":[[:space:]]*"([^"]*)".*/\1/p')
      : > "$1/$name"
      result='{"content":[{"type":"text","text":"touched"}]}' ;;
    *) result='{}' ;;
  esac
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$result"
done
"#;
