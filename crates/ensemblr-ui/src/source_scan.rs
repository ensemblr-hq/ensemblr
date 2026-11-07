//! Scans of view source. One finds a frame on a scroller. gpui-component's
//! `overflow_*_scrollbar()` makes its element the content that scrolls and
//! lifts only its size onto the box that stays put, so a border,
//! background, corner or shadow on that element scrolls away with what is
//! in it. The frame goes on a box around the scroller instead.
//!
//! The other finds a tooltip that isn't [`crate::tooltip`]'s: a `Button`'s
//! own `.tooltip(..)` or gpui-component's `Tooltip`, which has no width
//! limit and runs off the window.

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
    methods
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        foreign_dialogs, foreign_dialogs_under, foreign_menus, foreign_menus_under, foreign_tooltips, foreign_tooltips_under,
        framed_scrollers, framed_scrollers_under,
    };

    #[test]
    fn a_menu_on_the_plain_scroll_flag_is_found() {
        let source = "fn items(menu: PopupMenu) {\n    menu.min_w(px(200.))\n        .scrollable(true)\n}\n";
        assert_eq!(foreign_menus("m.rs", source), ["m.rs:3: .scrollable("]);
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
