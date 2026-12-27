//! Reading a shell command for the deletes it runs.
//!
//! A deleting program counts where the shell runs it: the first word of a
//! simple command, after `VAR=value` assignments, keywords such as `then`
//! or `do`, and prefixes such as `sudo`, `env` or `xargs`. The scripts a
//! command runs count too: command substitutions, the string given to
//! `sh -c`, `su -c` or `eval`, and what a shell reads from a here-document.
//! A program this reader doesn't know may run its arguments, so a bare
//! deleting word among them counts, with paths unknown. A word such as `rm`
//! in a string, a path, or the arguments of a program known not to run them
//! (`echo`, `grep`, `ssh` and the like) doesn't count.
//!
//! Whenever the reader can't tell, a delete counts and its paths are
//! unknown, so the Task asks. A prefix's option it doesn't know is read both
//! with and without the word after it as its value, and `env -S` always asks
//! (ADR 0277).

mod find;
mod flow;
mod prefixes;
mod programs;
mod scripts;

use std::path::{Path, PathBuf};

use super::lex::{self, Op, Redirect, Token, Word};
use super::paths::Target;
use flow::Flow;

/// Programs that delete what they're given for good.
const DELETERS: [&str; 6] = ["rm", "rmdir", "unlink", "shred", "srm", "wipe"];

/// A package's program that deletes what it's given, like `rm`. It counts
/// where a command starts, as in `npx rimraf dist`, but not as a bare word
/// among another program's arguments: `npm i rimraf` installs it.
const RIMRAF: &str = "rimraf";

/// Deleters that follow a symlink to what it leads to.
const FOLLOWING_DELETERS: [&str; 3] = ["shred", "srm", "wipe"];

/// Programs that can put a link, or an entry that holds one, at a path, so
/// a path below it isn't what it is when the line is sorted.
const LINK_MAKERS: [&str; 7] = ["ln", "cp", "mv", "rsync", "tar", "unzip", "install"];

/// Shells, which run a script given with `-c` or read on their input.
const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "dash", "ksh", "fish"];

/// The deleter named for a script the reader couldn't read, or one nested
/// too deep: it counts as a delete of something unknown, so it asks. It
/// is never allowed for the rest of a Task: that would let every later
/// script the reader can't read go ahead.
pub(super) const UNREADABLE: &str = "sh";

/// How deep scripts inside scripts are read.
const MAX_DEPTH: usize = 8;

/// How many ways one simple command is read, for the prefixes' options that
/// may or may not take the next word: past it, the command asks.
const MAX_READINGS: usize = 64;

/// How many characters of a command a prompt quotes.
const TRIGGER_CHARS: usize = 200;

/// One delete a command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Delete {
    /// What deletes: `rm`, `find -delete`, `git clean` or `rsync --delete`.
    pub(super) deleter: String,
    /// The simple command that deletes, as written, cut to a length a
    /// prompt can quote.
    pub(super) trigger: String,
    /// What it touches; `None` for a path that isn't known until it runs.
    pub(super) targets: Vec<Option<Target>>,
}

/// What a program deletes: each deleter with what it touches.
type Found = Vec<(String, Vec<Option<Target>>)>;

/// The deletes `script` runs, with relative paths read from
/// `working_directory` and `~` from `home`.
pub(super) fn deletes(
    script: &str,
    working_directory: Option<&Path>,
    home: Option<&Path>,
) -> Vec<Delete> {
    let mut reader = Reader {
        cwd: working_directory.map(Path::to_path_buf),
        home: home.map(Path::to_path_buf),
        ..Reader::default()
    };
    reader.read(script);
    reader.found
}

/// Where a command's input comes from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Input {
    /// Nothing the command line says: the terminal, if anything.
    #[default]
    Terminal,
    /// A here-document or here-string, which a shell reads as its script.
    Script(String),
    /// A file or a pipe, which this reader can't see.
    Unknown,
}

/// One simple command as the reader collects it.
#[derive(Default)]
struct Simple {
    words: Vec<Word>,
    /// Where its last word ends.
    end: usize,
    input: Input,
    /// Set after a redirection: the next word is what it redirects to.
    target: Option<Redirect>,
}

/// A simple command, read as far as its program.
struct Call<'a> {
    /// The script it is in.
    src: &'a str,
    trigger: String,
    /// The operator after it.
    op: Op,
    input: &'a Input,
    /// Where it runs, if known.
    here: Option<&'a Path>,
    /// Whether it takes more arguments from its input, as after `xargs`.
    from_input: bool,
    /// Whether `GIT_DIR` or `GIT_WORK_TREE` is set for it.
    git_env: bool,
}

#[derive(Default)]
struct Reader {
    /// Where the next command runs, if known.
    cwd: Option<PathBuf>,
    home: Option<PathBuf>,
    /// Set after a `cd` whose directory the commands after the current
    /// `&&` chain may not be in: the chain's end makes it unknown.
    unsure: bool,
    /// Set by `set -P` or `set -o physical`: every `cd` resolves links.
    physical: bool,
    /// Set once a [`LINK_MAKERS`] program has run earlier in the script: a
    /// link it made isn't there yet when the line is sorted, so later paths
    /// can't be judged.
    touched: bool,
    flow: Flow,
    depth: usize,
    found: Vec<Delete>,
    /// The scripts whose every deleting word already counted: a shell
    /// reading a pipe counts them once per script, not once per shell.
    words_counted: Vec<String>,
}

impl Reader {
    /// A reader for a script `self` runs in a subshell.
    fn child(&self) -> Self {
        Self {
            cwd: self.cwd.clone(),
            home: self.home.clone(),
            physical: self.physical,
            touched: self.touched,
            depth: self.depth + 1,
            ..Self::default()
        }
    }

    fn read(&mut self, script: &str) {
        let Some(tokens) = lex::lex(script) else {
            self.unreadable(script);
            return;
        };
        let mut simple = Simple::default();
        // Inside `NAME(...)` or `a=(...)`: words, not commands.
        let mut literal = 0_usize;
        for token in tokens {
            if literal > 0 {
                match token {
                    Token::Op(Op::Open) => literal += 1,
                    Token::Op(Op::Close) => literal -= 1,
                    Token::Word(word) => self.substitutions(&word),
                    _ => {}
                }
                continue;
            }
            match token {
                Token::Word(word) => {
                    self.substitutions(&word);
                    simple.end = word.span.end;
                    match simple.target.take() {
                        Some(Redirect::HereString) => simple.input = Input::Script(word.text),
                        Some(Redirect::Input) => simple.input = Input::Unknown,
                        Some(Redirect::HereDoc | Redirect::Output) => {}
                        None => simple.words.push(word),
                    }
                }
                Token::Redirect(kind) => simple.target = Some(kind),
                Token::Body { text, expands } => {
                    if expands {
                        for inner in lex::substitutions(&text) {
                            self.nested(&inner);
                        }
                    }
                    simple.input = Input::Script(text);
                }
                Token::Op(Op::Open) if opens_literal(&simple.words).is_some() => {
                    self.flow.function_next |= opens_literal(&simple.words) == Some(true);
                    simple = Simple::default();
                    literal = 1;
                }
                Token::Op(op) => self.command(script, std::mem::take(&mut simple), op),
            }
        }
        self.command(script, simple, Op::Seq);
    }

    /// Reads the scripts a word runs, each in its own subshell.
    fn substitutions(&mut self, word: &Word) {
        for inner in &word.scripts {
            self.nested(inner);
        }
    }

    /// Reads `script` as a subshell of this shell: where it changes
    /// directory stays in it.
    fn nested(&mut self, script: &str) {
        self.nested_in(script, self.cwd.clone());
    }

    /// Reads `script` as a subshell that starts in `cwd`, `None` when where
    /// isn't known.
    fn nested_in(&mut self, script: &str, cwd: Option<PathBuf>) {
        if self.depth >= MAX_DEPTH {
            self.unreadable(script);
            return;
        }
        let mut inner = Self {
            cwd,
            ..self.child()
        };
        inner.read(script);
        self.found.append(&mut inner.found);
    }

    /// `eval` runs its script in this shell, so a `cd` in it lasts.
    fn eval(&mut self, script: &str) {
        if self.depth >= MAX_DEPTH {
            self.unreadable(script);
            return;
        }
        self.depth += 1;
        self.read(script);
        self.depth -= 1;
    }

    fn unreadable(&mut self, script: &str) {
        self.found.push(Delete {
            deleter: UNREADABLE.to_owned(),
            trigger: cut(script.trim()),
            targets: vec![None],
        });
    }

    /// One simple command, ended by `op`.
    fn command(&mut self, src: &str, simple: Simple, op: Op) {
        if !simple.words.is_empty() {
            let mut input = simple.input;
            if self.flow.after_pipe() && input == Input::Terminal {
                input = Input::Unknown;
            }
            self.run(src, &simple.words, simple.end, op, &input);
        }
        self.ended(op, !simple.words.is_empty());
    }

    /// Reads the simple command `words` of the script `src`, whose last word
    /// ends at `end`, followed by `op` and given `input`.
    fn run(&mut self, src: &str, words: &[Word], end: usize, op: Op, input: &Input) {
        let Some(start) = self.flow.enter(words) else {
            return;
        };
        let (assignments, words) = words.split_at_checked(start).unwrap_or((&[], words));
        let Some(first) = words.first() else {
            return;
        };
        let written = src.get(first.span.start..end.max(first.span.end));
        let template = Call {
            src,
            trigger: cut(written.unwrap_or(src).trim()),
            op,
            input,
            here: None,
            from_input: false,
            git_env: assignments.iter().any(sets_git_location),
        };
        let here = self.cwd.clone();
        self.run_words(words.to_vec(), here.as_deref(), &template);
    }

    /// Reads the command `words`, past its prefixes, as run in `here`, in
    /// every way its prefixes' options can be read. `template` gives the rest
    /// of what is known of the call. Only the first way, the likeliest, moves
    /// this shell.
    fn run_words(&mut self, words: Vec<Word>, here: Option<&Path>, template: &Call<'_>) {
        let mut readings = self.run_reading(words.clone(), here, template, MAX_READINGS - 1);
        readings.insert(0, words);
        let mut at = 1;
        while let Some(words) = readings.get(at).cloned() {
            let room = MAX_READINGS.saturating_sub(readings.len());
            let mut child = self.child();
            for other in child.run_reading(words, here, template, room) {
                if !readings.iter().any(|known| same_words(known, &other)) {
                    readings.push(other);
                }
            }
            self.touched |= child.touched;
            self.found.append(&mut child.found);
            at += 1;
        }
    }

    /// Reads the command `words` one way: the scripts its prefixes run, then
    /// its program. `here` and `template` are as for [`Reader::run_words`].
    /// Returns the other ways its words can be read, at most `room`: with
    /// more, the command can't be read.
    fn run_reading(
        &mut self,
        mut words: Vec<Word>,
        here: Option<&Path>,
        template: &Call<'_>,
        room: usize,
    ) -> Vec<Vec<Word>> {
        let mut here = here.map(Path::to_path_buf);
        let prefixed = prefixes::skip(&mut words, &mut here, room);
        if prefixed.unread {
            self.unreadable(&template.trigger);
            return prefixed.others;
        }
        for script in &prefixed.scripts {
            let unsure = script.dynamic || prefixed.from_input;
            self.nested_judged(&script.text, unsure, here.as_deref());
        }
        if let Some(at) = prefixed.at {
            let prefix = words.get(..at).unwrap_or_default();
            let call = Call {
                src: template.src,
                trigger: template.trigger.clone(),
                op: template.op,
                input: template.input,
                here: here.as_deref(),
                from_input: prefixed.from_input,
                git_env: template.git_env || prefix.iter().any(sets_git_location),
            };
            self.dispatch(words.get(at..).unwrap_or_default(), &call);
        }
        prefixed.others
    }

    /// Reads what the program `words` start with does.
    fn dispatch(&mut self, words: &[Word], call: &Call<'_>) {
        let Some((program_word, args)) = words.split_first() else {
            return;
        };
        if program_word.dynamic {
            // A program not known until the shell runs it, as with `$SUDO`.
            self.push(bare_deleters(args), call);
            self.touched = true;
            return;
        }
        let name = program(&program_word.text);
        let found = self.read_program(name, args, call);
        self.touched |= LINK_MAKERS.contains(&name);
        if let Some(found) = found {
            self.push(found, call);
        }
    }

    /// What the program `name` deletes, or `None` when it was read in full.
    fn read_program(&mut self, name: &str, args: &[Word], call: &Call<'_>) -> Option<Found> {
        let found = match name {
            "set" => {
                self.physical |= sets_physical(args);
                return None;
            }
            "cd" | "pushd" => {
                self.cd(args, call.op);
                return None;
            }
            "popd" => {
                self.cwd = None;
                return None;
            }
            "eval" => {
                self.eval(&joined(args, |word| &word.text));
                return None;
            }
            name if SHELLS.contains(&name) => {
                self.shell(args, call);
                return None;
            }
            "find" => self.find(args, call),
            "git" => self.git(args, call),
            "rsync" => self.rsync(args, call.here),
            name if DELETERS.contains(&name) || name == RIMRAF => {
                let follows = FOLLOWING_DELETERS.contains(&name);
                vec![(name.to_owned(), self.removes(args, call.here, follows))]
            }
            name if prefixes::EXEMPT.contains(&name) => return None,
            name => {
                let scripts = scripts::scripts_of(name, args);
                if scripts.is_empty() {
                    bare_deleters(args)
                } else {
                    for script in scripts {
                        let unsure = script.dynamic || call.from_input;
                        self.nested_judged(&script.text, unsure, call.here);
                    }
                    return None;
                }
            }
        };
        Some(found)
    }

    fn push(&mut self, found: Found, call: &Call<'_>) {
        for (deleter, mut targets) in found {
            if call.from_input {
                targets.push(None);
            }
            self.found.push(Delete {
                deleter,
                trigger: call.trigger.clone(),
                targets,
            });
        }
    }

    /// A shell: its `-c` script, or the script it reads on its input.
    fn shell(&mut self, args: &[Word], call: &Call<'_>) {
        match scripts::shell_script(args) {
            scripts::ShellScript::Command(script) => {
                let unsure = script.dynamic || call.from_input;
                self.nested_judged(&script.text, unsure, call.here);
            }
            scripts::ShellScript::Input => match call.input {
                Input::Script(script) => {
                    self.nested_judged(script, call.from_input, call.here);
                }
                Input::Unknown => self.any_word(call),
                Input::Terminal => {}
            },
            scripts::ShellScript::File => {}
        }
    }

    /// Reads `script` as a subshell that runs in `here`, where the program
    /// given it runs. When `unsure`, it holds something the outer shell fills
    /// in, such as `{}` from `find` or `xargs`, so every delete in it also
    /// touches something unknown.
    fn nested_judged(&mut self, script: &str, unsure: bool, here: Option<&Path>) {
        let before = self.found.len();
        self.nested_in(script, here.map(Path::to_path_buf));
        if unsure {
            for delete in self.found.iter_mut().skip(before) {
                delete.targets.push(None);
            }
        }
    }

    /// A shell reads a script this reader can't see: any deleting word in
    /// the whole command, quoted or not, counts.
    fn any_word(&mut self, call: &Call<'_>) {
        if self.words_counted.iter().any(|script| script == call.src) {
            return;
        }
        self.words_counted.push(call.src.to_owned());
        let mut found: Found = Vec::new();
        let words = call.src.split(|character: char| {
            character.is_whitespace() || ";|&()<>`{},".contains(character)
        });
        for word in words {
            let word: String = word
                .chars()
                .filter(|character| !matches!(character, '\\' | '\'' | '"'))
                .collect();
            let name = program(&word);
            if DELETERS.contains(&name) && !found.iter().any(|(deleter, _)| deleter == name) {
                found.push((name.to_owned(), vec![None]));
            }
        }
        self.push(found, call);
    }
}

/// Whether `left` and `right`, both taken from one command, hold the same
/// words.
fn same_words(left: &[Word], right: &[Word]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| left.span == right.span && left.text == right.text)
}

/// Whether a `(` after `words` opens words rather than a subshell:
/// `Some(true)` for a function's `NAME()`, `Some(false)` for an array's
/// `a=(`.
fn opens_literal(words: &[Word]) -> Option<bool> {
    match words {
        [.., last] if last.raw.ends_with('=') => Some(false),
        [name] if !flow::is_keyword(&name.raw) => Some(true),
        [keyword, _] if keyword.raw == "function" => Some(true),
        _ => None,
    }
}

/// For a program this reader doesn't know: the bare deleting words among
/// its arguments, which it may run, with what they touch unknown.
fn bare_deleters(args: &[Word]) -> Found {
    let mut found: Found = Vec::new();
    for word in args.iter().filter(|word| word.bare()) {
        let name = program(&word.text);
        if DELETERS.contains(&name) && !found.iter().any(|(deleter, _)| deleter == name) {
            found.push((name.to_owned(), vec![None]));
        }
    }
    found
}

/// Whether `set` with `args` makes `cd` resolve links: `-P` among its flags,
/// or `-o physical`.
fn sets_physical(args: &[Word]) -> bool {
    args.iter().enumerate().any(|(at, word)| {
        let text = word.text.as_str();
        (text.starts_with('-') && !text.starts_with("--") && text.contains('P'))
            || (text == "physical" && at > 0 && args.get(at - 1).is_some_and(|w| w.text == "-o"))
    })
}

/// Whether a word sets where git finds its repository or work tree.
fn sets_git_location(word: &Word) -> bool {
    word.raw.starts_with("GIT_DIR=") || word.raw.starts_with("GIT_WORK_TREE=")
}

/// `words` joined with spaces, each as `part` gives it.
fn joined(words: &[Word], part: impl Fn(&Word) -> &str) -> String {
    words.iter().map(part).collect::<Vec<_>>().join(" ")
}

/// Whether a word, as written, is a `NAME=value` assignment.
fn is_assignment(raw: &str) -> bool {
    raw.split_once('=')
        .is_some_and(|(name, _)| is_name(name.strip_suffix('+').unwrap_or(name)))
}

/// Whether `name` can name a variable.
fn is_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// The program a word names, without its directory.
fn program(text: &str) -> &str {
    text.rsplit('/').next().unwrap_or(text)
}

/// `text` cut to what a prompt quotes.
fn cut(text: &str) -> String {
    let mut characters = text.chars();
    let mut quoted: String = characters.by_ref().take(TRIGGER_CHARS).collect();
    if characters.next().is_some() {
        quoted.push('…');
    }
    quoted
}
