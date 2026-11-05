//! Tests that read the views' source: the type ramp, the spacing scale and
//! the icon sizes hold in Concierge's views and in the shared parts it draws
//! through, so a new view can't bring back a size of its own.

use std::path::{Path, PathBuf};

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
