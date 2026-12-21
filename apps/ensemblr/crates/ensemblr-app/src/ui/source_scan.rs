//! Tests that read Ensemblr's views: text is set through the shared type
//! ramp, spacing sits on the 4/8 scale, and the Main window's root reads at
//! the body step, so a new view can't bring back a size or a gap of its
//! own. Concierge's scan covers the shared crate; this one covers
//! Ensemblr's own views.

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

/// Ensemblr's views, each with its source before its own tests.
fn views() -> Vec<(String, String)> {
    code_under("src/ui")
}

/// Every source file under `dir`, a folder of this crate, each with its
/// source before its own tests.
fn code_under(dir: &str) -> Vec<(String, String)> {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir), &mut files);
    files
        .into_iter()
        .map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            let code = source
                .split("#[cfg(test)]")
                .next()
                .unwrap_or(&source)
                .to_owned();
            (file.display().to_string(), code)
        })
        .collect()
}

/// What writes a date or a time by hand: every one belongs to
/// `ensemblr_ui::clock`, which writes it the way the system does.
const HAND_WRITTEN_DATES: [&str; 5] = [
    ".format(\"%",
    ".format_localized(",
    "split('T')",
    "split_once('T')",
    "[..10]",
];

#[test]
fn every_date_comes_from_the_clock() {
    let found: Vec<String> = code_under("src")
        .into_iter()
        .flat_map(|(file, code)| {
            HAND_WRITTEN_DATES
                .iter()
                .flat_map(move |call| {
                    let file = file.clone();
                    code.match_indices(call)
                        .map(|(at, _)| format!("{file}:{}: {call}", code[..at].lines().count()))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        found.is_empty(),
        "a date or time written by hand; use ensemblr_ui::clock:\n{}",
        found.join("\n")
    );
}

/// Where a call from `banned` sits, but in a file ending with one of
/// `exempt`: `path:line: call`.
fn misses(banned: &[&str], exempt: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (file, code) in views() {
        if exempt.iter().any(|end| file.ends_with(end)) {
            continue;
        }
        for call in banned {
            for (at, _) in code.match_indices(call) {
                found.push(format!("{file}:{}: {call}", code[..at].lines().count()));
            }
        }
    }
    found
}

/// Text sizes, line heights and weights off the ramp: Concierge's list.
const OFF_THE_RAMP: [&str; 17] = [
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

/// The Project avatar's letter scales with the avatar, as a mark does.
const RAMP_EXEMPT: [&str; 1] = ["ui/avatar.rs"];

#[test]
fn every_text_is_set_on_the_type_ramp() {
    let misses = misses(&OFF_THE_RAMP, &RAMP_EXEMPT);
    assert!(
        misses.is_empty(),
        "text off the ramp:\n{}",
        misses.join("\n")
    );
}

/// Spacing helpers off the 4/8 scale (`_0p5` 2 px, `_1p5` 6, `_2p5` 10,
/// `_3p5` 14, `_5` 20), but the 2 px nudges that line an icon up with text.
fn off_the_scale() -> Vec<String> {
    const PROPS: [&str; 17] = [
        "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt", "mb", "ml", "mr", "gap",
        "gap_x", "gap_y",
    ];
    const STEPS: [&str; 5] = ["0p5", "1p5", "2p5", "3p5", "5"];
    const NUDGES: [&str; 2] = [".pt_0p5()", ".pr_0p5()"];
    PROPS
        .iter()
        .flat_map(|prop| STEPS.iter().map(move |step| format!(".{prop}_{step}()")))
        .filter(|call| !NUDGES.contains(&call.as_str()))
        .chain(
            ["2.", "6.", "10.", "14.", "18.", "20."]
                .iter()
                .map(|px| format!(".gap(px({px}))")),
        )
        .collect()
}

#[test]
fn every_padding_gap_and_margin_is_on_the_scale() {
    let banned = off_the_scale();
    let banned: Vec<&str> = banned.iter().map(String::as_str).collect();
    let misses = misses(&banned, &[]);
    assert!(
        misses.is_empty(),
        "spacing off the 4/8 scale:\n{}",
        misses.join("\n")
    );
}

/// What the views don't set reads at the root's size, which must be the
/// body step: the theme's own is the reading size.
#[test]
fn the_main_window_root_reads_at_the_body_step() {
    let code = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui/main_window.rs"),
    )
    .unwrap();
    let render = &code[code.find("impl Render for MainWindow").unwrap()..];
    let root = &render[render.find("let root = v_flex()").unwrap()..];
    let root = &root[..root.find(';').unwrap()];
    assert!(
        root.contains(".text_body()"),
        "the root sets no body step:\n{root}"
    );
}

/// A list row's height named with a number of its own, `path:line`, but
/// the composer's popup, whose 26 px rows are gpui-component's menu rows.
fn row_heights_off_the_scale() -> Vec<String> {
    let mut found = Vec::new();
    for (file, code) in views() {
        for (index, line) in code.lines().enumerate() {
            let line = line.trim_start();
            let named = line.starts_with("const ") || line.starts_with("pub(crate) const ");
            let row = line
                .split(':')
                .next()
                .and_then(|name| name.split_whitespace().last())
                .is_some_and(|name| {
                    name == "ROW" || name.ends_with("_ROW") || name.ends_with("ROW_HEIGHT")
                });
            let literal = line
                .split("f32 = ")
                .nth(1)
                .is_some_and(|value| value.starts_with(|c: char| c.is_ascii_digit()));
            if named && row && literal && !line.contains("POPUP_ROW") {
                found.push(format!("{file}:{}", index + 1));
            }
        }
    }
    found
}

#[test]
fn every_list_row_takes_a_height_from_the_row_scale() {
    let misses = row_heights_off_the_scale();
    assert!(
        misses.is_empty(),
        "a row height of its own; use ensemblr_ui::space::rows:\n{}",
        misses.join("\n")
    );
}

#[test]
fn the_scan_finds_a_size_and_a_gap_off_their_scales() {
    let code = "div().text_size(px(14.)).gap_1p5()";
    assert!(OFF_THE_RAMP.iter().any(|call| code.contains(call)));
    assert!(
        off_the_scale()
            .iter()
            .any(|call| code.contains(call.as_str()))
    );
}

/// Each `.line_clamp(..)` in `code` whose chain has no `.text_ellipsis()`
/// before its next child: the text would stop mid-word.
fn clamps_without_ellipsis(code: &str) -> Vec<usize> {
    code.match_indices(".line_clamp(")
        .filter(|(at, _)| {
            let rest = &code[*at..];
            let chain = rest
                .find(".child(")
                .or_else(|| rest.find(';'))
                .map_or(rest, |end| &rest[..end]);
            !chain.contains(".text_ellipsis()")
        })
        .map(|(at, _)| code[..at].lines().count())
        .collect()
}

#[test]
fn every_clamped_text_ends_with_an_ellipsis() {
    let misses: Vec<String> = views()
        .into_iter()
        .flat_map(|(file, code)| {
            clamps_without_ellipsis(&code)
                .into_iter()
                .map(move |line| format!("{file}:{line}"))
        })
        .collect();
    assert!(
        misses.is_empty(),
        "clamped text that stops mid-word; add .text_ellipsis():\n{}",
        misses.join("\n")
    );
}

#[test]
fn the_scan_finds_a_clamp_without_its_ellipsis() {
    assert_eq!(clamps_without_ellipsis("div().line_clamp(2).child(t)"), [1]);
    assert_eq!(
        clamps_without_ellipsis("div().line_clamp(2).text_ellipsis().child(t)"),
        Vec::<usize>::new()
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
    let misses = misses(&STATE_GLYPHS, &["status_mark.rs"]);
    assert!(
        misses.is_empty(),
        "a state mark drawn outside the shared part:\n{}",
        misses.join("\n")
    );
}

/// A command shows in `ensemblr_ui::commands`' boxes, never behind a text
/// Copy button or in a mono face a Fix view sets itself.
#[test]
fn every_command_is_in_a_shared_box() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found =
        ensemblr_ui::source_scan::hand_rolled_commands_under(&manifest.join("src")).unwrap();
    assert!(
        found.is_empty(),
        "a command is ensemblr_ui::parts::command_chip with its Copy icon inside, a code is \
         code_chip, a program's output output_box; no \"Copy command\" button, no mono face \
         of its own in a Fix view:\n{}",
        found.join("\n")
    );
}
