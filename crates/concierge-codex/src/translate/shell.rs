//! The command inside the login shell Codex wraps every command in.
//!
//! Codex reports a command as it runs it, `/bin/zsh -lc 'rm -rf build'`.
//! The daemon reads a `Bash` call's command for the deletes it runs, so it
//! gets the script the shell runs, `rm -rf build`, as Claude Code's `Bash`
//! tool would have it.

use std::str::Chars;

/// The shells Codex wraps commands in.
const SHELLS: [&str; 4] = ["zsh", "bash", "sh", "dash"];

/// The flags that hand a shell its script.
const SCRIPT_FLAGS: [&str; 3] = [" -lc ", " -l -c ", " -c "];

/// The script of `command` when it is `<shell> -lc <one word>`, unquoted;
/// `command` unchanged otherwise.
pub(super) fn script(command: &str) -> String {
    SCRIPT_FLAGS
        .iter()
        .find_map(|flag| {
            let (program, rest) = command.split_once(flag)?;
            let name = program.rsplit('/').next()?;
            (SHELLS.contains(&name) && !program.contains(char::is_whitespace))
                .then(|| one_word(rest))
                .flatten()
        })
        .unwrap_or_else(|| command.to_owned())
}

/// `text` as the shell reads one word: quotes removed and escapes undone.
/// `None` when it is more than one word or a quote never closes.
fn one_word(text: &str) -> Option<String> {
    let mut word = String::new();
    let mut chars = text.trim().chars();
    while let Some(character) = chars.next() {
        match character {
            '\'' => single_quoted(&mut chars, &mut word)?,
            '"' => double_quoted(&mut chars, &mut word)?,
            '\\' => escaped(chars.next()?, &mut word),
            space if space.is_whitespace() => return None,
            other => word.push(other),
        }
    }
    Some(word)
}

/// The rest of a single-quoted part, which ends at the next `'`.
fn single_quoted(chars: &mut Chars<'_>, word: &mut String) -> Option<()> {
    loop {
        match chars.next()? {
            '\'' => return Some(()),
            inside => word.push(inside),
        }
    }
}

/// The rest of a double-quoted part, where a backslash escapes only `"`,
/// `\\`, `$`, `` ` `` and a newline.
fn double_quoted(chars: &mut Chars<'_>, word: &mut String) -> Option<()> {
    loop {
        match chars.next()? {
            '"' => return Some(()),
            '\\' => {
                let next = chars.next()?;
                if !matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                    word.push('\\');
                }
                escaped(next, word);
            }
            inside => word.push(inside),
        }
    }
}

/// A character after a backslash; an escaped newline joins lines.
fn escaped(character: char, word: &mut String) {
    if character != '\n' {
        word.push(character);
    }
}

/// `path` quoted for a shell, for a command that stands for a delete.
pub(super) fn quote(path: &str) -> String {
    format!("'{}'", path.replace('\'', r#"'"'"'"#))
}

#[cfg(test)]
mod tests {
    use super::{quote, script};

    #[test]
    fn the_script_comes_out_of_the_login_shell_it_was_wrapped_in() {
        assert_eq!(script("/run/current-system/sw/bin/zsh -lc ls"), "ls");
        assert_eq!(script("/bin/zsh -lc 'sleep 30'"), "sleep 30");
        assert_eq!(
            script(r#"/bin/bash -lc 'echo '"'"'hi there'"'"' > note.txt'"#),
            "echo 'hi there' > note.txt"
        );
        assert_eq!(script(r#"zsh -c "rm \"a b\" \$HOME""#), r#"rm "a b" $HOME"#);
        assert_eq!(script("/bin/zsh -l -c 'rm -rf build'"), "rm -rf build");
    }

    #[test]
    fn anything_but_one_wrapped_script_stays_as_it_is() {
        assert_eq!(script("ls -la"), "ls -la");
        assert_eq!(script("/bin/zsh -lc 'a' 'b'"), "/bin/zsh -lc 'a' 'b'");
        assert_eq!(script("/bin/zsh -lc 'open"), "/bin/zsh -lc 'open");
        assert_eq!(script("python -c 'print(1)'"), "python -c 'print(1)'");
    }

    #[test]
    fn a_quoted_path_reads_back_as_the_same_path() {
        let path = "/tmp/it's here.txt";
        assert_eq!(script(&format!("sh -c {}", quote(path))), path);
    }
}
