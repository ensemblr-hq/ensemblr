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

#[test]
fn a_token_in_a_pasted_block_stays_its_text() {
    let text = "at foo\n  in bar.rs\n  in baz";
    let marked = markdown(text, text, &one(12..18));
    assert_eq!(marked.inline, Vec::<usize>::new());
    assert!(
        marked.markdown.contains("  in bar.rs"),
        "{}",
        marked.markdown
    );
    assert!(!marked.markdown.contains(OPEN));
}

#[test]
fn a_token_the_cut_changed_is_not_inline() {
    let marked = markdown("one two three", "one tw…", &one(4..7));
    assert_eq!(marked.inline, Vec::<usize>::new());
    assert_eq!(marked.markdown, verbatim("one tw…"));
}
