use super::*;

/// One token over `range`.
fn one(range: Range<usize>) -> Vec<Range<usize>> {
    vec![range]
}

#[test]
fn a_token_in_the_words_becomes_a_chip_link_in_its_place() {
    let text = "look at .claude now";
    let marked = markdown(text, text, &one(8..15));
    assert_eq!(marked.markdown, "look at [\\.claude](ensemblr-chip:0) now");
    assert_eq!(marked.inline, [0]);
}

#[test]
fn words_without_tokens_read_as_verbatim_writes_them() {
    let text = "a *b* and https://example.com";
    assert_eq!(markdown(text, text, &[]).markdown, verbatim(text));
}

#[test]
fn a_token_show_more_hides_is_not_inline() {
    let full = "first .claude\nsecond notes.md";
    let shown = "first .claude";
    let marked = markdown(full, shown, &[6..13, 21..29]);
    assert_eq!(marked.inline, [0]);
    assert!(marked.markdown.ends_with("[\\.claude](ensemblr-chip:0)"));
}

/// No shape of words turns a prompt into a code block, so none keeps a
/// token's chip from showing.
#[test]
fn a_token_on_a_line_of_a_multi_line_prompt_is_a_chip_like_any_other() {
    let text = "at foo\n  in bar.rs\n  in baz";
    let marked = markdown(text, text, &one(12..18));
    assert_eq!(marked.inline, vec![0]);
    assert!(!marked.markdown.contains(|c| PRIVATE_USE.contains(&c)));
}

#[test]
fn a_token_the_cut_changed_is_not_inline() {
    let marked = markdown("one two three", "one tw…", &one(4..7));
    assert_eq!(marked.inline, Vec::<usize>::new());
    assert_eq!(marked.markdown, verbatim("one tw…"));
}

#[test]
fn private_use_characters_of_the_words_are_kept_beside_a_chip() {
    let words = "a \u{E000}b\u{E001} \u{E000} see @x";
    let start = words.find("@x").unwrap_or_default();
    let marked = markdown(words, words, &one(start..words.len()));
    assert!(
        marked
            .markdown
            .contains("a \u{E000}b\u{E001} \u{E000} see ")
    );
    assert_eq!(marked.inline, [0]);
}

#[test]
fn a_mark_typed_with_a_tokens_number_stays_beside_its_chip() {
    let words = "a \u{E000}0\u{E001} \u{E000}0\u{E000} @x";
    let start = words.find("@x").unwrap_or_default();
    let marked = markdown(words, words, &one(start..words.len()));
    assert!(
        marked
            .markdown
            .starts_with("a \u{E000}0\u{E001} \u{E000}0\u{E000} [")
    );
    assert_eq!(marked.inline, [0]);
}

#[test]
fn words_holding_every_private_use_character_still_mark_their_chips() {
    let words = format!("{} \u{E000}0\u{E000} @x", PRIVATE_USE.collect::<String>());
    let start = words.find("@x").unwrap_or_default();
    let marked = markdown(&words, &words, &one(start..words.len()));
    assert_eq!(marked.inline, [0]);
    assert_eq!(marked.markdown.matches(SCHEME).count(), 1);
    assert!(marked.markdown.contains(" \u{E000}0\u{E000} ["));
}
