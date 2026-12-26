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
    let Some(at) = global_options(args)? else {
        return Ok(());
    };
    match args.get(at..).and_then(<[Word]>::split_first) {
        Some((sub, rest)) => subcommand(sub.text.as_str(), rest),
        None => Ok(()),
    }
}

/// Where `args`' subcommand is, past the global options git reads with;
/// `None` when `--version` or `--help` is the whole call.
fn global_options(args: &[Word]) -> Result<Option<usize>, Denial> {
    let mut at = 0;
    while let Some(word) = args.get(at) {
        let text = word.text.as_str();
        if !text.starts_with('-') {
            break;
        }
        at += match text {
            "-C" => 2,
            "--no-pager" | "-P" | "--no-optional-locks" | "--literal-pathspecs" => 1,
            "--version" | "--help" | "-h" => return Ok(None),
            _ => return deny(global_refused(text)),
        };
    }
    Ok(Some(at))
}

/// Why the global option `text` is refused.
fn global_refused(text: &str) -> String {
    if text.starts_with("-c") || text.starts_with("--config-env") {
        format!(
            "`git {text}` sets configuration for the call, and keys like `diff.external`, \
             `core.fsmonitor`, `core.pager` and `textconv` name programs git runs."
        )
    } else if text.starts_with("--exec-path") {
        "`git --exec-path` points git at other programs to run.".to_owned()
    } else if text.starts_with("--git-dir") || text.starts_with("--work-tree") {
        format!(
            "`git {text}` opens a repository wherever it points, even one whose configuration \
             names programs git runs; run git inside the repository, or with `-C <path>`."
        )
    } else if matches!(text, "-p" | "--paginate") {
        format!("`git {text}` runs a pager program.")
    } else {
        format!("`git {text}` isn't a global option known to only read.")
    }
}

/// Whether `git sub rest` only reads.
fn subcommand(sub: &str, rest: &[Word]) -> Result<(), Denial> {
    match sub {
        sub if READERS.contains(&sub) => reader(sub, rest),
        "branch" => listing(&BRANCH, rest),
        "tag" => listing(&TAG, rest),
        "config" => config(rest),
        "symbolic-ref" => symbolic_ref(rest),
        "remote" => match first_operand(rest) {
            None | Some("show" | "get-url") => Ok(()),
            Some(other) => deny(format!("`git remote {other}` changes remotes.")),
        },
        // git reads the word right after `stash` as the subcommand; any flag there is `push`'s.
        // `list` and `show` take log's and diff's options, `--output` among them.
        "stash" => match rest.first().map(|word| word.text.as_str()) {
            Some("list" | "show") => reader("stash", rest),
            None => deny("A bare `git stash` stashes the changes away.".to_owned()),
            Some(other) => deny(format!(
                "`git stash {other}` changes the stash or the files."
            )),
        },
        _ => by_operand(sub, rest),
    }
}

/// The subcommands that read or write by their first operand, and the
/// rest, which write.
fn by_operand(sub: &str, rest: &[Word]) -> Result<(), Denial> {
    match sub {
        "worktree" => match first_operand(rest) {
            Some("list") => Ok(()),
            _ => deny("`git worktree` reads only as `git worktree list`.".to_owned()),
        },
        "reflog" => match first_operand(rest) {
            // Its reading forms take log's options, `--output` among them.
            None | Some("show" | "list" | "exists") => reader("reflog", rest),
            Some(other) => deny(format!("`git reflog {other}` changes the reflog.")),
        },
        "notes" => notes(rest),
        "submodule" => match first_operand(rest) {
            None | Some("status") => Ok(()),
            Some(other) => deny(format!("`git submodule {other}` changes submodules.")),
        },
        other => deny(format!(
            "`git {other}` changes the repository, or isn't a read git is known for."
        )),
    }
}

/// `notes`, past its `--ref`: it lists and shows.
fn notes(rest: &[Word]) -> Result<(), Denial> {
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

/// What a reading subcommand's own flags may do past `--output` and
/// `--ext-diff`, which every one refuses.
struct Flags {
    /// Its long flags that run a program.
    long: &'static [&'static str],
    /// Its short ones.
    short: &'static str,
    /// Its short flags whose value follows them.
    values: &'static str,
    /// What they do.
    does: &'static str,
}

impl Flags {
    /// The flags of the reading subcommand `sub` that run a program.
    fn of(sub: &str) -> Self {
        let (long, short, values, does): (&'static [&'static str], _, _, _) = match sub {
            "grep" => (
                &["--open-files-in-pager"],
                "O",
                "efABCm",
                "runs a pager program",
            ),
            "ls-remote" => (&["--upload-pack", "--exec"], "u", "o", "runs a program"),
            _ => (&[], "", "", ""),
        };
        Self {
            long,
            short,
            values,
            does,
        }
    }

    /// Refuses the long option `name` (past its `--`) of `git sub` if it
    /// writes or runs a program.
    fn long(&self, sub: &str, name: &str) -> Result<(), Denial> {
        let name = name.split('=').next().unwrap_or(name);
        if long_match(&["--output"], name).is_some() {
            return deny(format!("`git {sub} --output` writes a file."));
        }
        if long_match(&["--ext-diff"], name).is_some() {
            return deny(format!(
                "`git {sub} --ext-diff` runs an external diff program."
            ));
        }
        match long_match(self.long, name) {
            Some(flag) => deny(format!("`git {sub} {flag}` {}.", self.does)),
            None => Ok(()),
        }
    }

    /// Refuses the short options `letters` of `git sub` if one runs a
    /// program; one whose value is the next word takes it from `words`.
    fn short(
        &self,
        sub: &str,
        letters: &str,
        words: &mut std::slice::Iter<'_, Word>,
    ) -> Result<(), Denial> {
        for (at, letter) in letters.char_indices() {
            if self.short.contains(letter) {
                return deny(format!("`git {sub} -{letter}` {}.", self.does));
            }
            if self.values.contains(letter) {
                if at + 1 == letters.len() {
                    words.next();
                }
                break;
            }
        }
        Ok(())
    }
}

/// A reading subcommand, without the flags that write or run a program.
fn reader(sub: &str, args: &[Word]) -> Result<(), Denial> {
    let flags = Flags::of(sub);
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if text == "--" {
            break;
        }
        if let Some(name) = text.strip_prefix("--") {
            flags.long(sub, name)?;
        } else if let Some(letters) = text.strip_prefix('-') {
            flags.short(sub, letters, &mut words)?;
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
            lists |= form
                .lists
                .iter()
                .any(|flag| flag.strip_prefix("--") == Some(name));
            if value.is_none() && long_match(form.valued, name).is_some() {
                words.next();
            }
        } else {
            for letter in text.chars().skip(1) {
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
/// subcommands), and nothing that changes it. The legacy form reads
/// options only up to its first operand: in `git config k v --get` the
/// `--get` is a value pattern, and the call sets `k`.
fn config(args: &[Word]) -> Result<(), Denial> {
    let mut reads = false;
    let mut first = true;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        reads |= if let Some(long) = text.strip_prefix("--") {
            config_long(long, &mut words)?
        } else if let Some(letters) = text.strip_prefix('-').filter(|letters| !letters.is_empty()) {
            config_short(letters, &mut words)?
        } else if std::mem::take(&mut first) {
            let verb = config_verb(text)?;
            if !verb {
                break;
            }
            verb
        } else {
            false
        };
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

/// A long option of `config` (past its `--`): whether it reads. One that
/// changes the configuration is refused; one whose value is the next word
/// takes it from `words`.
fn config_long(long: &str, words: &mut std::slice::Iter<'_, Word>) -> Result<bool, Denial> {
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
    let (name, value) = long
        .split_once('=')
        .map_or((long, None), |(name, value)| (name, Some(value)));
    if let Some(flag) = long_match(DENIED, name) {
        return config_changes(flag);
    }
    let spelled = |flags: &[&str]| {
        flags
            .iter()
            .any(|flag| flag.strip_prefix("--") == Some(name))
    };
    if value.is_none() && spelled(VALUED) {
        words.next();
    }
    Ok(spelled(READS))
}

/// Short options of `config`: whether they read. `-e` edits; `-f`'s value
/// may be the next word.
fn config_short(letters: &str, words: &mut std::slice::Iter<'_, Word>) -> Result<bool, Denial> {
    let mut reads = false;
    for (at, letter) in letters.char_indices() {
        match letter {
            'e' => return config_changes("-e"),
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
    Ok(reads)
}

/// `config`'s subcommand `text`: whether it reads; one that changes the
/// configuration is refused.
fn config_verb(text: &str) -> Result<bool, Denial> {
    match text {
        "get" | "list" => Ok(true),
        "set" | "unset" | "rename-section" | "remove-section" | "edit" => config_changes(text),
        _ => Ok(false),
    }
}

fn config_changes<T>(what: &str) -> Result<T, Denial> {
    deny(format!("`git config {what}` changes the configuration."))
}

/// `symbolic-ref` with one operand, reading it: `args` may hold only the
/// flags of its reading form, one to a word, so no cluster or abbreviation
/// of one that deletes passes. Every word after `--` is an operand.
fn symbolic_ref(args: &[Word]) -> Result<(), Denial> {
    let mut operands = 0;
    let mut options = true;
    for word in args {
        match word.text.as_str() {
            "--" if options => options = false,
            "-q" | "--quiet" | "--short" | "--recurse" | "--no-recurse" if options => {}
            text if options && text.starts_with('-') => {
                return deny(format!("`git symbolic-ref {text}` changes a reference."));
            }
            _ => operands += 1,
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
