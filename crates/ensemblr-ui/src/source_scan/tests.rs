use std::path::Path;

mod language;

use super::{
    PROPER, ad_hoc_state_fills, ad_hoc_state_fills_under, calls_in, capitalised_buttons,
    capitalised_buttons_under, clamps_without_ellipsis, foreign_dialogs, foreign_dialogs_under,
    foreign_menus, foreign_menus_under, foreign_tooltips, foreign_tooltips_under, framed_scrollers,
    framed_scrollers_under, glossary_words, plain_refreshes, plain_refreshes_under, rust_files,
};

#[test]
fn a_plain_button_with_the_refresh_icon_is_found_and_a_refresh_is_not() {
    let source = "fn bar() {\n    Button::new(\"save\").icon(IconName::Check).loading(saving);\n    Button::new(\"spins\")\n        .icon(IconName::RefreshCw)\n        .loading(busy);\n    Button::new(\"still\")\n        .ghost()\n        // a comment between links\n        .icon(IconName::RefreshCw);\n    Refresh::new(\"turns\", busy).map(|button| button.ghost());\n}\n";
    assert_eq!(plain_refreshes("bar.rs", source), ["bar.rs:3", "bar.rs:6"]);
}

/// The public side's views; Concierge's run the same scan in its tests.
#[test]
fn every_refresh_button_turns_its_icon() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    for dir in ["crates", "apps/ensemblr/crates"] {
        found.extend(plain_refreshes_under(&root.join(dir)).unwrap());
    }
    assert!(
        found.is_empty(),
        "a refresh button is ensemblr_ui::refresh::Refresh, whose icon turns \
             while its work runs; a plain Button's never turns, or `.loading(..)` \
             swaps it for a spinner:\n{}",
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
fn a_title_case_button_is_found_past_a_comment_in_its_chain() {
    let source = "fn b() {\n    Button::new(\"x\")\n        // why\n        .label(\"Delete Everything\");\n}\n";
    assert_eq!(
        capitalised_buttons("b.rs", source, None, &PROPER),
        ["b.rs:2: Delete Everything"]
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
    let source = "fn done(window: &mut Window) {\n    window.close_dialog(cx);\n}\n";
    assert_eq!(foreign_dialogs("d.rs", source), ["d.rs:2: .close_dialog("]);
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
        "open and close dialogs through ensemblr_ui::dialog (open, confirm, submit, \
             dismiss), which knows which dialog is on top:\n{}",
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

#[test]
fn code_after_a_test_module_in_a_file_of_its_own_is_scanned() {
    let source = "#[cfg(test)]\nmod tests;\n\nfn view() { Button::new(\"x\").tooltip(\"y\"); }\n#[cfg(test)]\n#[path = \"more.rs\"]\nmod more {\n    fn t() { a.tooltip(b); }\n}\n";
    assert_eq!(foreign_tooltips("a.rs", source), ["a.rs:4: .tooltip("]);
}

#[test]
fn a_banned_call_after_a_gated_item_or_an_outside_test_module_is_found() {
    let source = "#[cfg(test)]\nmod tests;\n#[cfg(test)]\nuse a::b;\n    .gap_1p5()\n\
                  #[cfg(test)]\nmod more {\n.gap_1p5()\n}\n";
    assert_eq!(
        calls_in("view.rs", source, &[".gap_1p5()"]),
        ["view.rs:5: .gap_1p5()"]
    );
}

#[test]
fn a_folder_that_isnt_there_fails_the_walk() {
    let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-folder");

    assert!(rust_files(&missing, &[], &[]).is_err());
}

#[test]
fn a_clamp_with_no_ellipsis_in_its_chain_is_found() {
    let source = "fn f() {\n    div().line_clamp(2).child(t);\n    note(d, cx)\n        .line_clamp(3)\n}\n\nfn g() {\n    div().line_clamp(2).text_ellipsis().child(t);\n    div()\n        .line_clamp(LINES)\n        // a comment between links\n        .text_ellipsis()\n}\n";
    assert_eq!(
        clamps_without_ellipsis("f.rs", source),
        ["f.rs:2", "f.rs:4"]
    );
}
