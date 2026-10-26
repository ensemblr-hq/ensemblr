//! `git`'s reading forms (the plan's §1.1.1 "git"): a few global options,
//! the subcommands that only read (without `--output`, `--ext-diff` and
//! the few flags that run a program), and the subcommands that also write,
//! in their reading forms only.

use super::super::Denial;
use super::super::lex::Word;
use super::super::words::long_match;
use super::opaque;

/// Subcommands that only read.
const READERS: &[&str] = &[
    "status",
    "log",
    "show",
    "diff",
    "diff-tree",
    "diff-index",
    "diff-files",
    "rev-parse",
    "rev-list",
    "ls-files",
    "ls-tree",
    "ls-remote",
    "cat-file",
    "blame",
    "annotate",
    "shortlog",
    "describe",
    "name-rev",
    "merge-base",
    "show-ref",
    "for-each-ref",
    "count-objects",
    "check-ignore",
    "check-attr",
    "var",
    "version",
    "help",
    "whatchanged",
    "range-diff",
    "cherry",
    "grep",
];

fn deny<T>(message: String) -> Result<T, Denial> {
    Err(Denial::new(message))
}

/// Whether `git args` only reads.
pub(super) fn git(args: &[Word]) -> Result<(), Denial> {
    opaque("git", args)?;
    let mut at = 0;
    while let Some(word) = args.get(at) {
        let text = word.text.as_str();
        if !text.starts_with('-') {
            break;
        }
        at += match text {
            "-C" | "--git-dir" | "--work-tree" => 2,
            "--no-pager" | "-P" | "--no-optional-locks" | "--literal-pathspecs" => 1,
            _ if text.starts_with("--git-dir=") || text.starts_with("--work-tree=") => 1,
            "--version" | "--help" | "-h" => return Ok(()),
            _ if text.starts_with("-c") || text.starts_with("--config-env") => {
                return deny(format!(
                    "`git {text}` sets configuration for the call, and keys like \
                     `diff.external`, `core.fsmonitor`, `core.pager` and `textconv` name \
                     programs git runs."
                ));
            }
            _ if text.starts_with("--exec-path") => {
                return deny("`git --exec-path` points git at other programs to run.".to_owned());
            }
            "-p" | "--paginate" => {
                return deny(format!("`git {text}` runs a pager program."));
            }
            _ => {
                return deny(format!(
                    "`git {text}` isn't a global option known to only read."
                ));
            }
        };
    }
    let Some(sub) = args.get(at) else {
        return Ok(());
    };
    let rest = &args[at + 1..];
    match sub.text.as_str() {
        sub if READERS.contains(&sub) => reader(sub, rest),
        "branch" => listing(&BRANCH, rest),
        "tag" => listing(&TAG, rest),
        "config" => config(rest),
        "remote" => match first_operand(rest) {
            None | Some("show" | "get-url") => Ok(()),
            Some(other) => deny(format!("`git remote {other}` changes remotes.")),
        },
        "stash" => match first_operand(rest) {
            Some("list" | "show") => Ok(()),
            None => deny("A bare `git stash` stashes the changes away.".to_owned()),
            Some(other) => deny(format!(
                "`git stash {other}` changes the stash or the files."
            )),
        },
        "worktree" => match first_operand(rest) {
            Some("list") => Ok(()),
            _ => deny("`git worktree` reads only as `git worktree list`.".to_owned()),
        },
        "reflog" => match first_operand(rest) {
            None | Some("show" | "list" | "exists") => Ok(()),
            Some(other) => deny(format!("`git reflog {other}` changes the reflog.")),
        },
        "notes" => {
            let at = match rest.first().map(|word| word.text.as_str()) {
                Some("--ref") => 2,
                Some(text) if text.starts_with("--ref=") => 1,
                _ => 0,
            };
            match first_operand(rest.get(at..).unwrap_or_default()) {
                None | Some("list" | "show") => Ok(()),
                Some(other) => deny(format!("`git notes {other}` changes notes.")),
            }
        }
        "submodule" => match first_operand(rest) {
            None | Some("status") => Ok(()),
            Some(other) => deny(format!("`git submodule {other}` changes submodules.")),
        },
        "symbolic-ref" => symbolic_ref(rest),
        other => deny(format!(
            "`git {other}` changes the repository, or isn't a read git is known for."
        )),
    }
}

/// A reading subcommand, without the flags that write or run a program.
fn reader(sub: &str, args: &[Word]) -> Result<(), Denial> {
    let (long, short, values, does): (&[&str], &str, &str, &str) = match sub {
        "grep" => (
            &["--open-files-in-pager"],
            "O",
            "efABCm",
            "runs a pager program",
        ),
        "ls-remote" => (&["--upload-pack"], "u", "o", "runs a program"),
        _ => (&[], "", "", ""),
    };
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if text == "--" {
            break;
        }
        if let Some(name) = text.strip_prefix("--") {
            let name = name.split('=').next().unwrap_or(name);
            if long_match(&["--output"], name).is_some() {
                return deny(format!("`git {sub} --output` writes a file."));
            }
            if long_match(&["--ext-diff"], name).is_some() {
                return deny(format!(
                    "`git {sub} --ext-diff` runs an external diff program."
                ));
            }
            if let Some(flag) = long_match(long, name) {
                return deny(format!("`git {sub} {flag}` {does}."));
            }
        } else if let Some(letters) = text.strip_prefix('-') {
            for (at, letter) in letters.char_indices() {
                if short.contains(letter) {
                    return deny(format!("`git {sub} -{letter}` {does}."));
                }
                if values.contains(letter) {
                    if at + 1 == letters.len() {
                        words.next();
                    }
                    break;
                }
            }
        }
    }
    Ok(())
}

/// `branch` and `tag`: they list unless they name something without a
/// listing flag, or carry a flag that changes them.
struct Listing {
    sub: &'static str,
    /// Its long flags that change things.
    denied: &'static [&'static str],
    /// Its short ones.
    short: &'static str,
    /// Its long flags whose value is the next word.
    valued: &'static [&'static str],
    /// Its long flags that make an operand a pattern or a name to read.
    lists: &'static [&'static str],
    /// Its short ones.
    lists_short: &'static str,
    /// What naming one does.
    names: &'static str,
}

const FILTERS: &[&str] = &[
    "--contains",
    "--no-contains",
    "--merged",
    "--no-merged",
    "--points-at",
    "--sort",
    "--format",
];

const BRANCH: Listing = Listing {
    sub: "branch",
    denied: &[
        "--delete",
        "--move",
        "--copy",
        "--force",
        "--set-upstream-to",
        "--set-upstream",
        "--unset-upstream",
        "--edit-description",
        "--track",
        "--no-track",
        "--create-reflog",
        "--recurse-submodules",
    ],
    short: "dDmMcCfut",
    valued: FILTERS,
    lists: &["--list"],
    lists_short: "l",
    names: "creates a branch",
};

const TAG: Listing = Listing {
    sub: "tag",
    denied: &[
        "--delete",
        "--annotate",
        "--sign",
        "--local-user",
        "--force",
        "--message",
        "--file",
        "--edit",
        "--cleanup",
        "--create-reflog",
        "--trailer",
    ],
    short: "dasmfuFe",
    valued: FILTERS,
    lists: &["--list", "--verify"],
    lists_short: "lnv",
    names: "creates a tag",
};

fn listing(form: &Listing, args: &[Word]) -> Result<(), Denial> {
    let sub = form.sub;
    let mut lists = false;
    let mut named = false;
    let mut ended = false;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if ended || !text.starts_with('-') || text == "-" {
            named = true;
        } else if text == "--" {
            ended = true;
        } else if let Some(long) = text.strip_prefix("--") {
            let (name, value) = long
                .split_once('=')
                .map_or((long, None), |(name, value)| (name, Some(value)));
            if let Some(flag) = long_match(form.denied, name) {
                return deny(format!("`git {sub} {flag}` changes it."));
            }
            lists |= form.lists.iter().any(|flag| flag[2..] == *name);
            if value.is_none() && long_match(form.valued, name).is_some() {
                words.next();
            }
        } else {
            for letter in text[1..].chars() {
                if form.short.contains(letter) {
                    return deny(format!("`git {sub} -{letter}` changes it."));
                }
                lists |= form.lists_short.contains(letter);
            }
        }
    }
    if named && !lists {
        return deny(format!(
            "`git {sub} <name>` {}; list them with `git {sub} --list <pattern>`.",
            form.names
        ));
    }
    Ok(())
}

/// `config` with `--get…` or `--list` (or the `get` and `list`
/// subcommands), and nothing that changes it.
fn config(args: &[Word]) -> Result<(), Denial> {
    const DENIED: &[&str] = &[
        "--unset",
        "--unset-all",
        "--add",
        "--replace-all",
        "--rename-section",
        "--remove-section",
        "--edit",
    ];
    const READS: &[&str] = &[
        "--get",
        "--get-all",
        "--get-regexp",
        "--get-urlmatch",
        "--get-color",
        "--get-colorbool",
        "--list",
    ];
    const VALUED: &[&str] = &["--file", "--blob", "--type", "--default", "--comment"];
    let changes = |what: &str| deny(format!("`git config {what}` changes the configuration."));
    let mut reads = false;
    let mut first = true;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if let Some(long) = text.strip_prefix("--") {
            let (name, value) = long
                .split_once('=')
                .map_or((long, None), |(name, value)| (name, Some(value)));
            if let Some(flag) = long_match(DENIED, name) {
                return changes(flag);
            }
            reads |= READS.iter().any(|flag| flag[2..] == *name);
            if value.is_none() && VALUED.iter().any(|flag| flag[2..] == *name) {
                words.next();
            }
        } else if let Some(letters) = text.strip_prefix('-').filter(|letters| !letters.is_empty()) {
            for (at, letter) in letters.char_indices() {
                match letter {
                    'e' => return changes("-e"),
                    'l' => reads = true,
                    'f' => {
                        if at + 1 == letters.len() {
                            words.next();
                        }
                        break;
                    }
                    _ => {}
                }
            }
        } else if std::mem::take(&mut first) {
            match text {
                "get" | "list" => reads = true,
                "set" | "unset" | "rename-section" | "remove-section" | "edit" => {
                    return changes(text);
                }
                _ => {}
            }
        }
    }
    if reads {
        Ok(())
    } else {
        deny(
            "`git config` without `--get` or `--list` may set a value; read with `git config \
             --get <key>` or `git config list`."
                .to_owned(),
        )
    }
}

/// `symbolic-ref` with one operand, reading it.
fn symbolic_ref(args: &[Word]) -> Result<(), Denial> {
    let mut operands = 0;
    for word in args {
        match word.text.as_str() {
            "-d" | "--delete" | "-m" => {
                return deny(format!(
                    "`git symbolic-ref {}` changes a reference.",
                    word.text
                ));
            }
            text if !text.starts_with('-') => operands += 1,
            _ => {}
        }
    }
    if operands == 1 {
        Ok(())
    } else {
        deny("`git symbolic-ref` with two operands sets a reference.".to_owned())
    }
}

/// The first word of `args` that isn't an option, before `--`.
fn first_operand(args: &[Word]) -> Option<&str> {
    args.iter()
        .map(|word| word.text.as_str())
        .take_while(|text| *text != "--")
        .find(|text| !text.starts_with('-'))
}
