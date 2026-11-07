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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        ad_hoc_state_fills, ad_hoc_state_fills_under, foreign_tooltips, foreign_tooltips_under,
        framed_scrollers, framed_scrollers_under, spinner_refreshes, spinner_refreshes_under,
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
