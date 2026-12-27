//! Tests that read Ensemblr's views: text is set through the shared type
//! ramp, spacing sits on the 4/8 scale, and the Main window's root reads at
//! the body step, so a new view can't bring back a size or a gap of its
//! own. Concierge's scan covers the shared crate; this one covers
//! Ensemblr's own views.

use std::path::Path;

use ensemblr_ui::source_scan::{
    OFF_THE_RAMP, STATE_GLYPHS, calls_in, code_of, off_scale_helpers, rust_files,
};

/// Ensemblr's views, each with its source before its own tests.
fn views() -> Vec<(String, String)> {
    code_under("src/ui")
}

/// Every source file under `dir`, a folder of this crate, but tests, snapshot
/// scenes and this scan, each with its source before its own tests.
fn code_under(dir: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    rust_files(
        &root,
        &["snapshots", "tests"],
        &["tests.rs", "source_scan.rs"],
    )
    .unwrap()
    .into_iter()
    .map(|file| {
        let source = std::fs::read_to_string(&file).unwrap();
        (file.display().to_string(), code_of(&source).to_owned())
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
fn a_view_is_read_past_a_gated_item_and_not_into_its_tests() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("view.rs"),
        "#[cfg(test)]\nconst SEEN: u8 = 0;\nfn view() { div().text_xs(); }\n\
         #[cfg(test)]\nmod tests {\n    fn hidden() { div().text_sm(); }\n}\n",
    )
    .unwrap();

    let found: Vec<String> = code_under(dir.path().to_str().unwrap())
        .into_iter()
        .flat_map(|(file, code)| calls_in(&file, &code, &OFF_THE_RAMP))
        .collect();

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].ends_with("view.rs:3: .text_xs()"), "{found:?}");
}

#[test]
fn every_date_comes_from_the_clock() {
    let found: Vec<String> = code_under("src")
        .into_iter()
        .flat_map(|(file, code)| calls_in(&file, &code, &HAND_WRITTEN_DATES))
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
    views()
        .into_iter()
        .filter(|(file, _)| !exempt.iter().any(|end| file.ends_with(end)))
        .flat_map(|(file, code)| calls_in(&file, &code, banned))
        .collect()
}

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

/// Spacing calls off the 4/8 scale, helpers and gaps written in px, but the
/// 2 px nudges that line an icon up with text.
fn off_the_scale() -> Vec<String> {
    let mut banned = off_scale_helpers(&[".pt_0p5()", ".pr_0p5()"]);
    banned.extend(
        ["2.", "6.", "10.", "14.", "18.", "20."]
            .iter()
            .map(|px| format!(".gap(px({px}))")),
    );
    banned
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
