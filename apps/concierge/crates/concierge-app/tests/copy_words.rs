//! The words the app's own copy keeps out: the parts Concierge is built
//! from, tooltips longer than a glance, and the voice the rest avoids.
//!
//! `concierge-app` is a binary, so this reads `src/model` and `src/ui` as
//! text and checks the string literals with a space in them, and reads the
//! English catalogue (`locales/en/*.ftl`), where the words a person reads
//! now live (ADR 0212). Tests, snapshot fixtures and Settings > Diagnostics
//! are left out; the allow-list names every other exception and why.

use std::fs;
use std::path::{Path, PathBuf};

/// Words about the machinery, never shown outside Diagnostics.
const MACHINERY: &[&str] = &[
    "daemon",
    "mcp",
    "control file",
    "socket",
    "process",
    "stream-json",
    "transcript",
    "json",
    "pid",
    "exit code",
    "exited code",
    "exit with code",
    "exited with code",
    "spawn",
    "stdout",
    "stderr",
    "endpoint",
    "http",
    "launchd",
    "systemd",
    "proxy",
    "sandbox.json",
];

/// Phrases the voice never uses.
const BANNED: &[&str] = &["please", "successfully"];

/// The most words a tooltip has.
const TOOLTIP_WORDS: usize = 8;

/// Files skipped whole, as paths under `src/` or their start.
const SKIPPED: &[(&str, &str)] = &[
    (
        "ui/settings/diagnostics.rs",
        "Settings > Diagnostics names the parts",
    ),
    (
        "model/diagnostics",
        "Settings > Diagnostics names the parts",
    ),
    ("ui/snapshots", "snapshot fixtures, not copy"),
];

/// Single literals allowed a word, by file and a piece of the literal.
const ALLOWED: &[(&str, &str, &str)] = &[
    (
        "model/connectors.rs",
        "`/mcp` in Claude Code",
        "Claude Code's own instruction",
    ),
    (
        "model/service.rs",
        "Restarts the daemon's",
        "RESTARTS_THROUGH, shown only in Diagnostics",
    ),
    (
        "locales/en/composer.ftl",
        "Restarts the daemon's",
        "the restart tooltips, shown only in Diagnostics",
    ),
    (
        "locales/en/connectors.ftl",
        "`/mcp` in Claude Code",
        "Claude Code's own instruction",
    ),
    (
        "model/service.rs",
        "daemon.log",
        "the log's path, which the user opens",
    ),
    (
        "model/service.rs",
        "concierge-daemon",
        "the command that shows the log",
    ),
];

/// A string literal and the line it starts on, with what comes before it.
struct Literal {
    line: usize,
    text: String,
    before: String,
}

#[test]
fn the_apps_copy_names_no_machinery() {
    let hits: Vec<String> = literals()
        .into_iter()
        .flat_map(|(file, literal)| {
            let lower = without_placeholders(&literal.text).to_lowercase();
            MACHINERY
                .iter()
                .filter(|word| has_word(&lower, word))
                .filter(|_| !allowed(&file, &literal.text))
                .map(|word| format!("{file}:{}: {word:?} in {:?}", literal.line, literal.text))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        hits.is_empty(),
        "machinery words in copy:\n{}",
        hits.join("\n")
    );
}

#[test]
fn tooltips_stay_short() {
    let tooltips: Vec<(String, Literal)> = literals()
        .into_iter()
        .filter(|(_, literal)| is_tooltip(&literal.before))
        .collect();
    assert!(
        tooltips.len() > 10,
        "found only {} tooltips",
        tooltips.len()
    );
    let long: Vec<String> = tooltips
        .into_iter()
        .filter(|(_, literal)| literal.text.split_whitespace().count() > TOOLTIP_WORDS)
        .map(|(file, literal)| format!("{file}:{}: {:?}", literal.line, literal.text))
        .collect();
    assert!(
        long.is_empty(),
        "tooltips over {TOOLTIP_WORDS} words:\n{}",
        long.join("\n")
    );
}

#[test]
fn the_copy_never_shouts_or_pleads() {
    let hits: Vec<String> = literals()
        .into_iter()
        .filter(|(_, literal)| {
            let lower = literal.text.to_lowercase();
            literal.text.trim_end().ends_with('!')
                || BANNED.iter().any(|word| has_word(&lower, word))
        })
        .map(|(file, literal)| format!("{file}:{}: {:?}", literal.line, literal.text))
        .collect();
    assert!(hits.is_empty(), "copy out of voice:\n{}", hits.join("\n"));
}

#[test]
fn the_scanner_reads_literals_as_rust_does() {
    let source = "// \"daemon in a comment\"\nlet a = 'x';\nfn f<'a>() {}\n\
                  let b = \"one \\\n      two\";\nlet c = r#\"raw \"text\"\"#;\n\
                  #[cfg(test)]\nlet d = \"test only\";";
    let texts: Vec<String> = scan(source)
        .into_iter()
        .map(|literal| literal.text)
        .collect();
    assert_eq!(texts, ["one two", "raw \"text\""]);
    assert!(has_word("the daemon's", "daemon"));
    assert!(!has_word("processing", "process"));
    assert!(has_word("exited with code 1", "exited with code"));
}

/// Every literal with a space in it under `src/model` and `src/ui`, with
/// its file relative to `src/`.
fn literals() -> Vec<(String, Literal)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let code = ["model", "ui"]
        .iter()
        .flat_map(|dir| rust_files(&src.join(dir)))
        .filter_map(|path| {
            let file = path
                .strip_prefix(&src)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/");
            let skipped = SKIPPED.iter().any(|(start, _)| file.starts_with(start));
            (!skipped).then_some((file, path))
        })
        .flat_map(|(file, path)| {
            let source = fs::read_to_string(&path).unwrap_or_default();
            scan(&source)
                .into_iter()
                .map(move |literal| (file.clone(), literal))
        });
    code.chain(catalogue_literals()).collect()
}

/// Every English catalogue line a person reads, as a [`Literal`] under the
/// file `locales/en/<name>`; a tooltip's lines carry `.tip(` as `before`.
/// Settings > Diagnostics' file is left out like its source.
fn catalogue_literals() -> Vec<(String, Literal)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tips = tooltip_ids(&root.join("src"));
    let mut files: Vec<PathBuf> = fs::read_dir(root.join("locales/en"))
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        if name == "diagnostics.ftl" || path.extension().is_none_or(|ext| ext != "ftl") {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap_or_default();
        let mut tip = false;
        for (index, line) in source.lines().enumerate() {
            if !line.starts_with(' ') && !line.starts_with('#') && line.contains(" =") {
                let id = line.split(" =").next().unwrap_or_default().trim();
                tip = tips.iter().any(|known| known == id);
            }
            let Some(text) = catalogue_text(line) else {
                continue;
            };
            let before = if tip { ".tip(" } else { "" };
            found.push((
                format!("locales/en/{name}"),
                Literal {
                    line: index + 1,
                    text,
                    before: before.to_owned(),
                },
            ));
        }
    }
    found
}

/// The words one catalogue line carries, with its variables as `{}`: a
/// message's value, or a line of a multi-line value or a plural's variant.
/// `None` for a comment, a blank line, a selector or a one-word line.
fn catalogue_text(line: &str) -> Option<String> {
    if line.starts_with('#') || line.trim().is_empty() {
        return None;
    }
    let value = if line.starts_with(' ') {
        line.trim()
    } else {
        line.split_once(" =")?.1.trim()
    };
    let value = match value.strip_prefix("*[").or_else(|| value.strip_prefix('[')) {
        Some(variant) => variant.split_once(']')?.1.trim(),
        None => value,
    };
    let value = value
        .strip_suffix("->")
        .and_then(|head| head.rsplit_once('{'))
        .map_or(value, |(head, _)| head.trim());
    (value.contains(' ') && value != "}").then(|| value.to_owned())
}

/// The ids of the messages some `.tip(`, `.tooltip(` or `Tip::new(` under
/// `dir` shows when named as `tr("id")` right there, or through a `const`
/// of `msg("id")` whose name ends in `_TOOLTIP`.
fn tooltip_ids(dir: &Path) -> Vec<String> {
    let sources: Vec<String> = all_rust_files(dir)
        .iter()
        .map(|path| fs::read_to_string(path).unwrap_or_default())
        .collect();
    let mut consts: Vec<(String, String)> = Vec::new();
    for source in &sources {
        for line in source.lines() {
            let Some((head, tail)) = line.split_once(": Msg = msg(\"") else {
                continue;
            };
            let name = head.rsplit(' ').next().unwrap_or_default();
            let id = tail.split('"').next().unwrap_or_default();
            consts.push((name.to_owned(), id.to_owned()));
        }
    }
    let mut ids = Vec::new();
    for source in &sources {
        for opener in [".tip(", ".tooltip(", "Tip::new("] {
            for (at, _) in source.match_indices(opener) {
                let rest = source[at + opener.len()..].trim_start();
                if let Some(after) = rest
                    .strip_prefix("tr(\"")
                    .or_else(|| rest.strip_prefix("msg(\""))
                {
                    ids.push(after.split('"').next().unwrap_or_default().to_owned());
                    continue;
                }
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
                    .collect();
                let name = name.rsplit(':').next().unwrap_or_default();
                ids.extend(
                    consts
                        .iter()
                        .filter(|(known, _)| known == name && name.ends_with("_TOOLTIP"))
                        .map(|(_, id)| id.clone()),
                );
            }
        }
    }
    ids
}

/// Every `.rs` file under `dir`, tests included, for [`tooltip_ids`].
fn all_rust_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .flat_map(|path| {
            if path.is_dir() {
                all_rust_files(&path)
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                vec![path]
            } else {
                Vec::new()
            }
        })
        .collect()
}

/// The `.rs` files under `dir`, leaving out tests.
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .flat_map(|path| {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            match name.as_deref() {
                Some("tests" | "tests.rs") => Vec::new(),
                _ if path.is_dir() => rust_files(&path),
                Some(_) if path.extension().is_some_and(|extension| extension == "rs") => {
                    vec![path]
                }
                _ => Vec::new(),
            }
        })
        .collect()
}

/// The string literals in `source` before its `#[cfg(test)]`, with a space
/// in them, skipping comments, char literals and lifetimes.
fn scan(source: &str) -> Vec<Literal> {
    let code = source.split("#[cfg(test)]").next().unwrap_or_default();
    let chars: Vec<char> = code.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    let mut line = 1;
    while at < chars.len() {
        match chars[at] {
            '\n' => {
                line += 1;
                at += 1;
            }
            '/' if chars.get(at + 1) == Some(&'/') => {
                while at < chars.len() && chars[at] != '\n' {
                    at += 1;
                }
            }
            '/' if chars.get(at + 1) == Some(&'*') => {
                let end = find(&chars, at + 2, "*/").unwrap_or(chars.len());
                line += count_lines(&chars[at..end]);
                at = end + 2;
            }
            '\'' => at = past_char(&chars, at),
            'r' if raw_start(&chars, at).is_some() && !ident_before(&chars, at) => {
                let (hashes, open) = raw_start(&chars, at).unwrap_or((0, at));
                let close = format!("\"{}", "#".repeat(hashes));
                let end = find(&chars, open + 1, &close).unwrap_or(chars.len());
                let text: String = chars[open + 1..end].iter().collect();
                push(&mut found, &chars, at, line, text);
                line += count_lines(&chars[at..end]);
                at = end + close.len();
            }
            '"' => {
                let (text, end) = cooked(&chars, at + 1);
                push(&mut found, &chars, at, line, text);
                line += count_lines(&chars[at..end.min(chars.len())]);
                at = end + 1;
            }
            _ => at += 1,
        }
    }
    found
}

/// A cooked string's text from `start`, and where its closing quote is.
fn cooked(chars: &[char], start: usize) -> (String, usize) {
    let mut text = String::new();
    let mut at = start;
    while at < chars.len() && chars[at] != '"' {
        if chars[at] == '\\' {
            match chars.get(at + 1) {
                Some('\n') => {
                    at += 2;
                    while at < chars.len() && chars[at].is_whitespace() {
                        at += 1;
                    }
                    continue;
                }
                Some('n') => text.push('\n'),
                Some(&other) => text.push(other),
                None => {}
            }
            at += 2;
        } else {
            text.push(chars[at]);
            at += 1;
        }
    }
    (text, at)
}

/// Where a char literal or a lifetime starting at `at` ends.
fn past_char(chars: &[char], at: usize) -> usize {
    match (chars.get(at + 1), chars.get(at + 2)) {
        (Some('\\'), _) => find(chars, at + 2, "'").map_or(chars.len(), |end| end + 1),
        (Some(_), Some('\'')) => at + 3,
        _ => at + 1,
    }
}

/// For a raw string starting at `at`, its count of `#` and its opening quote.
fn raw_start(chars: &[char], at: usize) -> Option<(usize, usize)> {
    let hashes = chars[at + 1..].iter().take_while(|c| **c == '#').count();
    (chars.get(at + 1 + hashes) == Some(&'"')).then_some((hashes, at + 1 + hashes))
}

/// Whether the character before `at` continues an identifier.
fn ident_before(chars: &[char], at: usize) -> bool {
    at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '_')
}

fn find(chars: &[char], from: usize, needle: &str) -> Option<usize> {
    let needle: Vec<char> = needle.chars().collect();
    (from..chars.len()).find(|&at| chars[at..].starts_with(&needle))
}

fn count_lines(chars: &[char]) -> usize {
    chars.iter().filter(|c| **c == '\n').count()
}

/// Keeps `text` if a person could read it, with the code just before it.
fn push(found: &mut Vec<Literal>, chars: &[char], at: usize, line: usize, text: String) {
    if !text.contains(' ') {
        return;
    }
    let before: String = chars[at.saturating_sub(80)..at].iter().collect();
    // Panic messages, lint reasons and log lines aren't copy.
    let code = before.trim_end();
    let quiet = code.ends_with("expect(")
        || code.ends_with("reason =")
        || before
            .rsplit(';')
            .next()
            .is_some_and(|statement| statement.contains("tracing::"));
    if !quiet {
        found.push(Literal { line, text, before });
    }
}

/// Whether the literal after `before` is a tooltip's text.
fn is_tooltip(before: &str) -> bool {
    let code = before.trim_end();
    code.ends_with(".tip(")
        || code.ends_with("Tip::new(")
        || code
            .rsplit("const ")
            .next()
            .is_some_and(|tail| tail.contains("_TOOLTIP: &str =") && !tail.contains(';'))
}

/// `text` without what its `format!` placeholders name, such as `{daemon}`.
fn without_placeholders(text: &str) -> String {
    let mut kept = String::new();
    let mut depth = 0_usize;
    for c in text.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            c if depth == 0 => kept.push(c),
            _ => {}
        }
    }
    kept
}

/// Whether `word` stands on its own in `text`, both in lower case.
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        edge(text[..at].chars().next_back()) && edge(text[at + word.len()..].chars().next())
    })
}

fn allowed(file: &str, text: &str) -> bool {
    ALLOWED
        .iter()
        .any(|(allowed, piece, _)| *allowed == file && text.contains(piece))
}
