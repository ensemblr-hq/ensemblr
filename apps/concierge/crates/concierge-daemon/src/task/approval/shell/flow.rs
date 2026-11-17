//! Which commands run for sure, so a `cd` among them can be trusted for
//! the commands after it.
//!
//! A `cd` counts only when it runs whatever happened before it: at the top
//! level, first in its `&&` chain, outside any pipeline, background job,
//! `if`, loop, `case` or function. One later in an `&&` chain counts for
//! the rest of that chain only. Any other makes the directory unknown.

use std::path::Path;

use super::super::lex::{Op, Word};
use super::super::paths;
use super::{Reader, is_assignment};

/// Keywords that can come before a command.
const KEYWORDS: [&str; 13] = [
    "if", "then", "else", "elif", "do", "while", "until", "!", "{", "}", "fi", "done", "esac",
];

/// Keywords that start something other than a command.
const NOT_COMMANDS: [&str; 3] = ["for", "case", "select"];

/// A compound command the reader is inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    /// The body or condition of `if` or a loop, which may not run.
    Conditional,
    /// The arms of a `case`, which may not run. Each pattern ends in a `)`
    /// that closes nothing, unless a subshell opened in the arms is still
    /// open: this counts those.
    Case(usize),
    /// `{ ...; }`, which runs.
    Group,
    /// A function's body, which runs only when the function is called.
    Function,
}

/// Where the reader is among the commands of a script.
#[derive(Debug, Clone, Default)]
pub(super) struct Flow {
    blocks: Vec<Block>,
    /// Whether a command came earlier in the current `&&` chain.
    started: bool,
    /// Whether an operator other than `&&` came earlier in the current
    /// chain: a `||` or a `|`.
    tangled: bool,
    /// The operator after the last command.
    previous: Option<Op>,
    /// What each subshell the reader is in restores when it ends.
    saved: Vec<Saved>,
    /// Set by `function NAME` or `NAME()`: the next `{` starts a function's
    /// body.
    pub(super) function_next: bool,
}

#[derive(Debug, Clone, Default)]
struct Saved {
    cwd: Option<std::path::PathBuf>,
    unsure: bool,
    tangled: bool,
}

/// Whether a word, as written, is a keyword where a command starts.
pub(super) fn is_keyword(raw: &str) -> bool {
    KEYWORDS.contains(&raw) || NOT_COMMANDS.contains(&raw) || matches!(raw, "time" | "function")
}

impl Flow {
    /// Whether the command about to run reads a pipe.
    pub(super) fn after_pipe(&self) -> bool {
        self.previous == Some(Op::Pipe)
    }

    /// Steps over the keywords and assignments `words` start with, keeping
    /// track of the compound commands they open and close. Gives where the
    /// command starts, or `None` when the words aren't a command, as with
    /// `for f in *`.
    pub(super) fn enter(&mut self, words: &[Word]) -> Option<usize> {
        let mut start = 0;
        while let Some(word) = words.get(start) {
            match word.raw.as_str() {
                "if" | "while" | "until" => self.blocks.push(Block::Conditional),
                "then" | "else" | "elif" | "do" | "!" => {}
                "fi" | "done" | "esac" => self.close(Block::Conditional),
                "{" => {
                    let function = std::mem::take(&mut self.function_next);
                    let block = if function {
                        Block::Function
                    } else {
                        Block::Group
                    };
                    self.blocks.push(block);
                }
                "}" => self.close(Block::Group),
                "for" | "select" => {
                    self.blocks.push(Block::Conditional);
                    return None;
                }
                "case" => {
                    self.blocks.push(Block::Case(0));
                    return None;
                }
                "function" => {
                    // `function NAME`: the name isn't a command.
                    self.function_next = true;
                    start += 1;
                }
                raw if is_assignment(raw) => {}
                _ => {
                    self.function_next = false;
                    return Some(start);
                }
            }
            start += 1;
        }
        None
    }

    /// Ends the innermost block of `kind`'s sort: a conditional, or a group
    /// or function body.
    fn close(&mut self, kind: Block) {
        let conditional = |block: &Block| matches!(block, Block::Conditional | Block::Case(_));
        let closes = |block: &Block| match kind {
            Block::Conditional | Block::Case(_) => conditional(block),
            Block::Group | Block::Function => !conditional(block),
        };
        if let Some(at) = self.blocks.iter().rposition(closes) {
            self.blocks.truncate(at);
        }
    }

    /// Whether the command about to run may not run, or not in this shell.
    fn uncertain(&self) -> bool {
        self.tangled
            || self
                .blocks
                .iter()
                .any(|block| !matches!(block, Block::Group))
    }
}

impl Reader {
    /// After a command, or after nothing, ended by `op`.
    pub(super) fn ended(&mut self, op: Op, command: bool) {
        if op != Op::And && std::mem::take(&mut self.unsure) {
            self.cwd = None;
        }
        let flow = &mut self.flow;
        match op {
            Op::Seq | Op::Background => {
                flow.started = false;
                flow.tangled = false;
            }
            Op::And => flow.started |= command,
            Op::Or | Op::Pipe => {
                flow.started = true;
                flow.tangled = true;
            }
            Op::Open => {
                if let Some(Block::Case(subshells)) = flow.blocks.last_mut() {
                    *subshells += 1;
                }
                flow.saved.push(Saved {
                    cwd: self.cwd.clone(),
                    unsure: self.unsure,
                    tangled: flow.tangled,
                });
                flow.started = false;
            }
            // A `case` pattern's `)`.
            Op::Close if flow.blocks.last() == Some(&Block::Case(0)) => {}
            Op::Close => {
                if let Some(Block::Case(subshells)) = flow.blocks.last_mut() {
                    *subshells = subshells.saturating_sub(1);
                }
                if let Some(saved) = flow.saved.pop() {
                    self.cwd = saved.cwd;
                    self.unsure = saved.unsure;
                    flow.tangled = saved.tangled;
                    flow.started = true;
                }
            }
        }
        self.flow.previous = Some(op);
    }

    /// `cd` or `pushd` with `args`, ended by `op`.
    pub(super) fn cd(&mut self, args: &[Word], op: Op) {
        let sure = !self.flow.uncertain() && !matches!(op, Op::Pipe | Op::Background);
        // A link made earlier in the line isn't there yet, so a folder
        // below it can't be judged.
        if !sure || self.touched {
            self.cwd = None;
            return;
        }
        let target = args
            .iter()
            .find(|word| !matches!(word.text.as_str(), "-L" | "-P" | "-e" | "-@" | "--"));
        // `cd -P` (and `-e`, which implies it) resolves links before `..`.
        let physical = self.physical
            || args
                .iter()
                .any(|word| matches!(word.text.as_str(), "-P" | "-e"));
        let next = target
            .filter(|word| word.text != "-" && !word.text.starts_with('+'))
            .and_then(|word| self.path(word, self.cwd.as_deref()))
            .and_then(|path| {
                if physical {
                    std::fs::canonicalize(path).ok()
                } else {
                    Some(paths::lexical(&path))
                }
            });
        if self.flow.started {
            // It ran only if the commands before it in the chain succeeded:
            // the rest of the chain is there, what comes after may not be.
            self.cwd = if op == Op::And { next } else { None };
            self.unsure = true;
            return;
        }
        let exists = next.as_deref().is_some_and(Path::is_dir);
        if !exists && op == Op::And {
            self.unsure = true;
        }
        self.cwd = if exists || op == Op::And { next } else { None };
    }
}
