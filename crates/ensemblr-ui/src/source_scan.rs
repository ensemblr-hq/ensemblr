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

use std::path::Path;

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
                    let rest = code[i + 1..].trim_start();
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

/// Where in `source` (the file `name`) an element both scrolls through
/// gpui-component and draws a frame: `name:line`. Only the code before the
/// file's own tests counts.
#[must_use]
pub fn framed_scrollers(name: &str, source: &str) -> Vec<String> {
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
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
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(framed_scrollers_under(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let source = std::fs::read_to_string(&path)?;
            found.extend(framed_scrollers(&path.display().to_string(), &source));
        }
    }
    Ok(found)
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
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
    FOREIGN_TOOLTIPS
        .iter()
        .flat_map(|call| {
            code.match_indices(call)
                .map(move |(at, _)| format!("{name}:{}: {call}", code[..at].lines().count()))
        })
        .collect()
}

/// [`foreign_tooltips`] in every `.rs` file under `dir`, but the tooltip
/// part and this scan, which name the calls.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn foreign_tooltips_under(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(foreign_tooltips_under(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path.ends_with("ensemblr-ui/src/tooltip.rs")
            && !path.ends_with("ensemblr-ui/src/source_scan.rs")
        {
            let source = std::fs::read_to_string(&path)?;
            found.extend(foreign_tooltips(&path.display().to_string(), &source));
        }
    }
    Ok(found)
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
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
    FOREIGN_MENUS
        .iter()
        .flat_map(|call| {
            code.match_indices(call)
                .map(move |(at, _)| format!("{name}:{}: {call}", code[..at].lines().count()))
        })
        .collect()
}

/// [`foreign_menus`] in every `.rs` file under `dir`, but the menu parts
/// and this scan, which name the calls.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn foreign_menus_under(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if !path.ends_with("snapshots") {
                found.extend(foreign_menus_under(&path)?);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path.ends_with("ensemblr-ui/src/menu.rs")
            && !path.ends_with("ensemblr-ui/src/menu_fit.rs")
            && !path.ends_with("ensemblr-ui/src/source_scan.rs")
            && !path.ends_with("tests.rs")
        {
            let source = std::fs::read_to_string(&path)?;
            found.extend(foreign_menus(&path.display().to_string(), &source));
        }
    }
    Ok(found)
}

/// The calls that open a dialog past [`crate::dialog`]'s shell, which sets
/// its width, inset, surface and close × by its kind.
const FOREIGN_DIALOGS: [&str; 3] = [".open_dialog(", ".open_alert_dialog(", ".close_button("];

/// Where in `source` (the file `name`) a dialog opens past
/// [`crate::dialog`]: `name:line: call`. Only the code before the file's
/// own tests counts.
#[must_use]
pub fn foreign_dialogs(name: &str, source: &str) -> Vec<String> {
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
    FOREIGN_DIALOGS
        .iter()
        .flat_map(|call| {
            code.match_indices(call)
                .map(move |(at, _)| format!("{name}:{}: {call}", code[..at].lines().count()))
        })
        .collect()
}

/// [`foreign_dialogs`] in every `.rs` file under `dir`, but the shell and
/// this scan, which name the calls, and snapshot scenes and tests.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn foreign_dialogs_under(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if !path.ends_with("snapshots") && !path.ends_with("tests") {
                found.extend(foreign_dialogs_under(&path)?);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path.ends_with("ensemblr-ui/src/dialog.rs")
            && !path.ends_with("ensemblr-ui/src/source_scan.rs")
            && !path.ends_with("tests.rs")
        {
            let source = std::fs::read_to_string(&path)?;
            found.extend(foreign_dialogs(&path.display().to_string(), &source));
        }
    }
    Ok(found)
}

/// Words a button keeps capitalised mid-label in both apps: names of
/// products, platforms and keys. Each app adds its glossary's terms.
pub const PROPER: [&str; 26] = [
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
                    let rest = code[i + 1..].trim_start();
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
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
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
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if !path.ends_with("snapshots") && !path.ends_with("tests") {
                found.extend(capitalised_buttons_under(&path, strings, proper)?);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") && !path.ends_with("tests.rs") {
            let source = std::fs::read_to_string(&path)?;
            found.extend(capitalised_buttons(
                &path.display().to_string(),
                &source,
                strings,
                proper,
            ));
        }
    }
    Ok(found)
}

/// Where in `source` (the file `name`) a button with the refresh icon is
/// made `loading`, which swaps the icon for a spinner: `name:line`. Only
/// the code before the file's own tests counts.
#[must_use]
pub fn spinner_refreshes(name: &str, source: &str) -> Vec<String> {
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
    code.match_indices("Button::new(")
        .filter_map(|(at, _)| {
            let (methods, end) = chain_to(code, at);
            (methods.contains(&"loading") && code[at..end].contains("RefreshCw"))
                .then(|| format!("{name}:{}", code[..at].lines().count()))
        })
        .collect()
}

/// [`spinner_refreshes`] in every `.rs` file under `dir`, but this scan,
/// which names the calls.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn spinner_refreshes_under(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(spinner_refreshes_under(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path.ends_with("ensemblr-ui/src/source_scan.rs")
        {
            let source = std::fs::read_to_string(&path)?;
            found.extend(spinner_refreshes(&path.display().to_string(), &source));
        }
    }
    Ok(found)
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
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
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
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let skipped = ["snapshots", "tests", "target", "theme"]
            .iter()
            .any(|folder| path.ends_with(folder));
        if path.is_dir() && !skipped {
            found.extend(ad_hoc_state_fills_under(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !EXEMPT.iter().any(|end| path.ends_with(end))
        {
            let source = std::fs::read_to_string(&path)?;
            found.extend(ad_hoc_state_fills(&path.display().to_string(), &source));
        }
    }
    Ok(found)
}

/// Every string literal in `code`, with the line it starts on: plain and
/// raw strings, past comments, char literals and lifetimes. A `\n` escape
/// reads as a line break and a `\` at a line's end joins the next line, as
/// the compiler reads them; other escapes keep their character.
#[must_use]
pub fn string_literals(code: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = code.chars().collect();
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == '/' && at(i + 1) == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == '*' {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && at(i + 1) == '/') {
                line += usize::from(chars[i] == '\n');
                i += 1;
            }
            i += 2;
        } else if c == '\'' {
            // A char literal is two or three wide unescaped; a lifetime isn't closed.
            i += match (at(i + 1), at(i + 2)) {
                ('\\', _) => (i + 2..chars.len())
                    .find(|&end| chars[end] == '\'')
                    .map_or(1, |end| end - i + 1),
                (_, '\'') => 3,
                _ => 1,
            };
        } else if c == 'r' && matches!(at(i + 1), '"' | '#') && (i == 0 || !ident(chars[i - 1])) {
            let hashes = (i + 1..chars.len())
                .take_while(|&k| chars[k] == '#')
                .count();
            let open = i + 1 + hashes;
            if at(open) != '"' {
                i += 1;
                continue;
            }
            let close = (open + 1..chars.len())
                .find(|&k| chars[k] == '"' && (1..=hashes).all(|h| at(k + h) == '#'));
            let close = close.unwrap_or(chars.len());
            let text: String = chars[open + 1..close].iter().collect();
            let start = line;
            line += text.matches('\n').count();
            found.push((start, text));
            i = close + 1 + hashes;
        } else if c == '"' {
            let start = line;
            let mut text = String::new();
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    match at(i + 1) {
                        '\n' => {
                            line += 1;
                            i += 2;
                            while at(i).is_whitespace() {
                                line += usize::from(at(i) == '\n');
                                i += 1;
                            }
                            continue;
                        }
                        'n' => text.push('\n'),
                        other => text.push(other),
                    }
                    i += 2;
                } else {
                    line += usize::from(chars[i] == '\n');
                    text.push(chars[i]);
                    i += 1;
                }
            }
            found.push((start, text));
            i += 1;
        } else {
            i += 1;
        }
    }
    found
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
mod tests {
    use std::path::Path;

    use super::{
        PROPER, ad_hoc_state_fills, ad_hoc_state_fills_under, capitalised_buttons,
        capitalised_buttons_under, foreign_dialogs, foreign_dialogs_under, foreign_menus,
        foreign_menus_under, foreign_tooltips, foreign_tooltips_under, framed_scrollers,
        framed_scrollers_under, glossary_words, spinner_refreshes, spinner_refreshes_under,
    };

    #[test]
    fn a_refresh_made_loading_is_found_and_a_loading_save_is_not() {
        let source = "fn bar() {\n    Button::new(\"save\").icon(IconName::Check).loading(saving);\n    Button::new(\"refresh\")\n        .icon(IconName::RefreshCw)\n        .loading(busy)\n}\n";
        assert_eq!(spinner_refreshes("bar.rs", source), ["bar.rs:3"]);
    }

    /// The public side's views; Concierge's run the same scan in its tests.
    #[test]
    fn no_refresh_button_swaps_its_icon_for_a_spinner() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = Vec::new();
        for dir in ["crates", "apps/ensemblr/crates"] {
            found.extend(spinner_refreshes_under(&root.join(dir)).unwrap());
        }
        assert!(
            found.is_empty(),
            "`.loading(..)` swaps the refresh icon for a spinner; use \
             ensemblr_ui::refresh::Refresh, which turns the icon:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn a_menu_on_the_plain_scroll_flag_is_found() {
        let source =
            "fn items(menu: PopupMenu) {\n    menu.min_w(px(200.))\n        .scrollable(true)\n}\n";
        assert_eq!(foreign_menus("m.rs", source), ["m.rs:3: .scrollable("]);
    }

    #[test]
    fn literals_are_read_past_comments_chars_and_lifetimes() {
        let source = "// \"not this\"\nfn f<'a>(c: char) -> &'a str {\n    let q = '\"';\n    if c == '\\'' { r#\"raw \"one\"\"# } else { \"two \\\n        lines\" }\n}\n";
        assert_eq!(
            super::string_literals(source),
            [(4, "raw \"one\"".to_owned()), (4, "two lines".to_owned())]
        );
    }

    #[test]
    fn a_lowercased_glossary_term_is_found_but_not_inside_a_word_or_path() {
        let terms = ["Workspace", "Chat tab", "Harness", "Plan Mode"];
        assert_eq!(
            super::lowercased_terms("Rename workspace", &terms),
            ["Workspace"]
        );
        assert_eq!(
            super::lowercased_terms("Two chat tabs and two harnesses.", &terms),
            ["Chat tab", "Harness"]
        );
        assert_eq!(
            super::lowercased_terms("Open this Workspace in plan mode", &terms),
            ["Plan Mode"]
        );
        for fine in [
            "{workspace} is busy",
            "workspaces.json",
            "~/workspace/x",
            "--workspace",
            "Workspace trusted",
        ] {
            assert!(super::lowercased_terms(fine, &terms).is_empty(), "{fine}");
        }
    }

    #[test]
    fn a_title_case_button_is_found_and_a_sentence_case_one_is_not() {
        let source = "fn b() {\n    Button::new(\"add\")\n        .label(\"Add Machine Identity\")\n        .outline();\n    Button::new(\"copy\").label(\"Copy path\");\n    Button::new(\"gh\").label(\"Open in GitHub\");\n}\n";
        assert_eq!(
            capitalised_buttons("b.rs", source, None, &PROPER),
            ["b.rs:2: Add Machine Identity"]
        );
    }

    #[test]
    fn a_label_from_a_strings_module_is_read_through_its_alias() {
        let modules = super::string_modules(
            "use crate::strings::review::{checks as checks_words, dialogs as words, said};",
        );
        assert!(modules.contains(&(
            "words".to_owned(),
            vec!["review".to_owned(), "dialogs".to_owned()]
        )));
        assert!(modules.contains(&(
            "said".to_owned(),
            vec!["review".to_owned(), "said".to_owned()]
        )));
    }

    /// The public side's buttons say what they do in sentence case, as
    /// Concierge's do in its tests: only a glossary term or a product keeps
    /// its capitals.
    #[test]
    fn every_shared_or_ensemblr_button_is_in_sentence_case() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut proper: Vec<String> = PROPER.iter().map(|word| (*word).to_owned()).collect();
        proper.extend(glossary_words(&root.join("apps/ensemblr/GLOSSARY.md")).unwrap());
        proper.extend(glossary_words(&root.join("GLOSSARY.md")).unwrap());
        let proper: Vec<&str> = proper.iter().map(String::as_str).collect();
        let app = root.join("apps/ensemblr/crates/ensemblr-app/src");
        let mut found = capitalised_buttons_under(&root.join("crates"), None, &proper).unwrap();
        found.extend(capitalised_buttons_under(&app, Some(&app.join("strings")), &proper).unwrap());
        assert!(
            found.is_empty(),
            "buttons are in sentence case; keep a glossary term's capitals:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn a_dialog_opened_past_the_shell_is_found() {
        let source = "fn ask(window: &mut Window) {\n    window.open_dialog(cx, |d, _, _| d)\n}\n";
        assert_eq!(foreign_dialogs("d.rs", source), ["d.rs:2: .open_dialog("]);
    }

    /// The public side's dialogs; Concierge's run the same scan in its
    /// tests.
    #[test]
    fn every_shared_or_ensemblr_dialog_opens_through_the_shell() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = foreign_dialogs_under(&root.join("crates")).unwrap();
        found.extend(foreign_dialogs_under(&root.join("apps/ensemblr/crates")).unwrap());
        assert!(
            found.is_empty(),
            "open dialogs through ensemblr_ui::dialog::open or open_alert, which set the \
             width, inset, surface and the close × by the dialog's kind:\n{}",
            found.join("\n")
        );
    }

    /// The public side's menus; Concierge's run the same scan in its tests.
    #[test]
    fn every_shared_or_ensemblr_menu_is_built_from_menu_rows() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = foreign_menus_under(&root.join("crates")).unwrap();
        found.extend(foreign_menus_under(&root.join("apps/ensemblr/crates")).unwrap());
        assert!(
            found.is_empty(),
            "build menus from ensemblr_ui::menu's Row and Menu, which keep the icon slot, \
             the destructive look and menu_fit's scrolling:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn a_hover_fill_of_its_own_is_found() {
        let source = "fn row() {\n    div()\n        .hover(|style| style.bg(cx.theme().muted.opacity(0.5)))\n}\n";
        assert_eq!(
            ad_hoc_state_fills("row.rs", source),
            ["row.rs:3: cx.theme().muted.opacity(0.5)"]
        );
    }

    #[test]
    fn a_local_hover_fill_of_its_own_is_found() {
        let source = "fn row() {\n    let (hover, ink) = (theme.secondary, theme.foreground);\n    div().hover(move |style| style.bg(hover))\n}\n";
        assert_eq!(ad_hoc_state_fills("row.rs", source), ["row.rs:3: hover"]);
    }

    #[test]
    fn a_selected_fill_and_a_button_variants_of_their_own_are_found() {
        let source = "fn row() {\n    div().when(selected, |row| row.bg(cx.theme().secondary))\n}\nfn quiet() {\n    ButtonCustomVariant::new(cx)\n        .hover(theme.muted.opacity(0.5))\n}\nfn list() {\n    div().bg(cx.theme().list_active)\n}\n";
        assert_eq!(
            ad_hoc_state_fills("row.rs", source),
            [
                "row.rs:2: cx.theme().secondary",
                "row.rs:6: theme.muted.opacity(0.5)",
                "row.rs:9: list_active",
            ]
        );
    }

    #[test]
    fn the_state_tokens_are_not() {
        let source = "fn row() {\n    let hover = Fill::Hover.color(cx);\n    div()\n        .hover(move |style| style.bg(hover).text_color(ink))\n        .when(selected, |row| row.bg(Fill::Selected.color(cx)))\n        .group_hover(GROUP, |style| style.opacity(1.))\n        .bg(cx.theme().sidebar_accent_foreground)\n}\n";
        assert_eq!(ad_hoc_state_fills("row.rs", source), Vec::<String>::new());
    }

    /// The public side's views; Concierge's run the same scan in its tests.
    #[test]
    fn every_shared_or_ensemblr_state_fill_is_a_token() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = ad_hoc_state_fills_under(&root.join("crates")).unwrap();
        found.extend(ad_hoc_state_fills_under(&root.join("apps/ensemblr/crates")).unwrap());
        assert!(
            found.is_empty(),
            "a hover, pressed or selected fill of its own drifts from the other app's; \
             take it from ensemblr_ui::state:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn a_buttons_own_tooltip_is_found() {
        let source = "fn copy() {\n    Button::new(\"copy\")\n        .tooltip(\"Copy\")\n}\n";
        assert_eq!(
            foreign_tooltips("copy.rs", source),
            ["copy.rs:3: .tooltip("]
        );
    }

    #[test]
    fn a_tip_is_not() {
        let source = "fn copy() {\n    Button::new(\"copy\").tip(\"Copy\")\n}\n";
        assert_eq!(foreign_tooltips("copy.rs", source), Vec::<String>::new());
    }

    /// The public side's views; Concierge's run the same scan in its tests.
    #[test]
    fn every_shared_or_ensemblr_tooltip_is_a_tip() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = foreign_tooltips_under(&root.join("crates")).unwrap();
        found.extend(foreign_tooltips_under(&root.join("apps/ensemblr/crates")).unwrap());
        assert!(
            found.is_empty(),
            "a tooltip that isn't ensemblr_ui::tooltip's has no width limit and runs off \
             the window; use `.tip(..)`:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn a_border_on_the_scroller_is_found() {
        let source = "fn list() {\n    div()\n        .id(\"rows\")\n        .overflow_y_scrollbar()\n        .border_1()\n        .child(rows)\n}\n";
        assert_eq!(framed_scrollers("list.rs", source), ["list.rs:2"]);
    }

    #[test]
    fn a_frame_around_the_scroller_is_not() {
        let source = "fn list() {\n    div()\n        .rounded_lg()\n        .bg(muted)\n        .child(div().id(\"rows\").overflow_y_scrollbar().child(rows))\n}\n";
        assert_eq!(framed_scrollers("list.rs", source), Vec::<String>::new());
    }

    /// The public side's views: the shared crates and Ensemblr's own.
    /// Concierge's views run the same scan in its own tests.
    #[test]
    fn no_shared_or_ensemblr_view_frames_a_scroller() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = framed_scrollers_under(&root.join("crates")).unwrap();
        found.extend(framed_scrollers_under(&root.join("apps/ensemblr/crates")).unwrap());
        assert!(
            found.is_empty(),
            "a frame on a gpui-component scroller scrolls away with its content; \
             put it on a box around the scroller:\n{}",
            found.join("\n")
        );
    }
}
