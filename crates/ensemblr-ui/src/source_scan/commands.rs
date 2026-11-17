//! The scan for the command rule in [`crate::commands`]: a Fix view draws
//! a command only through the shared boxes. It is narrow on purpose, two
//! substring checks:
//!
//! - no string "Copy command", "Copy sign-in command" or "Copy code" in an
//!   app's views or strings: the Copy icon sits inside the box;
//! - no `mono_font_family` in the views that draw a Fix (`fix_controls`,
//!   `setup`, Concierge's `fix`): a command, a code or a program's output
//!   comes from [`crate::commands`]. Facts such as a version or a path
//!   stay in the views that show them, which this doesn't read.
use super::{calls_in, scan_under};
use std::path::Path;
/// The text of a Copy button the boxes replace.
const COPY_BUTTONS: [&str; 3] = [
    "\"Copy command\"",
    "\"Copy sign-in command\"",
    "\"Copy code\"",
];
/// The face a Fix view must not set itself.
const MONO: &str = "mono_font_family";
/// The views that draw a Fix, by the end of their path.
const FIX_VIEWS: [&str; 3] = ["ui/fix_controls.rs", "ui/setup.rs", "ui/fix.rs"];
/// Where in `source` (the file `name`) a Copy button's text is, or a Fix
/// view sets the mono face: `name:line: what`.
#[must_use]
pub fn hand_rolled_commands(name: &str, source: &str) -> Vec<String> {
    let mut found = calls_in(name, source, &COPY_BUTTONS);
    if FIX_VIEWS.iter().any(|end| name.ends_with(end)) {
        found.extend(calls_in(name, source, &[MONO]));
    }
    found
}
/// [`hand_rolled_commands`] in every `.rs` file under `dir`.
///
/// # Errors
///
/// When `dir` or a file in it can't be read.
pub fn hand_rolled_commands_under(dir: &Path) -> std::io::Result<Vec<String>> {
    scan_under(
        dir,
        &["snapshots", "tests"],
        &["tests.rs"],
        &hand_rolled_commands,
    )
}

#[cfg(test)]
mod tests {
    use super::hand_rolled_commands;

    #[test]
    fn a_copy_button_label_is_found_anywhere() {
        let source = "fn row() {\n    Button::new(\"c\").label(\"Copy command\")\n}\n";
        assert_eq!(
            hand_rolled_commands("ui/other.rs", source),
            ["ui/other.rs:2: \"Copy command\""]
        );
    }

    #[test]
    fn a_hand_set_mono_face_is_found_in_a_fix_view_only() {
        let source =
            "fn row(cx: &App) {\n    div().font_family(cx.theme().mono_font_family.clone())\n}\n";
        assert_eq!(
            hand_rolled_commands("src/ui/fix_controls.rs", source),
            ["src/ui/fix_controls.rs:2: mono_font_family"]
        );
        assert_eq!(
            hand_rolled_commands("src/ui/palette.rs", source),
            Vec::<String>::new()
        );
    }

    #[test]
    fn code_after_the_tests_marker_is_not_read() {
        let source = "fn a() {}\n#[cfg(test)]\nmod tests { const X: &str = \"Copy code\"; }\n";
        assert_eq!(
            hand_rolled_commands("ui/x.rs", source),
            Vec::<String>::new()
        );
    }
}
