//! Tests that read the views' source: the type ramp, the spacing scale and
//! the icon sizes hold in Concierge's views and in the shared parts it draws
//! through, so a new view can't bring back a size of its own.

use std::path::{Path, PathBuf};

use ensemblr_ui::source_scan::chain;

/// Every `.rs` file under `dir`, but tests and snapshot scenes.
fn sources(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if !path.ends_with("snapshots") && !path.ends_with("tests") {
                sources(&path, into);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path.ends_with("tests.rs")
            && !path.ends_with("source_scan.rs")
        {
            into.push(path);
        }
    }
}

/// Concierge's views and the shared parts, each with its source.
pub(crate) fn views() -> Vec<(PathBuf, String)> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&manifest.join("src/ui"), &mut files);
    sources(
        &manifest.join("../../../../crates/ensemblr-ui/src"),
        &mut files,
    );
    files
        .into_iter()
        .map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            (file, source)
        })
        .collect()
}

/// Where in `views` a call from `banned` sits, but in a file whose path
/// ends with one of `exempt`: `path:line: call`.
fn misses(views: &[(PathBuf, String)], banned: &[&str], exempt: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (file, source) in views {
        let shown = file.display().to_string();
        if exempt.iter().any(|end| shown.ends_with(end)) {
            continue;
        }
        // Only the code before the file's own tests.
        let code = source.split("#[cfg(test)]").next().unwrap_or(source);
        for call in banned {
            for (at, _) in code.match_indices(call) {
                found.push(format!("{shown}:{}: {call}", code[..at].lines().count()));
            }
        }
    }
    found
}

/// Text sizes, line heights and weights off the ramp.
const OFF_THE_RAMP: [&str; 17] = [
    ".text_xs()",
    ".text_sm()",
    ".text_base()",
    ".text_lg()",
    ".text_xl()",
    ".text_2xl()",
    ".text_3xl()",
    ".text_size(",
    // Setting one; `window.line_height()` reads one.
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

/// Where a size off the ramp is right: the ramp itself; Markdown, whose
/// styles gpui-component takes in its own terms and whose table measures
/// what gpui-component draws; the window frame's title band, which is
/// chrome; and the box-drawing previews, whose lines touch.
const RAMP_EXEMPT: [&str; 5] = [
    "type_ramp.rs",
    "ensemblr-ui/src/markdown.rs",
    "ensemblr-ui/src/markdown/table/measure.rs",
    "ensemblr-ui/src/window_frame.rs",
    "ui/question/preview.rs",
];

#[test]
fn every_text_is_set_on_the_type_ramp() {
    let misses = misses(&views(), &OFF_THE_RAMP, &RAMP_EXEMPT);
    assert!(
        misses.is_empty(),
        "text off the ramp:\n{}",
        misses.join("\n")
    );
}

/// Spacing helpers off the 4/8 scale (`_0p5` is 2 px, `_1p5` 6, `_2p5` 10,
/// `_3p5` 14, `_5` 20), but the 2 px optical nudges that line an icon up
/// with text: a drop from the top and a shift from the right.
fn off_the_scale() -> Vec<String> {
    const PROPS: [&str; 17] = [
        "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt", "mb", "ml", "mr", "gap",
        "gap_x", "gap_y",
    ];
    const STEPS: [&str; 5] = ["0p5", "1p5", "2p5", "3p5", "5"];
    const NUDGES: [&str; 4] = [".pt_0p5()", ".mt_0p5()", ".pr_0p5()", ".mx_0p5()"];
    PROPS
        .iter()
        .flat_map(|prop| STEPS.iter().map(move |step| format!(".{prop}_{step}()")))
        .filter(|call| !NUDGES.contains(&call.as_str()))
        .collect()
}

/// Gaps written in px that are off the scale.
const OFF_SCALE_GAPS: [&str; 6] = [
    ".gap(px(2.",
    ".gap(px(6.",
    ".gap(px(10.",
    ".gap(px(14.",
    ".gap(px(18.",
    ".gap(px(20.",
];

/// The window frame's insets come from each platform's own chrome; the
/// storage bar's 2 px seams are drawn, not spacing.
const SCALE_EXEMPT: [&str; 2] = ["ensemblr-ui/src/window_frame.rs", "storage/totals.rs"];

#[test]
fn every_padding_gap_and_margin_is_on_the_scale() {
    let mut banned = off_the_scale();
    banned.extend(OFF_SCALE_GAPS.iter().map(|gap| (*gap).to_owned()));
    let banned: Vec<&str> = banned.iter().map(String::as_str).collect();
    let misses = misses(&views(), &banned, &SCALE_EXEMPT);
    assert!(
        misses.is_empty(),
        "spacing off the 4/8 scale:\n{}",
        misses.join("\n")
    );
}

/// The sizes an icon takes: gpui-component's steps, which are
/// `ensemblr_ui::icon_size`'s. A `.size(px(..))` of its own isn't one.
const ICON_SIZES: [&str; 4] = ["xsmall", "small", "medium", "large"];

/// Every `Icon::new(` in `views` with no size in its chain, but one a
/// function hands back for its caller to size (`=> Icon::new(` in a match
/// arm, or the function's tail).
fn unsized_icons(views: &[(PathBuf, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (file, source) in views {
        let code = source.split("#[cfg(test)]").next().unwrap_or(source);
        for (at, _) in code.match_indices("Icon::new(") {
            let before = code[..at].trim_end();
            // Handed back for the caller to size, or sized by the button
            // or the menu it goes on.
            let handed_back = before.ends_with("=>")
                || before.ends_with('{')
                || before.ends_with(".icon(")
                || before.ends_with("Some(");
            let methods = chain(code, at);
            if !handed_back && !methods.iter().any(|m| ICON_SIZES.contains(m)) {
                found.push(format!("{}:{}", file.display(), code[..at].lines().count()));
            }
        }
    }
    found
}

#[test]
fn every_icon_is_set_at_a_size_for_its_context() {
    let misses = unsized_icons(&views());
    assert!(
        misses.is_empty(),
        "icons with no size:\n{}",
        misses.join("\n")
    );
}

#[test]
fn no_view_frames_a_scroller() {
    let misses: Vec<String> = views()
        .iter()
        .flat_map(|(file, source)| {
            ensemblr_ui::source_scan::framed_scrollers(&file.display().to_string(), source)
        })
        .collect();
    assert!(
        misses.is_empty(),
        "a frame on a gpui-component scroller scrolls away with its content; \
         put it on a box around the scroller:\n{}",
        misses.join("\n")
    );
}

#[test]
fn every_tooltip_is_a_tip() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = ensemblr_ui::source_scan::foreign_tooltips_under(&manifest.join("src")).unwrap();
    assert!(
        found.is_empty(),
        "a tooltip that isn't ensemblr_ui::tooltip's has no width limit and runs off the \
         window; use `.tip(..)`:\n{}",
        found.join("\n")
    );
}

/// Every hover, pressed, drag and selected fill comes from
/// `ensemblr_ui::state`, which Ensemblr draws too, so the apps can't drift.
#[test]
fn every_state_fill_is_a_token() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = ensemblr_ui::source_scan::ad_hoc_state_fills_under(&manifest.join("src")).unwrap();
    assert!(
        found.is_empty(),
        "a hover, pressed or selected fill of its own drifts from Ensemblr's; take it \
         from ensemblr_ui::state:\n{}",
        found.join("\n")
    );
}

#[test]
fn no_refresh_button_swaps_its_icon_for_a_spinner() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = ensemblr_ui::source_scan::spinner_refreshes_under(&manifest.join("src")).unwrap();
    assert!(
        found.is_empty(),
        "`.loading(..)` swaps the refresh icon for a spinner; use \
         ensemblr_ui::refresh::Refresh, which turns the icon:\n{}",
        found.join("\n")
    );
}

/// The icons only a state mark draws (ADR 0138): a view that wants one
/// takes `ensemblr_ui::status_mark`, so no view draws a mark of its own.
const STATE_GLYPHS: [&str; 9] = [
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

#[test]
fn no_view_draws_a_state_mark_of_its_own() {
    let misses = misses(&views(), &STATE_GLYPHS, &["status_mark.rs", "assets.rs"]);
    assert!(
        misses.is_empty(),
        "a state mark drawn outside the shared part:\n{}",
        misses.join("\n")
    );
}

/// The Task list's rows and the Settings nav both draw the shared nav row,
/// so their spacing and fills can't drift from Ensemblr's.
#[test]
fn the_task_list_and_settings_nav_draw_the_shared_nav_row() {
    let row = include_str!("main_window/sidebar_row.rs");
    assert!(row.contains("nav_row::frame("));
    assert!(row.contains("nav_row::hover_bg("));
    let list = include_str!("main_window/task_rows.rs");
    assert!(list.contains("nav_row::list()"));
    let settings = include_str!("settings/view.rs");
    assert!(settings.contains("nav::item("));
}
