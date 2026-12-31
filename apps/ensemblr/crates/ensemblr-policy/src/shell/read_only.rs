//! The read-only bash classifier (the plan's §1.1.1): a strict lex, then
//! every segment's redirections and command against an allowlist that
//! denies by default.
//!
//! - Output goes to `/dev/null` only; descriptors may be duplicated; input
//!   and herestrings are reads.
//! - The head is a bare name, written out. Interpreters and exec wrappers
//!   are refused; `<tool> --version` (or `-V`) alone is a read.
//! - [`READERS`] take any arguments. [`GUARDS`] deny their writing flags in
//!   every spelling (`--flag=value`, an abbreviated long name, a
//!   single-dash cluster scanned up to a letter that takes a value) and any
//!   word that could expand into a flag (Q15). `git`, `gh`, `glab`, `just`,
//!   `sed`, `find`, `xxd`, `test` and `printf` have readers of their own
//!   ([`git`], [`glab`], [`tools`]).
//!
//! Over-blocking is what makes users turn a mode off: every tightening
//! adds the reading forms it nearly broke to `plan-bash.tsv`.

mod git;
mod glab;
mod tools;

use super::Denial;
use super::lex::{LexMode, Redirect, RedirectOp, Segment, Word, lex};
use super::words::long_match;

/// Whether `command` only reads.
///
/// # Errors
///
/// The [`Denial`] of the first thing in it that may not: what the strict
/// lexer refused, a redirection, or a command.
pub fn read_only(command: &str) -> Result<(), Denial> {
    let segments =
        lex(command, LexMode::Strict).map_err(|violation| Denial::new(violation.message))?;
    segments.iter().try_for_each(segment)
}

fn segment(segment: &Segment) -> Result<(), Denial> {
    segment.redirects.iter().try_for_each(redirect)?;
    match segment.words.split_first() {
        Some((head, args)) => command(head, args),
        None => Ok(()),
    }
}

fn redirect(redirect: &Redirect) -> Result<(), Denial> {
    let target = &redirect.target;
    match redirect.op {
        RedirectOp::Read | RedirectOp::Duplicate | RedirectOp::HereString => Ok(()),
        RedirectOp::Write | RedirectOp::Append if target.text == "/dev/null" && !target.expands => {
            Ok(())
        }
        RedirectOp::Write | RedirectOp::Append => Err(Denial::new(format!(
            "A redirection writes `{}`; only `/dev/null` may take output.",
            target.text
        ))),
        RedirectOp::Clobber => Err(Denial::new("`>|` writes a file past `noclobber`.")),
        RedirectOp::ReadWrite => Err(Denial::new("`<>` opens a file for writing.")),
        RedirectOp::HereDoc => Err(Denial::new(
            "A heredoc (`<<`) feeds a command text that can't be read ahead of time.",
        )),
    }
}

/// Programs that run other commands or programs: refused at the head,
/// whatever follows (`python*` too).
const INTERPRETERS: &[&str] = &[
    "sh", "bash", "zsh", "dash", "ksh", "fish", "eval", "exec", "source", ".", "env", "xargs",
    "nohup", "time", "timeout", "nice", "sudo", "doas", "watch", "command", "builtin", "awk",
    "gawk", "mawk", "nawk", "perl", "node", "deno", "bun", "bunx", "npx", "ruby", "php", "lua",
    "make", "cargo", "npm", "pnpm", "yarn", "nix",
];

/// Tools whose `--version` or `-V`, alone, is a read.
const VERSIONED: &[&str] = &[
    "cargo", "rustc", "node", "npm", "pnpm", "bun", "deno", "python3", "go", "nix", "just", "gh",
    "glab", "git", "rg", "fd", "jq", "claude", "codex", "pi", "muse",
];

/// Commands that only read, whatever their arguments.
const READERS: &[&str] = &[
    "cat",
    "head",
    "tail",
    "wc",
    "nl",
    "tac",
    "rev",
    "od",
    "hexdump",
    "strings",
    "stat",
    "du",
    "df",
    "ls",
    "pwd",
    "echo",
    "true",
    "false",
    "which",
    "type",
    "whereis",
    "basename",
    "dirname",
    "realpath",
    "readlink",
    "cut",
    "tr",
    "comm",
    "join",
    "paste",
    "column",
    "fold",
    "fmt",
    "expand",
    "unexpand",
    "diff",
    "cmp",
    "md5sum",
    "sha1sum",
    "sha256sum",
    "sha512sum",
    "b2sum",
    "cksum",
    "jq",
    "grep",
    "egrep",
    "fgrep",
    "printenv",
    "id",
    "whoami",
    "uname",
    "nproc",
    "uptime",
    "free",
    "ps",
    "pgrep",
    "sleep",
    "cd",
    "pushd",
    "popd",
];

fn command(head: &Word, args: &[Word]) -> Result<(), Denial> {
    let name = head.text.as_str();
    written_out(head)?;
    if version(name, args) {
        return Ok(());
    }
    if INTERPRETERS.contains(&name) || name.starts_with("python") {
        return Err(Denial::new(format!(
            "`{name}` runs other commands or programs, which can't be read ahead of time."
        )));
    }
    if READERS.contains(&name) {
        return Ok(());
    }
    reader(name, args)
}

/// Refuses a head that isn't a name written out.
fn written_out(head: &Word) -> Result<(), Denial> {
    let name = head.text.as_str();
    if head.expands || name.is_empty() {
        return Err(Denial::new(format!(
            "The command's name, `{name}`, comes from an expansion or a glob; write it out."
        )));
    }
    if name.contains('/') {
        return Err(Denial::new(format!(
            "`{name}` runs a program by its path; only commands known by name are read-only."
        )));
    }
    Ok(())
}

/// `<tool> --version` (or `-V`) alone.
fn version(name: &str, args: &[Word]) -> bool {
    matches!(args, [flag] if matches!(flag.text.as_str(), "--version" | "-V"))
        && VERSIONED.contains(&name)
}

/// The commands with readers of their own, then the guarded ones.
fn reader(name: &str, args: &[Word]) -> Result<(), Denial> {
    match name {
        "git" => git::git(args),
        "gh" => tools::gh(args),
        "glab" => glab::glab(args),
        "just" => tools::just(args),
        "sed" => tools::sed(args),
        "find" => tools::find(args),
        "xxd" => tools::xxd(args),
        "test" | "[" => tools::test(name, args),
        "printf" => tools::printf(args),
        _ => match GUARDS.iter().find(|guard| guard.names.contains(&name)) {
            Some(guard) => guard.scan(name, args),
            None => Err(Denial::new(format!(
                "`{name}` isn't a command known to only read."
            ))),
        },
    }
}

/// A reader with flags that write: they are refused in every spelling.
struct Guard {
    /// The commands it guards.
    names: &'static [&'static str],
    /// Its writing flags, canonical: `-o`, `--output` (a long one matches
    /// its abbreviations too).
    denied: &'static [&'static str],
    /// What they do, to end "`sort -o` …".
    does: &'static str,
    /// Its short flags whose value follows them, attached or as the next
    /// word: a cluster's scan stops at one.
    values: &'static str,
    /// Its long flags whose value may be the next word.
    long_values: &'static [&'static str],
    /// What its operands may be.
    operands: Operands,
}

/// What a guarded command's operands may be.
enum Operands {
    /// Anything.
    Any,
    /// At most this many; past them, what the next does.
    AtMost(usize, &'static str),
    /// Each passes this check, or does what it says.
    Each(fn(&str) -> bool, &'static str),
}

const GUARDS: &[Guard] = &[
    Guard {
        names: &["sort"],
        denied: &["-o", "--output", "--compress-program"],
        does: "writes a file or runs a program",
        values: "ktST",
        long_values: &[],
        operands: Operands::Any,
    },
    Guard {
        names: &["uniq"],
        denied: &[],
        does: "",
        values: "fsw",
        long_values: &["--skip-fields", "--skip-chars", "--check-chars"],
        operands: Operands::AtMost(1, "writes its second operand"),
    },
    Guard {
        names: &["tree"],
        denied: &["-o", "-R"],
        does: "writes files",
        values: "IPLH",
        long_values: &[],
        operands: Operands::Any,
    },
    Guard {
        names: &["date"],
        denied: &["-s", "--set"],
        does: "sets the clock",
        values: "Idfrv",
        long_values: &["--date", "--file", "--reference"],
        operands: Operands::Each(
            |operand| operand.starts_with('+'),
            "sets the clock to an operand that isn't a `+FORMAT`",
        ),
    },
    Guard {
        names: &["hostname"],
        denied: &["-F", "--file", "-b", "--boot"],
        does: "sets the hostname",
        values: "",
        long_values: &[],
        operands: Operands::AtMost(0, "sets the hostname to its operand"),
    },
    Guard {
        names: &["file"],
        denied: &["-C", "--compile"],
        does: "writes a compiled magic file",
        values: "mfFeP",
        long_values: &[
            "--magic-file",
            "--files-from",
            "--separator",
            "--exclude",
            "--parameter",
        ],
        operands: Operands::Any,
    },
    Guard {
        names: &["base64"],
        denied: &["-o", "--output"],
        does: "writes a file",
        values: "bwi",
        long_values: &["--wrap", "--input", "--break"],
        operands: Operands::Any,
    },
    Guard {
        names: &["rg"],
        denied: &["--pre", "--hostname-bin"],
        does: "runs a program",
        values: "efgtTmABCMjEr",
        long_values: &[],
        operands: Operands::Any,
    },
    Guard {
        names: &["fd", "fdfind"],
        denied: &["-x", "--exec", "-X", "--exec-batch"],
        does: "runs a command on each match",
        values: "teEdjSco",
        long_values: &[],
        operands: Operands::Any,
    },
];

impl Guard {
    /// Whether `name args` keeps to reading.
    fn scan(&self, name: &str, args: &[Word]) -> Result<(), Denial> {
        opaque(name, args)?;
        let mut operands = 0;
        let mut ended = false;
        let mut words = args.iter();
        while let Some(word) = words.next() {
            let text = word.text.as_str();
            if ended || !text.starts_with('-') || text == "-" {
                operands += 1;
                self.operand(name, text, operands)?;
            } else if text == "--" {
                ended = true;
            } else if let Some(flag) = self.denied_flag(text, &mut words) {
                return Err(Denial::new(format!("`{name} {flag}` {}.", self.does)));
            }
        }
        Ok(())
    }

    /// The writing flag the option word `text` spells, if any; one whose
    /// value is the next word takes it from `words`.
    fn denied_flag(
        &self,
        text: &str,
        words: &mut std::slice::Iter<'_, Word>,
    ) -> Option<&'static str> {
        if let Some(long) = text.strip_prefix("--") {
            let (flag, value) = long
                .split_once('=')
                .map_or((long, None), |(flag, value)| (flag, Some(value)));
            let denied = long_match(self.denied, flag);
            if denied.is_none() && value.is_none() && long_match(self.long_values, flag).is_some() {
                words.next();
            }
            return denied;
        }
        let letters = text.get(1..).unwrap_or_default();
        for (at, letter) in letters.char_indices() {
            if let Some(flag) = short_match(self.denied, letter) {
                return Some(flag);
            }
            if self.values.contains(letter) {
                if at + letter.len_utf8() == letters.len() {
                    words.next();
                }
                break;
            }
        }
        None
    }

    fn operand(&self, name: &str, text: &str, count: usize) -> Result<(), Denial> {
        match self.operands {
            Operands::AtMost(most, does) if count > most => {
                Err(Denial::new(format!("`{name}` {does}.")))
            }
            Operands::Each(passes, does) if !passes(text) => {
                Err(Denial::new(format!("`{name} {text}` {does}.")))
            }
            _ => Ok(()),
        }
    }
}

/// The short flag of `flags` (`-o`) that `letter` spells.
fn short_match<'f>(flags: &[&'f str], letter: char) -> Option<&'f str> {
    flags.iter().copied().find(|flag| {
        let mut chars = flag.chars();
        chars.next() == Some('-') && chars.next() == Some(letter) && chars.next().is_none()
    })
}

/// Refuses a word of `name`'s that could expand into a flag (Q15).
fn opaque(name: &str, args: &[Word]) -> Result<(), Denial> {
    match args.iter().find(|word| word.opaque) {
        Some(word) => Err(Denial::new(format!(
            "`{}` can expand into a flag of `{name}`: write it out, prefix a path with `./`, or \
             quote a pattern.",
            word.text
        ))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::read_only;

    #[test]
    fn a_guarded_flag_is_refused_in_every_spelling() {
        for command in [
            "sort -o out in",
            "sort -no out in",
            "sort -o/tmp/out in",
            "sort --out=x in",
            "sort --output x in",
            "sort --compress=gzip in",
        ] {
            let denial = read_only(command).unwrap_err();
            assert!(denial.message.contains("sort"), "{command}: {denial:?}");
        }
        for command in ["sort -k1,1 -t, in", "sort -to in", "sort -- -o"] {
            assert!(read_only(command).is_ok(), "{command}");
        }
    }
}
