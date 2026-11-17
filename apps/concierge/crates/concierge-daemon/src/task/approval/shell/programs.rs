//! What `rm` and its kind, `git clean` and `rsync --delete` touch, and
//! how a word becomes a path.

use std::path::{Path, PathBuf};

use super::super::lex::Word;
use super::super::paths::Target;
use super::{Call, Found, Reader, joined};

impl Reader {
    /// The paths `rm` and its kind are given. `follows` says whether the
    /// program follows a symlink to what it leads to, as `shred` does.
    pub(super) fn removes(
        &self,
        args: &[Word],
        here: Option<&Path>,
        follows: bool,
    ) -> Vec<Option<Target>> {
        let mut options_ended = false;
        args.iter()
            .filter(|word| {
                if options_ended {
                    return true;
                }
                if word.text == "--" {
                    options_ended = true;
                    return false;
                }
                !(word.text.starts_with('-') && word.text.len() > 1)
            })
            .flat_map(|word| {
                brace_words(word).map_or_else(
                    || vec![None],
                    |words| {
                        words
                            .iter()
                            .map(|word| self.target(word, here, true))
                            .collect()
                    },
                )
            })
            .map(|target| {
                target.map(|target| Target {
                    follows: target.follows || follows,
                    ..target
                })
            })
            .collect()
    }

    pub(super) fn git(&mut self, args: &[Word], call: &Call<'_>) -> Found {
        let mut directory = call.here.map(Path::to_path_buf);
        // `GIT_DIR`, `GIT_WORK_TREE` and their options move the work tree
        // `git clean` cleans somewhere this reader can't tell.
        let mut moved = call.git_env;
        let mut at = 0;
        while let Some(word) = args.get(at) {
            match word.text.as_str() {
                "-C" => {
                    directory = args
                        .get(at + 1)
                        .and_then(|word| self.path(word, directory.as_deref()));
                    at += 2;
                }
                "-c" | "--config-env" => {
                    moved |= args.get(at + 1).is_some_and(|value| {
                        value.text.to_ascii_lowercase().starts_with("core.worktree")
                    });
                    at += 2;
                }
                "--git-dir" | "--work-tree" => {
                    moved = true;
                    at += 2;
                }
                "--namespace" => at += 2,
                text if text.starts_with("--work-tree=") || text.starts_with("--git-dir=") => {
                    moved = true;
                    at += 1;
                }
                text if text.starts_with('-') => at += 1,
                _ => break,
            }
        }
        let Some((subcommand, rest)) = args.get(at..).and_then(<[Word]>::split_first) else {
            return Vec::new();
        };
        if subcommand.text != "clean" {
            self.git_runs(&subcommand.text, rest);
            return Vec::new();
        }
        if moved {
            directory = None;
        }
        let mut targets = vec![directory.clone().map(Target::below)];
        let mut options_ended = false;
        let mut rest = rest.iter();
        while let Some(word) = rest.next() {
            let text = word.text.as_str();
            if !options_ended {
                match text {
                    "--" => {
                        options_ended = true;
                        continue;
                    }
                    "-e" | "--exclude" => {
                        rest.next();
                        continue;
                    }
                    _ if text.starts_with('-') => continue,
                    _ => {}
                }
            }
            // A pathspec with magic, such as `:/`, may reach anywhere.
            let target = if text.starts_with(':') {
                None
            } else {
                self.target(word, directory.as_deref(), true)
            };
            targets.push(target);
        }
        vec![("git clean".to_owned(), targets)]
    }

    /// The commands a git subcommand runs: `submodule foreach`,
    /// `rebase --exec` and `bisect run`. They run in each submodule or at
    /// the top of the work tree, so where is unknown.
    fn git_runs(&mut self, subcommand: &str, args: &[Word]) {
        let mut scripts = Vec::new();
        match subcommand {
            "submodule" => {
                let mut words = args.iter().skip_while(|word| word.text.starts_with('-'));
                if words.next().is_some_and(|word| word.text == "foreach") {
                    let command: Vec<Word> = words
                        .skip_while(|word| word.text.starts_with('-'))
                        .cloned()
                        .collect();
                    scripts.push(joined(&command, |word| &word.text));
                }
            }
            "rebase" => {
                let mut words = args.iter();
                while let Some(word) = words.next() {
                    if matches!(word.text.as_str(), "-x" | "--exec") {
                        scripts.extend(words.next().map(|script| script.text.clone()));
                    } else if let Some(script) = word.text.strip_prefix("--exec=") {
                        scripts.push(script.to_owned());
                    }
                }
            }
            "bisect" => {
                if let Some((run, command)) = args.split_first()
                    && run.text == "run"
                {
                    scripts.push(joined(command, |word| &word.raw));
                }
            }
            _ => {}
        }
        let cwd = self.cwd.take();
        for script in scripts {
            self.nested(&script);
        }
        self.cwd = cwd;
    }

    pub(super) fn rsync(&self, args: &[Word], here: Option<&Path>) -> Found {
        let deletes = args
            .iter()
            .any(|word| word.text.starts_with("--delete") || word.text == "--del");
        if !deletes {
            return Vec::new();
        }
        // The destination is the last operand. Every operand after the
        // first counts, so an option's value taken for an operand only
        // adds a path to check.
        let operands: Vec<&Word> = args
            .iter()
            .filter(|word| !word.text.starts_with('-'))
            .collect();
        let targets = match operands.split_first() {
            Some((_, rest)) if !rest.is_empty() => rest
                .iter()
                .map(|word| {
                    if is_remote(&word.text) {
                        None
                    } else {
                        self.target(word, here, false)
                    }
                })
                .collect(),
            _ => vec![None],
        };
        vec![("rsync --delete".to_owned(), targets)]
    }

    /// What deleting `word` touches, read from `base`. `itself` says
    /// whether the path itself goes, or only what is below it.
    pub(super) fn target(&self, word: &Word, base: Option<&Path>, itself: bool) -> Option<Target> {
        if word.dynamic || word.braces || self.touched {
            return None;
        }
        let Some(&glob) = word.globs.first() else {
            let path = self.expand(&word.text, &word.raw, base)?;
            let text = word.text.as_str();
            // A trailing slash or `.` goes through a symlink at the end.
            let follows = text.ends_with('/') || text == "." || text.ends_with("/.");
            return Some(Target {
                path,
                itself,
                follows,
            });
        };
        // A glob reaches only below the directory before it, as long as it
        // is in the last component: one further in could match a symlink
        // that leads anywhere.
        let (prefix, pattern) = word.text.split_at_checked(glob)?;
        if pattern.contains('/') {
            return None;
        }
        let directory = match prefix.rfind('/') {
            Some(slash) => prefix.get(..=slash)?,
            None => "",
        };
        let path = if directory.is_empty() {
            base?.to_path_buf()
        } else {
            self.expand(directory, &word.raw, base)?
        };
        Some(Target::below(path))
    }

    /// The path `word` names, read from `base`, if it is known.
    pub(super) fn path(&self, word: &Word, base: Option<&Path>) -> Option<PathBuf> {
        if word.dynamic || word.braces || !word.globs.is_empty() {
            return None;
        }
        self.expand(&word.text, &word.raw, base)
    }

    fn expand(&self, text: &str, raw: &str, base: Option<&Path>) -> Option<PathBuf> {
        if raw.starts_with('~') {
            let home = self.home.as_deref()?;
            return if text == "~" {
                Some(home.to_path_buf())
            } else {
                text.strip_prefix("~/").map(|rest| home.join(rest))
            };
        }
        if text.is_empty() {
            return None;
        }
        let path = Path::new(text);
        if path.is_absolute() {
            Some(path.to_path_buf())
        } else {
            base.map(|base| base.join(path))
        }
    }
}

/// The words a path argument with a plain brace list, such as
/// `.work/{a,b}`, expands into; the word itself when it has none. `None`
/// for anything fancier, which stays unknown.
fn brace_words(word: &Word) -> Option<Vec<Word>> {
    if !word.braces {
        return Some(vec![word.clone()]);
    }
    if word.dynamic || !word.globs.is_empty() {
        return None;
    }
    let (prefix, rest) = word.text.split_once('{')?;
    let (inside, suffix) = rest.split_once('}')?;
    let plain = inside.contains(',')
        && !inside.contains("..")
        && !prefix.contains('}')
        && !suffix.contains(['{', '}']);
    if !plain {
        return None;
    }
    let words = inside
        .split(',')
        .map(|piece| {
            let text = format!("{prefix}{piece}{suffix}");
            Word {
                raw: text.clone(),
                text,
                span: word.span.clone(),
                ..Word::default()
            }
        })
        .collect();
    Some(words)
}

/// Whether an rsync operand is on another machine: `host:path` or an
/// `rsync://` URL.
fn is_remote(text: &str) -> bool {
    text.split_once(':')
        .is_some_and(|(host, _)| !host.contains('/'))
}
