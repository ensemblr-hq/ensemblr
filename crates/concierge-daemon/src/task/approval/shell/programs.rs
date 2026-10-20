//! What `rm` and its kind, `find`, `git clean` and `rsync --delete`
//! touch.

use std::path::{Path, PathBuf};

use super::super::lex::Word;
use super::super::paths::Target;
use super::{DELETERS, Reader, program};

impl Reader {
    /// The paths `rm` and its kind are given.
    pub(super) fn removes(&self, args: &[Word], here: Option<&Path>) -> Vec<Option<Target>> {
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
            .map(|word| self.target(word, here, true))
            .collect()
    }

    pub(super) fn find(
        &self,
        args: &[Word],
        here: Option<&Path>,
    ) -> Vec<(String, Vec<Option<Target>>)> {
        let mut at = 0;
        let mut follows = false;
        while let Some(word) = args.get(at) {
            match word.text.as_str() {
                "-P" => at += 1,
                "-H" | "-L" => {
                    follows = true;
                    at += 1;
                }
                "-D" => at += 2,
                text if text.starts_with("-O") => at += 1,
                _ => break,
            }
        }
        let args = args.get(at..).unwrap_or_default();
        let starts = args.iter().take_while(|word| !is_expression(word)).count();
        let Some((starting_points, expression)) = args.split_at_checked(starts) else {
            return vec![("find".to_owned(), vec![None])];
        };
        follows |= expression.iter().any(|word| word.text == "-follow");
        let mut deleters = Vec::new();
        if expression.iter().any(|word| word.text == "-delete") {
            deleters.push("find -delete".to_owned());
        }
        for (action, command) in expression.iter().zip(expression.iter().skip(1)) {
            let runs = matches!(
                action.text.as_str(),
                "-exec" | "-execdir" | "-ok" | "-okdir"
            );
            let name = program(&command.text);
            if runs
                && !command.dynamic
                && DELETERS.contains(&name)
                && !deleters.iter().any(|d| d == name)
            {
                deleters.push(name.to_owned());
            }
        }
        if deleters.is_empty() {
            return Vec::new();
        }
        let targets: Vec<Option<Target>> = if follows {
            vec![None]
        } else if starting_points.is_empty() {
            vec![here.map(|here| Target::below(here.to_path_buf()))]
        } else {
            starting_points
                .iter()
                .map(|word| {
                    // find never deletes `.` itself, only what is below it.
                    if matches!(word.raw.as_str(), "." | "./") {
                        here.map(|here| Target::below(here.to_path_buf()))
                    } else {
                        self.target(word, here, true)
                    }
                })
                .collect()
        };
        deleters
            .into_iter()
            .map(|deleter| (deleter, targets.clone()))
            .collect()
    }

    pub(super) fn git(
        &self,
        args: &[Word],
        here: Option<&Path>,
    ) -> Vec<(String, Vec<Option<Target>>)> {
        let mut directory = here.map(Path::to_path_buf);
        let mut at = 0;
        while let Some(word) = args.get(at) {
            match word.text.as_str() {
                "-C" => {
                    directory = args
                        .get(at + 1)
                        .and_then(|word| self.path(word, directory.as_deref()));
                    at += 2;
                }
                "-c" | "--git-dir" | "--namespace" | "--config-env" => at += 2,
                "--work-tree" => {
                    directory = None;
                    at += 2;
                }
                text if text.starts_with("--work-tree=") => {
                    directory = None;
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
            return Vec::new();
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

    pub(super) fn rsync(
        &self,
        args: &[Word],
        here: Option<&Path>,
    ) -> Vec<(String, Vec<Option<Target>>)> {
        let deletes = args
            .iter()
            .any(|word| word.text.starts_with("--delete") || word.text == "--del");
        if !deletes {
            return Vec::new();
        }
        // The destination is the last operand. Every operand after the
        // first counts, so an option's argument taken for an operand only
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
        if word.dynamic || word.braces {
            return None;
        }
        let Some(&glob) = word.globs.first() else {
            let path = self.expand(&word.text, &word.raw, base)?;
            return Some(Target {
                path,
                itself,
                follows: word.text.ends_with('/'),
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

    pub(super) fn expand(&self, text: &str, raw: &str, base: Option<&Path>) -> Option<PathBuf> {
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

/// Whether a word of `find` starts its expression.
fn is_expression(word: &Word) -> bool {
    word.text.starts_with('-') || matches!(word.text.as_str(), "(" | ")" | "!" | ",")
}

/// Whether an rsync operand is on another machine: `host:path` or an
/// `rsync://` URL.
fn is_remote(text: &str) -> bool {
    text.split_once(':')
        .is_some_and(|(host, _)| !host.contains('/'))
}
