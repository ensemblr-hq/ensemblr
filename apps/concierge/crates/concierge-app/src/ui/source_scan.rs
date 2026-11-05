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
