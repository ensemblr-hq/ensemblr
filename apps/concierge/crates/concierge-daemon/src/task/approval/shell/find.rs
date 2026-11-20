//! What `find` deletes: with `-delete`, and through the commands its
//! `-exec` family runs, read like any other command with `{}` standing for
//! what `find` finds.

use std::path::Path;

use super::super::lex::{Op, Word};
use super::super::paths::Target;
use super::{Call, Found, Input, Reader};

/// The actions that run a command on what `find` finds.
const EXECS: [&str; 4] = ["-exec", "-execdir", "-ok", "-okdir"];

impl Reader {
    pub(super) fn find(&mut self, args: &[Word], call: &Call<'_>) -> Found {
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
                "--" => {
                    at += 1;
                    break;
                }
                text if text.starts_with("-O") => at += 1,
                _ => break,
            }
        }
        let args = args.get(at..).unwrap_or_default();
        let starts = args.iter().take_while(|word| !is_expression(word)).count();
        let Some((points, expression)) = args.split_at_checked(starts) else {
            return vec![("find".to_owned(), vec![None])];
        };
        follows |= expression.iter().any(|word| word.text == "-follow");
        let mut deletes = false;
        let mut words = expression.iter();
        while let Some(word) = words.next() {
            let action = word.text.as_str();
            if action == "-delete" {
                deletes = true;
            } else if EXECS.contains(&action) {
                let mut command = Vec::new();
                let mut after_braces = false;
                for next in words.by_ref() {
                    if next.text == ";" || (next.text == "+" && after_braces) {
                        break;
                    }
                    after_braces = next.text == "{}";
                    command.push(next.clone());
                }
                let in_directory = action.ends_with("dir");
                self.exec(&command, &found_words(points, follows), in_directory, call);
            }
        }
        if !deletes {
            return Vec::new();
        }
        let targets = if follows {
            vec![None]
        } else if points.is_empty() {
            vec![call.here.map(|here| Target::below(here.to_path_buf()))]
        } else {
            points
                .iter()
                .map(|word| {
                    // find never deletes `.` itself, only what is below it.
                    if is_dot(word) {
                        call.here.map(|here| Target::below(here.to_path_buf()))
                    } else {
                        self.target(word, call.here, true)
                    }
                })
                .collect()
        };
        vec![("find -delete".to_owned(), targets)]
    }

    /// Reads the command an `-exec` action runs, with `{}` replaced by
    /// `found`. Under `-execdir` it runs in each found file's directory,
    /// so its other paths are unknown.
    fn exec(&mut self, command: &[Word], found: &[Word], in_directory: bool, call: &Call<'_>) {
        let Some((program, args)) = command.split_first() else {
            return;
        };
        if self.depth >= super::MAX_DEPTH {
            self.unreadable(call.src);
            return;
        }
        let mut words = vec![program.clone()];
        for word in args {
            if word.text == "{}" {
                words.extend_from_slice(found);
            } else if word.text.contains("{}") || (in_directory && !word.text.starts_with('-')) {
                words.push(unknown(word));
            } else {
                words.push(word.clone());
            }
        }
        let template = Call {
            src: call.src,
            trigger: call.trigger.clone(),
            op: Op::Seq,
            input: &Input::Terminal,
            here: None,
            from_input: false,
            git_env: false,
        };
        let mut child = self.child();
        child.run_words(words, call.here.map(Path::to_path_buf), &template);
        for delete in &mut child.found {
            if call.from_input {
                delete.targets.push(None);
            }
        }
        self.found.append(&mut child.found);
    }
}

/// What `{}` stands for: the start points, or what is below `.`, which
/// `find` never gives itself. Unknown when `find` follows symlinks.
fn found_words(points: &[Word], follows: bool) -> Vec<Word> {
    let below_here = || Word {
        text: "./*".to_owned(),
        raw: "./*".to_owned(),
        globs: vec![2],
        ..Word::default()
    };
    if follows {
        return vec![Word {
            text: "{}".to_owned(),
            raw: "{}".to_owned(),
            dynamic: true,
            ..Word::default()
        }];
    }
    if points.is_empty() {
        return vec![below_here()];
    }
    points
        .iter()
        .map(|point| {
            if is_dot(point) {
                below_here()
            } else {
                point.clone()
            }
        })
        .collect()
}

fn unknown(word: &Word) -> Word {
    Word {
        dynamic: true,
        ..word.clone()
    }
}

fn is_dot(word: &Word) -> bool {
    matches!(word.raw.as_str(), "." | "./")
}

/// Whether a word of `find` starts its expression.
fn is_expression(word: &Word) -> bool {
    word.text.starts_with('-') || matches!(word.text.as_str(), "(" | ")" | "!" | ",")
}
