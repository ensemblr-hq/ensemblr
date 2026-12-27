//! The catalogues' test (ADR 0212), which each crate with a catalogue runs
//! from its own tests: [`catalogue`] lists what is wrong with one.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{self, Entry, Expression, InlineExpression, Pattern, PatternElement};
use fluent_syntax::parser;

use crate::Language;

/// The comment that keeps a translated message the same as its English on
/// purpose, written on the line above it: a product's name, a key's symbol.
pub const SAME_AS_ENGLISH: &str = "Same as English.";

/// A message as the test reads it.
#[derive(Debug, Default)]
struct Message {
    /// The file it is in, by name.
    file: String,
    /// The variables it takes.
    variables: BTreeSet<String>,
    /// Its text, without the placeables: what a translation has to change.
    words: String,
    /// It carries [`SAME_AS_ENGLISH`].
    same_on_purpose: bool,
}

/// How a crate's code names a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    /// `msg("..")` or `tr("..")`: without arguments.
    Plain,
    /// `tr_with("..", ..)`: with them.
    WithArgs,
}

/// What is wrong with the catalogue of the crate at `manifest_dir`, built
/// from `languages` and `files` as `catalogue!` lists them: empty when
/// nothing is.
///
/// It holds that the catalogue ships every [`Language`]; that each
/// language's folder holds exactly `files`, each parsing whole, with no id
/// twice; that every language has exactly English's messages, each with
/// English's variables, and changes the words of each unless it says
/// [`SAME_AS_ENGLISH`]; and that the code under `src/` names, by a literal
/// id, only messages English has, without arguments only those that take
/// none, and every one of them.
#[must_use]
pub fn catalogue(manifest_dir: &str, languages: &[&str], files: &[&str]) -> Vec<String> {
    let root = Path::new(manifest_dir);
    let mut problems = Vec::new();
    if files.is_empty() {
        problems.push("the catalogue lists no files: is the crate's folder right?".to_owned());
    }
    for language in Language::ALL {
        if !languages.contains(&language.code()) {
            problems.push(format!("the catalogue doesn't ship `{}`", language.code()));
        }
    }
    let mut read = BTreeMap::new();
    for code in languages {
        let folder = root.join("locales").join(code);
        problems.extend(listed_files(&folder, files));
        read.insert(*code, messages(&folder, files, &mut problems));
    }
    let Some(english) = read.get("en") else {
        problems.push("the catalogue has no English".to_owned());
        return problems;
    };
    for (code, messages) in &read {
        if *code != "en" {
            problems.extend(matches_english(code, messages, english));
        }
    }
    problems.extend(names_in_code(&root.join("src"), english));
    problems
}

/// The stems of the `.ftl` files in `folder`, in no order: none when it
/// can't be read.
pub fn file_stems(folder: &Path) -> impl Iterator<Item = String> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "ftl"))
        .filter_map(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
}

/// What is wrong with `folder`'s files: one missing or one not listed.
fn listed_files(folder: &Path, files: &[&str]) -> Vec<String> {
    let on_disk: BTreeSet<String> = file_stems(folder).collect();
    let listed: BTreeSet<String> = files.iter().map(|file| (*file).to_owned()).collect();
    let shown = folder.display();
    let missing = listed
        .difference(&on_disk)
        .map(|file| format!("{shown}: `{file}.ftl` is listed but missing"));
    let unlisted = on_disk
        .difference(&listed)
        .map(|file| format!("{shown}: `{file}.ftl` isn't listed in `catalogue!`"));
    missing.chain(unlisted).collect()
}

/// `folder`'s messages by id, with what doesn't parse or repeats an id in
/// `problems`.
fn messages(
    folder: &Path,
    files: &[&str],
    problems: &mut Vec<String>,
) -> BTreeMap<String, Message> {
    let mut found = BTreeMap::new();
    for file in files {
        let path = folder.join(format!("{file}.ftl"));
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        let resource = parser::parse(source.as_str()).unwrap_or_else(|(resource, errors)| {
            for error in errors {
                let line = source
                    .get(..error.pos.start)
                    .unwrap_or(source.as_str())
                    .lines()
                    .count()
                    .max(1);
                problems.push(format!("{}:{line}: {:?}", path.display(), error.kind));
            }
            resource
        });
        for entry in &resource.body {
            let Entry::Message(message) = entry else {
                continue;
            };
            let id = message.id.name.to_owned();
            if found.contains_key(&id) {
                problems.push(format!("{}: `{id}` is there twice", folder.display()));
            }
            found.insert(id, read_message(file, message));
        }
    }
    found
}

/// What the test needs of `message`, in `file`.
fn read_message(file: &str, message: &ast::Message<&str>) -> Message {
    let mut read = Message {
        file: (*file).to_owned(),
        same_on_purpose: message.comment.as_ref().is_some_and(|comment| {
            comment
                .content
                .iter()
                .any(|line| line.trim() == SAME_AS_ENGLISH)
        }),
        ..Message::default()
    };
    if let Some(pattern) = &message.value {
        walk_pattern(pattern, &mut read);
    }
    read
}

/// Adds `pattern`'s variables and words to `read`.
fn walk_pattern(pattern: &Pattern<&str>, read: &mut Message) {
    for element in &pattern.elements {
        match element {
            PatternElement::TextElement { value } => read.words.push_str(value),
            PatternElement::Placeable { expression } => walk_expression(expression, read),
        }
    }
}

/// Adds `expression`'s variables and words to `read`.
fn walk_expression(expression: &Expression<&str>, read: &mut Message) {
    match expression {
        Expression::Inline(inline) => walk_inline(inline, read),
        Expression::Select { selector, variants } => {
            walk_inline(selector, read);
            for variant in variants {
                walk_pattern(&variant.value, read);
            }
        }
    }
}

/// Adds `inline`'s variables and words to `read`.
fn walk_inline(inline: &InlineExpression<&str>, read: &mut Message) {
    match inline {
        InlineExpression::VariableReference { id } => {
            read.variables.insert(id.name.to_owned());
        }
        InlineExpression::StringLiteral { value } => read.words.push_str(value),
        InlineExpression::FunctionReference { arguments, .. } => {
            for argument in &arguments.positional {
                walk_inline(argument, read);
            }
            for named in &arguments.named {
                walk_inline(&named.value, read);
            }
        }
        InlineExpression::Placeable { expression } => walk_expression(expression, read),
        InlineExpression::NumberLiteral { .. }
        | InlineExpression::MessageReference { .. }
        | InlineExpression::TermReference { .. } => {}
    }
}

/// What `code`'s `messages` get wrong against `english`'s.
fn matches_english(
    code: &str,
    messages: &BTreeMap<String, Message>,
    english: &BTreeMap<String, Message>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, theirs) in english {
        let Some(ours) = messages.get(id) else {
            problems.push(format!("{code}/{}.ftl: `{id}` is missing", theirs.file));
            continue;
        };
        if ours.file != theirs.file {
            problems.push(format!(
                "{code}/{}.ftl: `{id}` belongs in {}.ftl, as in English",
                ours.file, theirs.file
            ));
        }
        if ours.variables != theirs.variables {
            problems.push(format!(
                "{code}/{}.ftl: `{id}` takes {:?}, English {:?}",
                ours.file, ours.variables, theirs.variables
            ));
        }
        let has_words = theirs.words.chars().any(char::is_alphabetic);
        if has_words && ours.words == theirs.words && !ours.same_on_purpose {
            problems.push(format!(
                "{code}/{}.ftl: `{id}` reads as its English; translate it, or write `# {SAME_AS_ENGLISH}` above it",
                ours.file
            ));
        }
    }
    for (id, ours) in messages {
        if !english.contains_key(id) {
            problems.push(format!("{code}/{}.ftl: `{id}` isn't in English", ours.file));
        }
    }
    problems
}

/// What the code under `src` gets wrong naming `english`'s messages.
fn names_in_code(src: &Path, english: &BTreeMap<String, Message>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut named = BTreeSet::new();
    for path in rust_files(src) {
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        for (id, used) in uses(&source) {
            let shown = path.display();
            let Some(id) = id else {
                problems.push(format!(
                    "{shown}: names a message by something other than a literal id"
                ));
                continue;
            };
            named.insert(id.to_owned());
            match english.get(id) {
                None => problems.push(format!("{shown}: names `{id}`, which English doesn't have")),
                Some(message) if used == Use::Plain && !message.variables.is_empty() => {
                    problems.push(format!(
                        "{shown}: names `{id}` without its arguments {:?}; use `tr_with`",
                        message.variables
                    ));
                }
                Some(_) => {}
            }
        }
    }
    for (id, message) in english {
        if !named.contains(id) {
            problems.push(format!(
                "en/{}.ftl: `{id}` isn't named anywhere in the code",
                message.file
            ));
        }
    }
    problems
}

/// Every `.rs` file under `folder`, at any depth.
fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    found
}

/// Every message `source` names, with how: its literal id, which may sit
/// on the line after the call's parenthesis, as rustfmt puts a long one, or
/// `None` where the call names it by anything but a literal.
fn uses(source: &str) -> Vec<(Option<&str>, Use)> {
    let calls = [
        ("msg(", Use::Plain),
        ("tr(", Use::Plain),
        ("tr_with(", Use::WithArgs),
    ];
    let mut found = Vec::new();
    for (call, used) in calls {
        let mut rest = source;
        while let Some((head, after)) = rest.split_once(call) {
            rest = after;
            let before = head.chars().next_back();
            if before.is_some_and(|ch| ch.is_alphanumeric() || ch == '_') {
                continue;
            }
            let id = after
                .trim_start()
                .strip_prefix('"')
                .and_then(|literal| literal.split_once('"'))
                .map(|(id, _)| id);
            found.push((id, used));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Use, catalogue, uses};
    use crate::Language;

    #[test]
    fn a_crate_folder_that_is_not_there_is_a_problem() {
        let languages: Vec<&str> = Language::ALL
            .iter()
            .map(|language| language.code())
            .collect();

        let problems = catalogue("/nonexistent/crate", &languages, &[]);

        assert_ne!(problems, Vec::<String>::new());
    }

    #[test]
    fn the_code_names_a_message_by_a_literal_id_through_the_three_calls() {
        let source = r#"
            const DONE: Msg = msg("board-done");
            let a = tr("board-empty");
            let b = tr_with("board-count", &[("n", n.into())]);
            let long = tr_with(
                "board-count-long",
                &[("n", n.into())],
            );
            let c = not_tr("other");
            let d = format!("{x}");
            let e = tr(name);
        "#;
        let mut found = uses(source);
        found.sort_by_key(|(id, _)| *id);
        assert_eq!(
            found,
            [
                (None, Use::Plain),
                (Some("board-count"), Use::WithArgs),
                (Some("board-count-long"), Use::WithArgs),
                (Some("board-done"), Use::Plain),
                (Some("board-empty"), Use::Plain),
            ]
        );
    }
}
