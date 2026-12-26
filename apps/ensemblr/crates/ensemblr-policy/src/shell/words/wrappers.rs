//! What the words behind a wrapper (`env`, `sudo`, `timeout` and the rest) may
//! be: its options, their values, its operand, or the program it runs.

/// Whether the program `name` runs the command after its own options: a
/// wrapper.
pub(super) fn is_wrapper(name: &str) -> bool {
    matches!(
        name,
        "env"
            | "nice"
            | "sudo"
            | "doas"
            | "timeout"
            | "flock"
            | "time"
            | "nohup"
            | "exec"
            | "command"
            | "builtin"
    )
}

/// The options of a wrapper whose meaning is certain: with a value or without
/// one, in every version of it. An option left out is read both ways, so a gap
/// here costs a needless match, never a missed one (ADR 0275).
#[derive(Debug, Default)]
pub(super) struct Options {
    /// The short ones without a value, as letters.
    bare: &'static str,
    /// The short ones with a value, as letters.
    valued: &'static str,
    /// The long ones without a value.
    long_bare: &'static [&'static str],
    /// The long ones with a value.
    long_valued: &'static [&'static str],
}

/// Returns the certain [`Options`] of the wrapper `name`.
pub(super) fn certain_options(name: &str) -> Options {
    match name {
        "env" => Options {
            bare: "iv0",
            valued: "uC",
            long_bare: &["ignore-environment", "null", "debug"],
            long_valued: &["unset", "chdir"],
        },
        "sudo" => Options {
            bare: "AbEHikKnPSs",
            valued: "CDgpRrTtUu",
            long_bare: &[
                "askpass",
                "background",
                "preserve-env",
                "set-home",
                "login",
                "non-interactive",
                "preserve-groups",
                "stdin",
                "shell",
            ],
            long_valued: &["user", "group", "chdir", "prompt"],
        },
        "doas" => Options {
            bare: "ns",
            valued: "Cu",
            ..Options::default()
        },
        "nice" => Options {
            bare: "0123456789",
            valued: "n",
            long_valued: &["adjustment"],
            ..Options::default()
        },
        "timeout" => Options {
            bare: "fpv",
            valued: "ks",
            long_bare: &["foreground", "preserve-status", "verbose"],
            long_valued: &["kill-after", "signal"],
        },
        "flock" => Options {
            bare: "eFnosux",
            valued: "Ew",
            long_bare: &[
                "exclusive",
                "shared",
                "nonblock",
                "nb",
                "close",
                "no-fork",
                "unlock",
                "verbose",
            ],
            long_valued: &["timeout", "wait", "conflict-exit-code"],
        },
        "time" => Options {
            bare: "alpv",
            valued: "o",
            ..Options::default()
        },
        "exec" => Options {
            bare: "cl",
            valued: "a",
            ..Options::default()
        },
        "command" => Options {
            bare: "pvV",
            ..Options::default()
        },
        _ => Options::default(),
    }
}

impl Options {
    /// Returns what the word after `option`, a word starting with `-`, is to
    /// it, or `None` when `option` isn't certain.
    pub(super) fn next_after(&self, option: &str) -> Option<Next> {
        if let Some(long) = option.strip_prefix("--") {
            let name = long.split('=').next().unwrap_or(long);
            let valued = self.long_valued.contains(&name);
            return (valued || self.long_bare.contains(&name)).then(|| {
                if valued && name == long {
                    Next::Value
                } else {
                    Next::Free
                }
            });
        }
        let mut letters = option.chars().skip(1);
        let Some(letter) = letters.find(|letter| !self.bare.contains(*letter)) else {
            return Some(Next::Free);
        };
        self.valued.contains(letter).then(|| {
            if letters.next().is_none() {
                Next::Value
            } else {
                Next::Free
            }
        })
    }
}

/// What a word is to the option before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Next {
    /// Nothing: there is no option before it, or one that takes no value.
    Free,
    /// Its value.
    Value,
    /// Its value or nothing: the option isn't certain.
    Doubtful,
}

/// What a word behind a wrapper is, when it isn't an option's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// `--`, or a variable `env` sets.
    Skipped,
    /// An option, with what the word after it is to it.
    Option(Next),
    /// The operand the wrapper takes or the program.
    Program,
    /// The same, or a variable for the program behind it: a wrapper other than
    /// `env` passes a word with a `=` on to run unless a shell reads it first.
    ProgramOrVariable,
}

impl Role {
    /// Returns the role of `word`, which the wrapper `name` is given, where
    /// `certain` is what the word after it is to it when it's an option whose
    /// meaning is certain.
    pub(super) fn of(name: &str, word: &str, certain: Option<Next>) -> Self {
        if word == "--" {
            Self::Skipped
        } else if word.starts_with('-') {
            let has_value = word.starts_with("--") && word.contains('=');
            let doubt = if has_value {
                Next::Free
            } else {
                Next::Doubtful
            };
            Self::Option(certain.unwrap_or(doubt))
        } else if !names_variable(word) {
            Self::Program
        } else if name == "env" {
            Self::Skipped
        } else {
            Self::ProgramOrVariable
        }
    }

    /// Returns whether a word of this role may be the program.
    pub(super) fn may_run(self) -> bool {
        matches!(self, Self::Program | Self::ProgramOrVariable)
    }
}

/// One way to read a wrapper's words as far as the walk got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Reading {
    /// How many operands the wrapper still takes before the program: `timeout`
    /// its duration and `flock` its lock file.
    pub(super) owed: usize,
    /// What the next word is to the one before it.
    pub(super) next: Next,
}

impl Reading {
    /// Returns where the words of the wrapper `name` start to be read.
    pub(super) fn first(name: &str) -> Self {
        Self {
            owed: usize::from(matches!(name, "timeout" | "flock")),
            next: Next::Free,
        }
    }

    /// Returns the ways to read on behind a word of `role`: one where it is the
    /// value of the option before it, and one where it stands for itself. Where
    /// it is the program for certain, nothing is left to read.
    pub(super) fn after(self, role: Role) -> impl Iterator<Item = Self> {
        let free = Self {
            next: Next::Free,
            ..self
        };
        let as_value = (self.next != Next::Free).then_some(free);
        let as_itself = match role {
            _ if self.next == Next::Value => None,
            Role::Option(next) => Some(Self { next, ..self }),
            Role::Program | Role::ProgramOrVariable if self.owed > 0 => Some(Self {
                owed: self.owed - 1,
                ..free
            }),
            Role::Skipped | Role::ProgramOrVariable => Some(free),
            Role::Program => None,
        };
        [as_value, as_itself].into_iter().flatten()
    }
}

/// Whether the wrapper `name` may be given a command as text, which it splits
/// (`env -S`) or hands to a shell (`flock -c`).
pub(super) fn takes_script(name: &str) -> bool {
    matches!(name, "env" | "flock")
}

/// Whether `word` is a `NAME=value`, which may set a variable rather than run.
/// `env` takes any name, a path included.
fn names_variable(word: &str) -> bool {
    word.split_once('=')
        .is_some_and(|(name, _)| !name.is_empty())
}
