//! What the compute queue holds (phase 12's §4): a tolerant lex; the
//! wrappers `env`, `time`, `nice`, `sudo`, `timeout` stripped; the runners
//! `bunx`, `npx`, `pnpm dlx`, `python -m` unwrapped; package-manager
//! scripts normalised to `run <script>`; `bash -c`, `sh -c` and `nix
//! develop -c` recursed into; then `exemptPatterns`, which win, the
//! built-in list and the user's `extraPatterns`. A pattern is a token
//! prefix with `*` inside a token. `just <recipe>` isn't heavy by default
//! (phase 12's Q15): users add it with `extraPatterns`. Over-matching
//! (`tsc --version`) is accepted.

use ensemblr_core::queue::QueueSettings;

use super::lex::{LexMode, lex};
use super::words::{Inner, MAX_DEPTH, basename, inner, options, unwrap, words};

/// A command the queue holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeavyMatch {
    /// What matched, as the queue's panel labels the job: `cargo test`,
    /// `run build`.
    pub label: String,
}

/// The built-in heavy commands (written fresh; Ensemblr 0.2's list isn't
/// in its docs): test runners, compilers and checkers, bundlers, installs
/// and Nix builds.
const BUILT_IN: &[&str] = &[
    "cargo test",
    "cargo t",
    "cargo nextest",
    "cargo bench",
    "vitest",
    "jest",
    "pytest",
    "go test",
    "bun test",
    "playwright test",
    "mocha",
    "run test*",
    "cargo build",
    "cargo b",
    "cargo check",
    "cargo c",
    "cargo clippy",
    "cargo doc",
    "cargo run",
    "cargo r",
    "cargo install",
    "rustc",
    "tsc",
    "go build",
    "make",
    "cmake --build",
    "ninja",
    "meson compile",
    "gradle",
    "gradlew",
    "mvn",
    "swift build",
    "xcodebuild",
    "run build*",
    "run typecheck",
    "run lint",
    "run check",
    "webpack",
    "vite build",
    "rollup",
    "esbuild",
    "next build",
    "turbo run",
    "bun install",
    "bun i",
    "npm ci",
    "npm install",
    "npm i",
    "pnpm install",
    "pnpm i",
    "yarn install",
    "nix build",
    "nix-build",
    "nix flake check",
    "nixos-rebuild",
    "home-manager switch",
    "darwin-rebuild",
];

/// Bun's own commands: any other first word runs a package script.
const BUN_COMMANDS: &[&str] = &[
    "test", "install", "i", "add", "a", "remove", "rm", "x", "run", "build", "create", "init",
    "upgrade", "pm", "link", "unlink", "outdated", "update", "publish", "patch", "repl", "exec",
    "audit", "info", "why",
];

/// pnpm's and Yarn's own commands: any other first word runs a package
/// script.
const MANAGER_COMMANDS: &[&str] = &[
    "add",
    "audit",
    "bin",
    "cache",
    "config",
    "create",
    "dedupe",
    "deploy",
    "dlx",
    "env",
    "exec",
    "fetch",
    "global",
    "help",
    "i",
    "import",
    "info",
    "init",
    "install",
    "licenses",
    "link",
    "list",
    "ls",
    "outdated",
    "pack",
    "patch",
    "prune",
    "publish",
    "rebuild",
    "remove",
    "rm",
    "root",
    "setup",
    "store",
    "unlink",
    "up",
    "update",
    "upgrade",
    "version",
    "why",
    "workspace",
    "workspaces",
];

/// Cargo's options before its subcommand whose value is the next word.
const CARGO_VALUED: &[&str] = &["--manifest-path", "--config", "-Z", "--color", "-C"];

/// Whether `command` is heavy under `settings`. A disabled queue holds
/// nothing.
#[must_use]
pub fn heavy(command: &str, settings: &QueueSettings) -> Option<HeavyMatch> {
    if !settings.enabled {
        return None;
    }
    within(command, settings, 0)
}

fn within(command: &str, settings: &QueueSettings, depth: u8) -> Option<HeavyMatch> {
    // Nesting too deep to read isn't held for the queue: the queue routes
    // load, it guards nothing.
    let segments = lex(command, LexMode::Tolerant).unwrap_or_default();
    segments
        .iter()
        .find_map(|segment| run(&words(segment), settings, depth))
}

/// What the command `words` start matches under `settings`, past its
/// wrappers, and inside the shell it opens unless `depth` is at the limit.
///
/// An npm, pnpm or Yarn command is matched as typed too, but for its
/// directory, so a user's pattern such as `pnpm dev` or
/// `npm --prefix web run dev` still holds or frees it. One that may run a
/// package's binary is matched as that binary too ([`binary`]). Both also
/// read the command a runner starts, such as the `pnpm vitest` of
/// `npx pnpm vitest`.
fn run(words: &[&str], settings: &QueueSettings, depth: u8) -> Option<HeavyMatch> {
    let words = unwrap(words);
    if depth < MAX_DEPTH {
        match inner(words) {
            Some(Inner::Script(script)) => return within(script, settings, depth + 1),
            Some(Inner::Words(words)) => return run(words, settings, depth + 1),
            None => {}
        }
    }
    let normalised = normalise(words);
    let started = past_runners(words);
    let others = [typed(words), typed(started), binary(started)];
    let found = |pattern: &str| {
        matches(pattern, &normalised).or_else(|| {
            others
                .iter()
                .flatten()
                .find_map(|words| matches(pattern, words))
        })
    };
    if normalised.is_empty()
        || settings
            .exempt_patterns
            .iter()
            .any(|pattern| found(pattern).is_some())
    {
        return None;
    }
    BUILT_IN
        .iter()
        .copied()
        .chain(settings.extra_patterns.iter().map(String::as_str))
        .find_map(found)
        .map(|label| HeavyMatch { label })
}

/// The options of npm, pnpm or Yarn, before the command or script, whose
/// value is the next word; none for another `head`.
fn manager_valued(head: &str) -> &'static [&'static str] {
    match head {
        "npm" => &[
            "--prefix",
            "-w",
            "--workspace",
            "--loglevel",
            "--registry",
            "--cache",
            "--userconfig",
        ],
        "pnpm" => &[
            "-F",
            "--filter",
            "--filter-prod",
            "-C",
            "--dir",
            "--reporter",
            "--loglevel",
            "--workspace-concurrency",
        ],
        "yarn" => &[
            "--cwd",
            "--mutex",
            "--cache-folder",
            "--modules-folder",
            "--registry",
            "--network-timeout",
        ],
        _ => &[],
    }
}

/// Whether `first`, the word after the package manager `head`, is none of its
/// own commands: it then runs the package script of that name, or the binary
/// when no script has it.
fn is_implicit(head: &str, first: &str) -> bool {
    !first.is_empty()
        && !first.starts_with('-')
        && match head {
            "pnpm" | "yarn" => !MANAGER_COMMANDS.contains(&first),
            "bun" => !first.contains(['/', '.']) && !BUN_COMMANDS.contains(&first),
            _ => false,
        }
}

/// An npm, pnpm or Yarn command as typed, but for its head's directory.
/// `None` for any other command.
fn typed<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    let (&head, rest) = words.split_first()?;
    let head = basename(head);
    matches!(head, "npm" | "pnpm" | "yarn")
        .then(|| std::iter::once(head).chain(rest.iter().copied()).collect())
}

/// What `words` run when they name a package's binary without `exec`, such
/// as `pnpm vitest`, as the patterns read it. `None` for any other command.
fn binary<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    let (&head, rest) = words.split_first()?;
    let head = basename(head);
    let rest = options(rest, manager_valued(head));
    is_implicit(head, rest.first()?).then(|| normalise(rest))
}

/// The command that the runners at the head of `words` start (`npx`, `bunx`,
/// `pnpm dlx`, `yarn exec`, `python -m`), however many are nested; `words`
/// itself when it starts with none.
fn past_runners<'a, 'b>(words: &'b [&'a str]) -> &'b [&'a str] {
    let Some((&head, rest)) = words.split_first() else {
        return words;
    };
    let head = basename(head);
    let rest = if matches!(head, "pnpm" | "yarn") {
        options(rest, manager_valued(head))
    } else {
        rest
    };
    let first = rest.first().copied().unwrap_or_default();
    let tail = rest.get(1..).unwrap_or_default();
    match head {
        "npx" | "bunx" => past_runners(skip_options(rest)),
        "pnpm" | "yarn" if matches!(first, "dlx" | "exec") => past_runners(skip_options(tail)),
        _ if head.starts_with("python") && first == "-m" => past_runners(tail),
        _ => words,
    }
}

/// `words` as the patterns read them: the head without its directory,
/// runners unwrapped, package scripts as `run <script>` past the manager's
/// leading options, cargo without its toolchain and options before the
/// subcommand.
fn normalise<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let Some((&head, rest)) = past_runners(words).split_first() else {
        return Vec::new();
    };
    let head = basename(head);
    let rest = if matches!(head, "npm" | "pnpm" | "yarn") {
        options(rest, manager_valued(head))
    } else {
        rest
    };
    let first = rest.first().copied().unwrap_or_default();
    let tail = rest.get(1..).unwrap_or_default();
    let script = |rest: &[&'a str]| -> Vec<&'a str> {
        std::iter::once("run").chain(rest.iter().copied()).collect()
    };
    match head {
        "npm" if matches!(first, "run" | "run-script") => script(tail),
        "pnpm" | "yarn" | "bun" if first == "run" => script(tail),
        "npm" | "pnpm" | "yarn" if matches!(first, "test" | "t") => script(&["test"]),
        _ if is_implicit(head, first) => script(rest),
        "cargo" => std::iter::once(head)
            .chain(past_cargo_options(rest).iter().copied())
            .collect(),
        _ => std::iter::once(head).chain(rest.iter().copied()).collect(),
    }
}

/// `words` past cargo's toolchain and the options before its subcommand.
fn past_cargo_options<'a, 'b>(mut words: &'b [&'a str]) -> &'b [&'a str] {
    while let Some((&word, after)) = words.split_first() {
        if word.starts_with('+') || (word.starts_with('-') && !CARGO_VALUED.contains(&word)) {
            words = after;
        } else if CARGO_VALUED.contains(&word) {
            words = after.get(1..).unwrap_or_default();
        } else {
            break;
        }
    }
    words
}

/// `words` past their leading options.
fn skip_options<'a, 'b>(words: &'b [&'a str]) -> &'b [&'a str] {
    let options = words
        .iter()
        .take_while(|word| word.starts_with('-'))
        .count();
    words.get(options..).unwrap_or_default()
}

/// What `words` match of `pattern` (its tokens, each a glob with `*`), as
/// a label: the words matched, joined.
fn matches(pattern: &str, words: &[&str]) -> Option<String> {
    let tokens: Vec<&str> = pattern.split_whitespace().collect();
    let fits = !tokens.is_empty()
        && tokens.len() <= words.len()
        && tokens
            .iter()
            .zip(words)
            .all(|(token, word)| glob(token, word));
    fits.then(|| {
        words
            .iter()
            .take(tokens.len())
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    })
}

/// Whether `text` matches `pattern`, where `*` stands for any run of
/// characters.
fn glob(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((prefix, rest)) => text.strip_prefix(prefix).is_some_and(|text| {
            (0..=text.len()).any(|at| text.get(at..).is_some_and(|tail| glob(rest, tail)))
        }),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::queue::QueueSettings;

    use super::{glob, heavy};

    #[test]
    fn exempt_wins_over_the_built_in_list_and_the_users_own() {
        let settings = QueueSettings {
            extra_patterns: vec!["just build*".to_owned()],
            exempt_patterns: vec!["cargo test --doc".to_owned(), "just build-docs".to_owned()],
            ..QueueSettings::default()
        };
        let label = |command: &str| heavy(command, &settings).map(|found| found.label);

        assert_eq!(label("just build-all").as_deref(), Some("just build-all"));
        assert_eq!(label("just build-docs"), None);
        assert_eq!(label("cargo test --doc"), None);
        assert_eq!(label("cargo test -p x").as_deref(), Some("cargo test"));
        assert_eq!(
            heavy(
                "cargo test",
                &QueueSettings {
                    enabled: false,
                    ..QueueSettings::default()
                }
            ),
            None
        );
    }

    #[test]
    fn a_script_pnpm_or_yarn_runs_without_run_is_held() {
        let settings = QueueSettings::default();
        let label = |command: &str| heavy(command, &settings).map(|found| found.label);

        assert_eq!(label("pnpm build").as_deref(), Some("run build"));
        assert_eq!(label("yarn lint").as_deref(), Some("run lint"));
        assert_eq!(label("pnpm install").as_deref(), Some("pnpm install"));
        assert_eq!(label("yarn why left-pad"), None);

        let typed = QueueSettings {
            extra_patterns: vec!["pnpm dev".to_owned()],
            exempt_patterns: vec!["yarn lint".to_owned()],
            ..QueueSettings::default()
        };
        let label = |command: &str| heavy(command, &typed).map(|found| found.label);

        assert_eq!(label("pnpm dev").as_deref(), Some("pnpm dev"));
        assert_eq!(label("/opt/bin/pnpm dev").as_deref(), Some("pnpm dev"));
        assert_eq!(label("yarn lint"), None);
        assert_eq!(label("/opt/bin/yarn lint"), None);
    }

    #[test]
    fn a_binary_a_manager_runs_without_exec_is_held() {
        let settings = QueueSettings::default();
        let label = |command: &str| heavy(command, &settings).map(|found| found.label);

        assert_eq!(label("pnpm vitest").as_deref(), Some("vitest"));
        assert_eq!(label("yarn jest --watch").as_deref(), Some("jest"));
        assert_eq!(label("yarn --cwd web tsc").as_deref(), Some("tsc"));
        assert_eq!(label("bun vite build").as_deref(), Some("vite build"));
        assert_eq!(label("pnpm prettier ."), None);
        assert_eq!(label("pnpm add vitest"), None);

        let exempt = QueueSettings {
            exempt_patterns: vec!["vitest related".to_owned()],
            ..QueueSettings::default()
        };
        assert_eq!(heavy("pnpm vitest related a.ts", &exempt), None);
    }

    #[test]
    fn a_binary_a_manager_runs_behind_a_runner_is_held() {
        let settings = QueueSettings::default();
        let label = |command: &str| heavy(command, &settings).map(|found| found.label);

        assert_eq!(label("npx pnpm vitest").as_deref(), Some("vitest"));
        assert_eq!(label("bunx --bun yarn jest").as_deref(), Some("jest"));
        assert_eq!(label("pnpm dlx yarn tsc").as_deref(), Some("tsc"));
        assert_eq!(label("npx pnpm build").as_deref(), Some("run build"));
        assert_eq!(label("npx pnpm prettier ."), None);

        for pattern in ["vitest related", "pnpm vitest"] {
            let exempt = QueueSettings {
                exempt_patterns: vec![pattern.to_owned()],
                ..QueueSettings::default()
            };
            let found = heavy("npx pnpm vitest related a.ts", &exempt);
            assert_eq!(found, None, "{pattern}");
        }
    }

    #[test]
    fn a_managers_leading_options_do_not_hide_the_script() {
        let settings = QueueSettings::default();
        let label = |command: &str| heavy(command, &settings).map(|found| found.label);

        for command in [
            "pnpm --filter web build",
            "pnpm -r --filter=web run build",
            "yarn --cwd web build",
            "npm --prefix web run build",
        ] {
            assert_eq!(label(command).as_deref(), Some("run build"), "{command}");
        }

        let typed = QueueSettings {
            extra_patterns: vec!["npm --prefix web run dev".to_owned()],
            exempt_patterns: vec!["npm --prefix web run build".to_owned()],
            ..QueueSettings::default()
        };
        let label = |command: &str| heavy(command, &typed).map(|found| found.label);

        assert_eq!(
            label("npm --prefix web run dev").as_deref(),
            Some("npm --prefix web run dev")
        );
        assert_eq!(label("npm --prefix web run build"), None);
    }

    #[test]
    fn a_star_stands_for_any_run_inside_a_token() {
        assert!(glob("test*", "test:unit"));
        assert!(glob("*build", "prebuild"));
        assert!(glob("a*c*e", "abcde"));
        assert!(!glob("test*", "tes"));
    }
}
