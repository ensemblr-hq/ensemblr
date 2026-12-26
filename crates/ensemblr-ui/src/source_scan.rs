//! Scans of view source. One finds a frame on a scroller. gpui-component's
//! `overflow_*_scrollbar()` makes its element the content that scrolls and
//! lifts only its size onto the box that stays put, so a border,
//! background, corner or shadow on that element scrolls away with what is
//! in it. The frame goes on a box around the scroller instead.
//!
//! Another finds a tooltip that isn't [`crate::tooltip`]'s: a `Button`'s
//! own `.tooltip(..)` or gpui-component's `Tooltip`, which has no width
//! limit and runs off the window. The last finds a refresh button that
//! swaps its icon for a spinner, where [`crate::refresh`] turns the icon.
//! [`hand_rolled_commands`] finds a command drawn outside [`crate::commands`].

use std::path::{Path, PathBuf};

mod commands;
pub use commands::{hand_rolled_commands, hand_rolled_commands_under};

/// The calls that make an element gpui-component's scroller.
const SCROLLERS: [&str; 3] = [
    "overflow_y_scrollbar",
    "overflow_x_scrollbar",
    "overflow_scrollbar",
];

/// The calls a chain of elements starts with.
const STARTS: [&str; 3] = ["div()", "v_flex()", "h_flex()"];

/// Whether a style call draws a frame: a border, a background, a corner or
/// a shadow.
fn frames(method: &str) -> bool {
    method == "bg"
        || ["border", "rounded", "shadow"]
            .iter()
            .any(|frame| method.starts_with(frame))
}

/// The methods of the chain that starts at `at` in `code`: each `.name(`
/// after the call closes, while the chain goes on. Calls inside its
/// arguments, such as a child's own chain, aren't its.
#[must_use]
pub fn chain(code: &str, at: usize) -> Vec<&str> {
    chain_to(code, at).0
}

/// [`chain`], and where the chain ends in `code`.
fn chain_to(code: &str, at: usize) -> (Vec<&str>, usize) {
    let bytes = code.as_bytes();
    let mut depth = 0usize;
    let mut i = at;
    let mut methods = Vec::new();
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let rest = next_link(&code[i + 1..]);
                    let Some(next) = rest.strip_prefix('.') else {
                        break;
                    };
                    let end = next
                        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .unwrap_or(next.len());
                    methods.push(&next[..end]);
                    i = code.len() - rest.len();
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    (methods, i.min(code.len()))
}

/// `code` from the next thing that isn't blank or a line comment, which
/// doesn't end a chain between two of its links.
fn next_link(code: &str) -> &str {
    let mut rest = code.trim_start();
    while let Some(comment) = rest.strip_prefix("//") {
        rest = comment
            .split_once('\n')
            .map_or("", |(_, after)| after)
            .trim_start();
    }
    rest
}

/// Where in `source` (the file `name`) an element both scrolls through
/// gpui-component and draws a frame: `name:line`. Only the code before the
/// file's own tests counts.
#[must_use]
pub fn framed_scrollers(name: &str, source: &str) -> Vec<String> {
    let code = code_of(source);
    let mut found = Vec::new();
    for start in STARTS {
        for (at, _) in code.match_indices(start) {
            let joined = code[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            if joined {
                continue;
            }
            let methods = chain(code, at);
            if methods.iter().any(|m| SCROLLERS.contains(m)) && methods.iter().any(|m| frames(m)) {
                found.push(format!("{name}:{}", code[..at].lines().count()));
            }
        }
    }
    found
}

/// [`framed_scrollers`] in every `.rs` file under `dir`.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn framed_scrollers_under(dir: &Path) -> std::io::Result<Vec<String>> {
    scan_under(dir, &[], &[], &framed_scrollers)
}

/// `source` up to its own tests: the first `#[cfg(test)]` that opens a
/// module inline (`mod tests {`). One that names a module in a file of its
/// own (`mod tests;`) or gates one item doesn't end the code: the file's
/// code goes on after it.
#[must_use]
pub fn code_of(source: &str) -> &str {
    let end = source
        .match_indices("#[cfg(test)]")
        .find(|(at, attribute)| opens_inline_module(&source[at + attribute.len()..]))
        .map_or(source.len(), |(at, _)| at);
    &source[..end]
}

/// Whether `after`, what follows an attribute, opens a module inline, past
/// other attributes and a visibility.
fn opens_inline_module(after: &str) -> bool {
    let mut rest = after.trim_start();
    while rest.starts_with("#[") {
        let Some(close) = rest.find(']') else {
            return false;
        };
        rest = rest[close + 1..].trim_start();
    }
    let rest = ["pub(crate) ", "pub(super) ", "pub "]
        .iter()
        .find_map(|visibility| rest.strip_prefix(visibility))
        .unwrap_or(rest);
    let Some(rest) = rest.strip_prefix("mod ") else {
        return false;
    };
    let name = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    rest[name..].trim_start().starts_with('{')
}

/// How many lines of `code` start before `at`: the line a finding names.
fn line_of(code: &str, at: usize) -> usize {
    code.get(..at).map_or(0, |before| before.lines().count())
}

/// Where in `source` (the file `name`) one of `calls` is made:
/// `name:line: call`. Only the code before the file's own tests counts.
#[must_use]
pub fn calls_in(name: &str, source: &str, calls: &[&str]) -> Vec<String> {
    let code = code_of(source);
    calls
        .iter()
        .flat_map(|call| {
            code.match_indices(call)
                .map(move |(at, _)| format!("{name}:{}: {call}", line_of(code, at)))
        })
        .collect()
}

/// Every `.rs` file under `dir`, but in the folders ending in one of
/// `skip_dirs` and the files ending in one of `skip_files`.
///
/// # Errors
///
/// When `dir` or a folder in it can't be read, a missing one included, so a
/// scan can't pass by reading nothing.
pub fn rust_files(
    dir: &Path,
    skip_dirs: &[&str],
    skip_files: &[&str],
) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if !skip_dirs.iter().any(|end| path.ends_with(end)) {
                found.extend(rust_files(&path, skip_dirs, skip_files)?);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !skip_files.iter().any(|end| path.ends_with(end))
        {
            found.push(path);
        }
    }
    Ok(found)
}

/// `scan` on every [`rust_files`] file under `dir`, named by its path, leaving
/// out the folders in `skip_dirs` and the files in `skip_files`. Returns
/// everything the scans found.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
fn scan_under(
    dir: &Path,
    skip_dirs: &[&str],
    skip_files: &[&str],
    scan: &dyn Fn(&str, &str) -> Vec<String>,
) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for path in rust_files(dir, skip_dirs, skip_files)? {
        let source = std::fs::read_to_string(&path)?;
        found.extend(scan(&path.display().to_string(), &source));
    }
    Ok(found)
}

/// Text sizes, line heights and weights off the type ramp, which no view of
/// either app sets. `window.line_height()` reads one, so only setting it
/// counts.
pub const OFF_THE_RAMP: [&str; 17] = [
    ".text_xs()",
    ".text_sm()",
    ".text_base()",
    ".text_lg()",
    ".text_xl()",
    ".text_2xl()",
    ".text_3xl()",
    ".text_size(",
    ".line_height(px",
    ".line_height(rems",
    ".line_height(relative",
    ".line_height(gpui",
    "FontWeight::THIN",
    "FontWeight::LIGHT",
    "FontWeight::BOLD",
    "FontWeight::EXTRA_BOLD",
    "FontWeight::BLACK",
];

/// The icons only a state mark draws (ADR 0138): a view that wants one
/// takes [`crate::status_mark`], so no view draws a mark of its own.
pub const STATE_GLYPHS: [&str; 9] = [
    "IconName::LoaderCircle",
    "IconName::Bell",
    "icons/git-pull-request-draft",
    "icons/git-pull-request-closed",
    "icons/git-pull-request-ready",
    "icons/git-merge",
    "icons/circle-dashed",
    "icons/circle-stop",
    "icons/cloud-off",
];

/// The call of every padding, margin and gap helper off the 4/8 scale
/// (`_0p5` is 2 px, `_1p5` 6, `_2p5` 10, `_3p5` 14, `_5` 20), but `nudges`,
/// the small shifts an app allows to line an icon up with text.
#[must_use]
pub fn off_scale_helpers(nudges: &[&str]) -> Vec<String> {
    const PROPS: [&str; 17] = [
        "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt", "mb", "ml", "mr", "gap",
        "gap_x", "gap_y",
    ];
    const STEPS: [&str; 5] = ["0p5", "1p5", "2p5", "3p5", "5"];
    PROPS
        .iter()
        .flat_map(|prop| STEPS.iter().map(move |step| format!(".{prop}_{step}()")))
        .filter(|call| !nudges.contains(&call.as_str()))
        .collect()
}

/// The words one line of a Fluent catalogue carries: a message's value, or a
/// line of a multi-line value or of a plural's variant. `None` for a comment,
/// a blank line, a selector or a closing brace.
#[must_use]
pub fn catalogue_value(line: &str) -> Option<&str> {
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
    (!value.is_empty() && value != "}").then_some(value)
}

/// The sizes under the 28 px hit target floor. Listed before
/// `SIZED_CONTROLS`: the apps' floor scans read this file too, and a size
/// here must not follow a control's name.
const UNDER_THE_FLOOR: [&str; 4] = [".xsmall()", ".small()", "Size::XSmall", "Size::Small"];

/// The controls that take a size.
const SIZED_CONTROLS: [&str; 9] = [
    "Button::new",
    "Input::new",
    "Switch::new",
    "Checkbox::new",
    "Select::new",
    "ButtonGroup",
    "Clipboard",
    "DropdownButton",
    "Toggle",
];

/// Each line in `source` where a control is set under the 28 px floor.
/// `not_controls` names what else takes those sizes: the nearest of these or
/// of a control before a size says whose size it is. A line that holds
/// `on_purpose`, when given, is left out.
#[must_use]
pub fn small_controls(source: &str, not_controls: &[&str], on_purpose: Option<&str>) -> Vec<usize> {
    let mut found = Vec::new();
    for size in UNDER_THE_FLOOR {
        for (at, _) in source.match_indices(size) {
            let before = &source[at.saturating_sub(600)..at];
            let nearest = |names: &[&str]| names.iter().filter_map(|name| before.rfind(name)).max();
            let control = nearest(&SIZED_CONTROLS);
            let other = nearest(not_controls);
            let line = source[..at].matches('\n').count() + 1;
            let said = on_purpose.is_some_and(|reason| {
                source
                    .lines()
                    .nth(line - 1)
                    .is_some_and(|text| text.contains(reason))
            });
            if control.is_some() && control > other && !said {
                found.push(line);
            }
        }
    }
    found
}

/// The calls that build a tooltip other than [`crate::tooltip`]'s.
const FOREIGN_TOOLTIPS: [&str; 4] = [
    ".tooltip(",
    ".tooltip_with_action(",
    "Tooltip::",
    "gpui_component::tooltip",
];

/// Where in `source` (the file `name`) a tooltip is built without
/// [`crate::tooltip`]: `name:line: call`. Only the code before the file's
/// own tests counts.
#[must_use]
pub fn foreign_tooltips(name: &str, source: &str) -> Vec<String> {
    calls_in(name, source, &FOREIGN_TOOLTIPS)
}

/// [`foreign_tooltips`] in every `.rs` file under `dir`, but the tooltip
/// part and this scan, which name the calls.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn foreign_tooltips_under(dir: &Path) -> std::io::Result<Vec<String>> {
    scan_under(
        dir,
        &[],
        &[
            "ensemblr-ui/src/tooltip.rs",
            "ensemblr-ui/src/source_scan.rs",
            "ensemblr-ui/src/source_scan/tests.rs",
        ],
        &foreign_tooltips,
    )
}

/// The calls that build a menu item or set a menu's scrolling past
/// [`crate::menu`]: an item without its icon slot, a Title Case check or
/// its destructive look, or a menu that scrolls when its items fit.
const FOREIGN_MENUS: [&str; 8] = [
    "PopupMenuItem::new(",
    "PopupMenuItem::label(",
    "PopupMenuItem::separator(",
    "PopupMenuItem::link(",
    ".menu_with_",
    ".menu_element",
    ".submenu_with_icon(",
    ".scrollable(",
];

/// Where in `source` (the file `name`) a menu is built past
/// [`crate::menu`]: `name:line: call`. Only the code before the file's own
/// tests counts.
#[must_use]
pub fn foreign_menus(name: &str, source: &str) -> Vec<String> {
    calls_in(name, source, &FOREIGN_MENUS)
}

/// [`foreign_menus`] in every `.rs` file under `dir`, but the menu parts
/// and this scan, which name the calls.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn foreign_menus_under(dir: &Path) -> std::io::Result<Vec<String>> {
    scan_under(
        dir,
        &["snapshots"],
        &[
            "ensemblr-ui/src/menu.rs",
            "ensemblr-ui/src/menu_fit.rs",
            "ensemblr-ui/src/source_scan.rs",
            "tests.rs",
        ],
        &foreign_menus,
    )
}

/// The calls that open, close or answer a dialog past [`crate::dialog`],
/// which alone knows which dialog is on top and whether it may be pressed.
const FOREIGN_DIALOGS: [&str; 6] = [
    ".open_dialog(",
    ".open_alert_dialog(",
    ".close_button(",
    ".close_dialog(",
    ".close_all_dialogs(",
    ".on_ok(",
];

/// Where in `source` (the file `name`) a dialog is handled past
/// [`crate::dialog`]: `name:line: call`. Only the code before the file's
/// own tests counts.
#[must_use]
pub fn foreign_dialogs(name: &str, source: &str) -> Vec<String> {
    calls_in(name, source, &FOREIGN_DIALOGS)
}

/// [`foreign_dialogs`] in every `.rs` file under `dir`, but the shell and
/// this scan, which name the calls, and snapshot scenes and tests.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn foreign_dialogs_under(dir: &Path) -> std::io::Result<Vec<String>> {
    scan_under(
        dir,
        &["snapshots", "tests"],
        &[
            "ensemblr-ui/src/dialog/opening.rs",
            "ensemblr-ui/src/source_scan.rs",
            "tests.rs",
        ],
        &foreign_dialogs,
    )
}

/// Words a button keeps capitalised mid-label in both apps: names of
/// products, platforms and keys. Each app adds its glossary's terms.
pub const PROPER: [&str; 27] = [
    "AFK",
    "Anthropic",
    "Claude",
    "Code",
    "Codex",
    "Concierge",
    "Console",
    "Ctrl",
    "Diagnostics",
    "Ensemblr",
    "Enter",
    "Esc",
    "Finder",
    "Git",
    "GitHub",
    "Homebrew",
    "Infisical",
    "Linear",
    "Linux",
    "Mac",
    "Markdown",
    "Mode",
    "OK",
    "Pi",
    "Plan",
    "Sync",
    "Terminal",
];

/// The words of every term `glossary` (a `GLOSSARY.md`) defines, as it
/// spells them: a button keeps them capitalised.
///
/// # Errors
///
/// When the file can't be read.
pub fn glossary_words(glossary: &Path) -> std::io::Result<Vec<String>> {
    let text = std::fs::read_to_string(glossary)?;
    Ok(text
        .lines()
        .filter_map(|line| line.strip_prefix("**")?.split_once("**:"))
        .flat_map(|(term, _)| {
            term.split([' ', '/'])
                .map(|word| word.trim_matches(['(', ')']).to_owned())
                .collect::<Vec<_>>()
        })
        .filter(|word| !word.is_empty())
        .collect())
}

/// The arguments of every `.label(..)` in the chain that starts at `at`.
fn labels(code: &str, at: usize) -> Vec<&str> {
    let bytes = code.as_bytes();
    let mut depth = 0usize;
    let mut i = at;
    let mut found = Vec::new();
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let rest = next_link(&code[i + 1..]);
                    let Some(next) = rest.strip_prefix('.') else {
                        break;
                    };
                    let end = next
                        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .unwrap_or(next.len());
                    let open = code.len() - next.len() + end;
                    if !next[end..].starts_with('(') {
                        break;
                    }
                    if next.starts_with("label(") {
                        found.extend(argument(code, open));
                    }
                    i = open;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    found
}

/// The argument of the call whose `(` is at `open`.
fn argument(code: &str, open: usize) -> Option<&str> {
    let mut depth = 0usize;
    for (offset, byte) in code.as_bytes()[open..].iter().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(code[open + 1..open + offset].trim());
                }
            }
            _ => {}
        }
    }
    None
}

/// What each `crate::strings` module a file names is called in it: the
/// alias, and the module's path under `strings/`.
fn string_modules(code: &str) -> Vec<(String, Vec<String>)> {
    let mut found = Vec::new();
    for (at, _) in code.match_indices("use crate::strings") {
        let Some(end) = code[at..].find(';') else {
            continue;
        };
        let rest = &code[at + "use crate::strings".len()..at + end];
        let (prefix, items) = match rest.split_once('{') {
            Some((prefix, items)) => (prefix, items.trim_end_matches('}').split(',').collect()),
            None => ("", vec![rest]),
        };
        let segments = |path: &str| -> Vec<String> {
            path.split("::")
                .map(str::trim)
                .filter(|segment| !segment.is_empty())
                .map(str::to_owned)
                .collect()
        };
        for item in items {
            let (path, alias) = match item.split_once(" as ") {
                Some((path, alias)) => (path, Some(alias.trim())),
                None => (item, None),
            };
            let path = [segments(prefix), segments(path)].concat();
            let alias = alias.map(str::to_owned).or_else(|| path.last().cloned());
            if let Some(alias) = alias.filter(|alias| !alias.is_empty()) {
                found.push((alias, path));
            }
        }
    }
    found
}

/// The text of the `&str` constant `name` in the strings module `path`.
fn constant(strings: &Path, path: &[String], name: &str) -> Option<String> {
    let file = path
        .iter()
        .fold(strings.to_path_buf(), |dir, segment| dir.join(segment));
    let text = std::fs::read_to_string(file.with_extension("rs"))
        .or_else(|_| std::fs::read_to_string(file.join("mod.rs")))
        .ok()?;
    let start = text.find(&format!("const {name}: &str"))?;
    let quoted = &text[start..];
    let open = quoted.find('"')? + 1;
    let close = quoted[open..].find('"')?;
    Some(quoted[open..open + close].to_owned())
}

/// What `argument` says, when it is a literal or a constant of a strings
/// module the file names.
fn label_text(
    argument: &str,
    modules: &[(String, Vec<String>)],
    strings: Option<&Path>,
) -> Option<String> {
    let argument = argument.trim_end_matches(".into()");
    if let Some(literal) = argument.strip_prefix('"') {
        return literal.split('"').next().map(str::to_owned);
    }
    let (alias, name) = argument.split_once("::")?;
    let constant_name = name
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    if !constant_name {
        return None;
    }
    let (_, path) = modules.iter().find(|(known, _)| known == alias)?;
    constant(strings?, path, name)
}

/// Where in `source` (the file `name`) a `Button`'s label isn't in
/// sentence case: `name:line: label`. Literal labels count, and constants
/// of `strings` modules the file names; `proper` words stay capitalised.
#[must_use]
pub fn capitalised_buttons(
    name: &str,
    source: &str,
    strings: Option<&Path>,
    proper: &[&str],
) -> Vec<String> {
    let code = code_of(source);
    let modules = string_modules(code);
    code.match_indices("Button::new(")
        .flat_map(|(at, _)| {
            labels(code, at)
                .into_iter()
                .filter_map(|argument| label_text(argument, &modules, strings))
                .filter(|label| !crate::menu::is_sentence_case(label, proper))
                .map(move |label| format!("{name}:{}: {label}", code[..at].lines().count()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// [`capitalised_buttons`] in every `.rs` file under `dir`, but snapshot
/// scenes and tests.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn capitalised_buttons_under(
    dir: &Path,
    strings: Option<&Path>,
    proper: &[&str],
) -> std::io::Result<Vec<String>> {
    scan_under(
        dir,
        &["snapshots", "tests"],
        &["tests.rs"],
        &|name, source| capitalised_buttons(name, source, strings, proper),
    )
}

/// Where in `source` (the file `name`) a plain `Button` shows the refresh
/// icon: `name:line`. Every refresh button is a [`crate::refresh::Refresh`],
/// whose own icon turns while its work runs. A plain one never turns, or,
/// made `loading`, swaps the icon for a spinner. Only the code before the
/// file's own tests counts.
#[must_use]
pub fn plain_refreshes(name: &str, source: &str) -> Vec<String> {
    let code = code_of(source);
    code.match_indices("Button::new(")
        .filter_map(|(at, _)| {
            let (_, end) = chain_to(code, at);
            code[at..end]
                .contains("IconName::RefreshCw")
                .then(|| format!("{name}:{}", code[..at].lines().count()))
        })
        .collect()
}

/// [`plain_refreshes`] in every `.rs` file under `dir`, but this scan,
/// which names the calls.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn plain_refreshes_under(dir: &Path) -> std::io::Result<Vec<String>> {
    scan_under(
        dir,
        &[],
        &["ensemblr-ui/src/source_scan.rs"],
        &plain_refreshes,
    )
}

/// Theme colours that are a state's fill only in someone's view: each
/// state comes from [`crate::state`] instead. The sidebar's accent counts
/// but its foreground doesn't.
const AD_HOC_FILLS: [&str; 6] = [
    "list_hover",
    "list_active",
    "secondary_hover",
    "table_hover",
    "table_active",
    "sidebar_accent",
];

/// The calls whose argument is a state's look: what an element shows under
/// the pointer, pressed, under a drag, and while it is selected.
const STATE_CALLS: [&str; 5] = [
    ".hover(",
    ".active(",
    ".group_hover(",
    ".group_active(",
    ".drag_over",
];

/// Words that name a selected state in a `.when(..)`'s condition.
const STATE_WORDS: [&str; 6] = ["selected", "active", "picked", "chosen", "current", "lit"];

/// What a fill from [`crate::state`] is written as, with the theme's two
/// names for its hover and selected fills.
const TOKENS: [&str; 5] = [
    "Fill::",
    "state::",
    "RowFill::",
    "theme::selected_fill(",
    "theme::hover_fill(",
];

/// What marks an expression as a colour of its own.
const COLOURS: [&str; 8] = [
    "theme", "tokens", "opacity(", "blend(", "hsla(", "Hsla {", "rgb(", "rgba(",
];

/// The end of the call whose `(` is at `open`: the index of its `)`.
fn close_of(code: &str, open: usize) -> usize {
    let mut depth = 0usize;
    for (at, byte) in code.bytes().enumerate().skip(open) {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at;
                }
            }
            _ => {}
        }
    }
    code.len()
}

/// The arguments of every `.bg(..)` in `region`.
fn fills_in(region: &str) -> Vec<&str> {
    region
        .match_indices(".bg(")
        .map(|(at, call)| {
            let open = at + call.len() - 1;
            region[open + 1..close_of(region, open)].trim()
        })
        .collect()
}

/// Whether `fill`, an expression in `code`, comes from [`crate::state`]: a
/// token, a local bound to one, or no colour of its own (a parameter). An
/// ink drawn as a mark, such as a checked box's accent or a tab's
/// underline, is no state's fill.
fn from_tokens(fill: &str, code: &str) -> bool {
    if TOKENS.iter().any(|token| fill.contains(token)) {
        return true;
    }
    if [".primary", ".foreground"]
        .iter()
        .any(|ink| fill.ends_with(ink))
    {
        return true;
    }
    let bare = !fill.is_empty() && fill.chars().all(|c| c.is_alphanumeric() || c == '_');
    if bare {
        let bound = code.match_indices("let ").find_map(|(at, _)| {
            let statement = &code[at..code[at..].find(';').map_or(code.len(), |end| at + end)];
            let names = statement.split('=').next().unwrap_or_default();
            names
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|name| name == fill)
                .then_some(statement)
        });
        return bound.is_none_or(|statement| {
            TOKENS.iter().any(|token| statement.contains(token))
                || !COLOURS.iter().any(|colour| statement.contains(colour))
        });
    }
    !COLOURS.iter().any(|colour| fill.contains(colour))
}

/// Where in `source` (the file `name`) a control takes a hover, pressed,
/// drag or selected fill from anything but [`crate::state`]: `name:line:
/// what`. Only the code before the file's own tests counts.
#[must_use]
pub fn ad_hoc_state_fills(name: &str, source: &str) -> Vec<String> {
    let code = code_of(source);
    let line = |at: usize| code[..at].lines().count().max(1);
    let mut found = std::collections::BTreeMap::new();
    for fill in AD_HOC_FILLS {
        for (at, _) in code.match_indices(fill) {
            let joined =
                code[at + fill.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_');
            if !joined {
                found.entry(line(at)).or_insert_with(|| fill.to_owned());
            }
        }
    }
    let whens = code.match_indices(".when(").filter(|(at, _)| {
        let condition = &code[at + 6..];
        let condition = &condition[..condition.find(',').unwrap_or(condition.len())];
        STATE_WORDS.iter().any(|word| condition.contains(word))
    });
    let calls = STATE_CALLS
        .iter()
        .flat_map(|call| code.match_indices(call))
        .chain(whens);
    for (at, _) in calls {
        let Some(open) = code[at..].find('(').map(|open| at + open) else {
            continue;
        };
        let argument = &code[open + 1..close_of(code, open)];
        let closure = argument.trim_start().starts_with('|') || argument.contains("move |");
        let mut fills = fills_in(argument);
        if !closure && !argument.contains(',') {
            fills.push(argument.trim());
        }
        for fill in fills {
            if !from_tokens(fill, code) {
                found.entry(line(at)).or_insert_with(|| fill.to_owned());
            }
        }
    }
    found
        .into_iter()
        .map(|(line, what)| format!("{name}:{line}: {what}"))
        .collect()
}

/// [`ad_hoc_state_fills`] in every `.rs` file under `dir`, but those that
/// define the fills, the raised control (a step of its own fill, as the
/// search box it matches takes one), the dock's grip (its ink darkens, it
/// takes no fill), the scans, and the snapshot scenes and tests, which may
/// draw a state by hand to show it.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn ad_hoc_state_fills_under(dir: &Path) -> std::io::Result<Vec<String>> {
    const EXEMPT: [&str; 7] = [
        "ensemblr-ui/src/state.rs",
        "ensemblr-ui/src/theme.rs",
        "ensemblr-ui/src/row_fill.rs",
        "ensemblr-ui/src/chrome.rs",
        "ensemblr-app/src/ui/main_window/panels.rs",
        "source_scan.rs",
        "tests.rs",
    ];
    scan_under(
        dir,
        &["snapshots", "tests", "target", "theme"],
        &EXEMPT,
        &ad_hoc_state_fills,
    )
}

/// Every string literal in `code`, with the line it starts on: plain and
/// raw strings, past comments, char literals and lifetimes. A `\n` escape
/// reads as a line break and a `\` at a line's end joins the next line, as
/// the compiler reads them; other escapes keep their character.
#[must_use]
pub fn string_literals(code: &str) -> Vec<(usize, String)> {
    let mut scan = Literals {
        chars: code.chars().collect(),
        i: 0,
        line: 1,
        found: Vec::new(),
    };
    while scan.i < scan.chars.len() {
        scan.step();
    }
    scan.found
}

/// [`string_literals`]' place in the code it reads.
struct Literals {
    chars: Vec<char>,
    i: usize,
    line: usize,
    found: Vec<(usize, String)>,
}

impl Literals {
    /// The character at `k`, `\0` past the end.
    fn at(&self, k: usize) -> char {
        self.chars.get(k).copied().unwrap_or('\0')
    }

    /// Reads past one character, comment or literal.
    fn step(&mut self) {
        let (c, next) = (self.at(self.i), self.at(self.i + 1));
        let after_ident = self
            .i
            .checked_sub(1)
            .is_some_and(|before| matches!(self.at(before), c if c.is_alphanumeric() || c == '_'));
        match c {
            '\n' => {
                self.line += 1;
                self.i += 1;
            }
            '/' if next == '/' => self.line_comment(),
            '/' if next == '*' => self.block_comment(),
            '\'' => self.char_or_lifetime(),
            'r' if matches!(next, '"' | '#') && !after_ident => self.raw_string(),
            '"' => self.plain_string(),
            _ => self.i += 1,
        }
    }

    fn line_comment(&mut self) {
        while self.i < self.chars.len() && self.at(self.i) != '\n' {
            self.i += 1;
        }
    }

    fn block_comment(&mut self) {
        self.i += 2;
        while self.i < self.chars.len() && !(self.at(self.i) == '*' && self.at(self.i + 1) == '/') {
            self.line += usize::from(self.at(self.i) == '\n');
            self.i += 1;
        }
        self.i += 2;
    }

    /// A char literal is two or three wide unescaped; a lifetime isn't closed.
    fn char_or_lifetime(&mut self) {
        let i = self.i;
        self.i += match (self.at(i + 1), self.at(i + 2)) {
            ('\\', _) => (i + 2..self.chars.len())
                .find(|&end| self.at(end) == '\'')
                .map_or(1, |end| end - i + 1),
            (_, '\'') => 3,
            _ => 1,
        };
    }

    fn raw_string(&mut self) {
        let i = self.i;
        let hashes = (i + 1..self.chars.len())
            .take_while(|&k| self.at(k) == '#')
            .count();
        let open = i + 1 + hashes;
        if self.at(open) != '"' {
            self.i += 1;
            return;
        }
        let close = (open + 1..self.chars.len())
            .find(|&k| self.at(k) == '"' && (1..=hashes).all(|h| self.at(k + h) == '#'))
            .unwrap_or(self.chars.len());
        let text: String = self
            .chars
            .get(open + 1..close)
            .unwrap_or_default()
            .iter()
            .collect();
        self.found.push((self.line, text.clone()));
        self.line += text.matches('\n').count();
        self.i = close + 1 + hashes;
    }

    fn plain_string(&mut self) {
        let start = self.line;
        let mut text = String::new();
        self.i += 1;
        while self.i < self.chars.len() && self.at(self.i) != '"' {
            let c = self.at(self.i);
            if c != '\\' {
                self.line += usize::from(c == '\n');
                text.push(c);
                self.i += 1;
                continue;
            }
            match self.at(self.i + 1) {
                '\n' => {
                    self.line += 1;
                    self.i += 2;
                    while self.at(self.i).is_whitespace() {
                        self.line += usize::from(self.at(self.i) == '\n');
                        self.i += 1;
                    }
                    continue;
                }
                'n' => text.push('\n'),
                other => text.push(other),
            }
            self.i += 2;
        }
        self.found.push((start, text));
        self.i += 1;
    }
}

/// The `terms` (a glossary's, as it capitalises them) that `text` writes in
/// lower case, singular or plural, as words of its own: not inside another
/// word, a `{placeholder}`, a path or a flag.
#[must_use]
pub fn lowercased_terms<'t>(text: &str, terms: &[&'t str]) -> Vec<&'t str> {
    let outside = |c: Option<char>| {
        c.is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '{' | '}' | '-' | '/' | '.')))
    };
    terms
        .iter()
        .filter(|term| {
            let lower = term.to_lowercase();
            lower != **term
                && text.match_indices(&lower).any(|(at, _)| {
                    let rest = &text[at + lower.len()..];
                    let rest = rest
                        .strip_prefix("es")
                        .filter(|_| lower.ends_with('s'))
                        .or_else(|| rest.strip_prefix('s'))
                        .unwrap_or(rest);
                    // A sentence's full stop may follow; a file's extension may not.
                    let next = rest.chars().next();
                    let after = rest.strip_prefix('.').map_or(next, |more| {
                        more.chars().next().filter(|c| c.is_alphanumeric())
                    });
                    outside(text[..at].chars().next_back()) && outside(after)
                })
        })
        .copied()
        .collect()
}

#[cfg(test)]
mod tests;
