//! Every control is big enough to hit and says what it does: no control
//! is set under the 28 px floor (regular is 32, dense 28 through
//! `ensemblr_ui::parts::Dense`), and every button that shows only an icon
//! carries a tooltip, or is named wherever it is used. Both read the views'
//! source, as Concierge's do.

use std::path::{Path, PathBuf};

use ensemblr_ui::parts::DENSE_CONTROL;
use ensemblr_ui::source_scan::{code_of, rust_files, small_controls};

/// The dense size is the hit target floor.
const _: () = assert!(DENSE_CONTROL >= 28.);

/// What else takes a control's sizes: the nearest of these before a size
/// means the size is the icon's, the tag's, the mark's or the text area's
/// type, not a control's.
const NOT_CONTROLS: [&str; 8] = [
    "Icon::new",
    "Tag::",
    "Spinner",
    "harness_mark",
    "mark(",
    ".icon(",
    "Kbd",
    "Textarea::new",
];

/// A size set under the floor on purpose says why on its own line, as an
/// `#[expect]` does for a lint.
const ON_PURPOSE: &str = "// under the floor:";

/// Each line in `source` where a control is set under the floor, but those
/// set so on purpose.
fn under_the_floor(source: &str) -> Vec<usize> {
    small_controls(source, &NOT_CONTROLS, Some(ON_PURPOSE))
}

/// The builder chain that starts at `at`: up to the comma, semicolon or
/// closing bracket that ends the expression. A wrapper the button is
/// handed to first (`raised(Button::new(…), cx)`) is stepped over, so the
/// chain goes on after it.
fn chain(source: &str, at: usize) -> &str {
    let wrapped = source[..at].ends_with("raised(");
    let mut depth = 0_i32;
    let mut skipped = false;
    for (offset, ch) in source[at..].char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    if wrapped && !skipped {
                        skipped = true;
                        depth = 0;
                        continue;
                    }
                    return &source[at..at + offset];
                }
            }
            ',' | ';' if depth == 0 && (!wrapped || skipped) => {
                return &source[at..at + offset];
            }
            _ => {}
        }
    }
    &source[at..]
}

/// Whether `chain` gives its control words to show or a tooltip.
fn names(chain: &str) -> bool {
    [".label(", ".child(", ".children(", ".tip("]
        .iter()
        .any(|named| chain.contains(named))
}

/// What is left of the block `source` starts in: all of it up to the brace
/// that closes it.
fn rest_of_block(source: &str) -> &str {
    let mut depth = 0_i32;
    for (at, ch) in source.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' if depth == 0 => return &source[..at],
            '}' => depth -= 1,
            _ => {}
        }
    }
    source
}

/// Whether the `length` bytes of `source` at `at` are a name of their own, not
/// a part of a longer one, a field or a path.
fn is_word(source: &str, at: usize, length: usize) -> bool {
    let part = |ch: char| ch.is_alphanumeric() || ch == '_';
    !source[..at].ends_with(|ch| part(ch) || ch == '.' || ch == ':')
        && !source[at + length..].starts_with(part)
}

/// Whether the button built at `at` is bound with `let` and every later use of
/// that binding names it, as a button that each branch finishes its own way
/// is.
fn named_where_used(source: &str, at: usize) -> bool {
    let Some(name) = source[..at]
        .trim_end()
        .strip_suffix('=')
        .and_then(|head| head.trim_end().rsplit_once("let "))
        .map(|(_, name)| name.trim_start_matches("mut "))
        .filter(|name| name.chars().all(|ch| ch.is_alphanumeric() || ch == '_'))
    else {
        return false;
    };
    let rest = rest_of_block(&source[at + chain(source, at).len()..]);
    let mut uses = rest
        .match_indices(name)
        .filter(|(found, _)| is_word(rest, *found, name.len()))
        .peekable();
    uses.peek().is_some() && uses.all(|(found, _)| names(chain(rest, found)))
}

/// Each line in `source` where a button shows only an icon and has no
/// tooltip to name it. `ensemblr_ui::refresh::Refresh` always shows its
/// icon.
fn unnamed_icon_buttons(source: &str) -> Vec<usize> {
    let buttons = source
        .match_indices("Button::new(")
        .map(|(at, _)| (at, false));
    let refreshes = source
        .match_indices("Refresh::new(")
        .map(|(at, _)| (at, true));
    buttons
        .chain(refreshes)
        .filter(|(at, iconed)| {
            let chain = chain(source, *at);
            (*iconed || chain.contains(".icon(")) && !names(chain) && !named_where_used(source, *at)
        })
        .map(|(at, _)| source[..at].matches('\n').count() + 1)
        .collect()
}

/// Ensemblr's views, and the shared parts it draws through, each with its
/// source before its own tests. Scenes, tests and these scans' own examples
/// draw nothing.
fn views() -> Vec<(PathBuf, String)> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    [
        manifest.join("src/ui"),
        manifest.join("../../../../crates/ensemblr-ui/src"),
    ]
    .iter()
    .flat_map(|dir| rust_files(dir, &["snapshots", "tests", "keyboard"], &["tests.rs"]).unwrap())
    .map(|file| {
        let source = std::fs::read_to_string(&file).unwrap();
        let code = code_of(&source).to_owned();
        (file, code)
    })
    .collect()
}

/// `file:line` for each line `find` finds, in every view.
fn misses(find: fn(&str) -> Vec<usize>) -> Vec<String> {
    views()
        .into_iter()
        .flat_map(|(file, source)| {
            find(&source)
                .into_iter()
                .map(move |line| format!("{}:{line}", file.display()))
        })
        .collect()
}

#[test]
fn no_control_is_set_under_the_28_px_floor() {
    let misses = misses(under_the_floor);
    assert!(
        misses.is_empty(),
        "controls under 28 px:\n{}",
        misses.join("\n")
    );
}

#[test]
fn every_icon_only_button_has_a_tooltip() {
    let misses = misses(unnamed_icon_buttons);
    assert!(
        misses.is_empty(),
        "icon-only buttons with no tooltip:\n{}",
        misses.join("\n")
    );
}

#[test]
fn the_scan_finds_a_small_button_and_an_unnamed_icon() {
    let small = "Button::new(\"x\")\n    .ghost()\n    .small()\n    .label(\"Go\")";
    assert_eq!(under_the_floor(small), vec![3]);
    let meant = "Button::new(\"x\")\n    .small() // under the floor: it sits in a 30 px band";
    assert!(under_the_floor(meant).is_empty(), "{meant}");
    let icon = "Icon::new(IconName::Plus).small()";
    assert!(
        under_the_floor(icon).is_empty(),
        "an icon's size isn't a control's"
    );
    let bare = "row.child(Button::new(\"close\").dense().icon(IconName::Close));";
    assert_eq!(unnamed_icon_buttons(bare), vec![1]);
    let named =
        "raised(Button::new(\"s\"), cx)\n    .icon(IconName::Search)\n    .tip(\"Search\");";
    assert!(unnamed_icon_buttons(named).is_empty(), "{named}");
    let refresh = "row.child(Refresh::new(\"r\", busy).map(|b| b.ghost()));";
    assert_eq!(unnamed_icon_buttons(refresh), vec![1]);
    let tipped = "row.child(Refresh::new(\"r\", busy).map(|b| b.tip(\"Refresh\")));";
    assert!(unnamed_icon_buttons(tipped).is_empty(), "{tipped}");
    let finished = "{ let find = Button::new(\"f\").icon(IconName::Search);\n\
        if tab { return find.tip(\"Find\"); }\n find.child(\"Find\") }";
    assert!(unnamed_icon_buttons(finished).is_empty(), "{finished}");
    let one_bare = "{ let find = Button::new(\"f\").icon(IconName::Search);\n\
        if tab { return find.tip(\"Find\"); }\n row.child(find) }";
    assert_eq!(unnamed_icon_buttons(one_bare), vec![1]);
    let unused = "{ let find = Button::new(\"f\").icon(IconName::Search); }";
    assert_eq!(unnamed_icon_buttons(unused), vec![1]);
}
