use super::*;

/// Returns the references of `text` as they were written: keys as keys,
/// pages as their addresses.
fn found(text: &str) -> Vec<String> {
    references(text)
        .into_iter()
        .map(|reference| match reference {
            Reference::Key(key) => key,
            Reference::Page(page) => page,
        })
        .collect()
}

const PAGE: &str = "https://linear.app/acme/issue/PS-1/fix-it";

#[test]
fn every_keyword_counts_in_any_case_with_a_colon_or_a_full_stop() {
    for keyword in [
        "close", "closes", "closed", "fix", "fixes", "fixed", "resolve", "resolves", "resolved",
    ] {
        assert_eq!(found(&format!("{keyword} PS-1")), ["PS-1"], "{keyword}");
        assert_eq!(
            found(&format!("{}: ps-1.", keyword.to_uppercase())),
            ["PS-1"]
        );
    }
}

#[test]
fn a_line_may_list_several_references() {
    assert_eq!(
        found("Closes PS-1, PS-2 and PS-3"),
        ["PS-1", "PS-2", "PS-3"]
    );
    assert_eq!(
        found("Closes PS-1, and PS-2 & PS-3."),
        ["PS-1", "PS-2", "PS-3"]
    );
    assert_eq!(found("Closes PS-1, closes PS-2"), ["PS-1", "PS-2"]);
}

#[test]
fn multi_byte_words_beside_a_mark_are_cut_whole() {
    assert_eq!(found("Closes: PS-1,PS-2"), ["PS-1", "PS-2"]);
    for text in ["Closes é€,PS-1", "Closes PS-1&é€", "é€:Closes PS-1"] {
        assert!(found(text).is_empty(), "{text}");
    }
}

#[test]
fn each_line_of_a_paragraph_stands_alone() {
    for text in [
        "Closes PS-1\nCloses PS-2",
        "Closes PS-1\r\nCloses PS-2",
        "Closes PS-1  \nCloses PS-2",
        "Closes PS-1\\\nCloses PS-2",
        "Closes PS-1\n\nSome prose about it.\n\nCloses PS-2",
    ] {
        assert_eq!(found(text), ["PS-1", "PS-2"], "{text:?}");
    }
}

#[test]
fn a_list_item_is_a_line() {
    assert_eq!(
        found("- Closes PS-1\n  - Closes PS-2\n1. Fixes PS-3"),
        ["PS-1", "PS-2", "PS-3"]
    );
}

#[test]
fn a_page_counts_bare_in_angle_brackets_or_behind_a_link() {
    for text in [
        format!("Closes {PAGE}"),
        format!("Closes <{PAGE}>"),
        format!("Closes [PS-1]({PAGE})"),
        format!("Closes [the master](<{PAGE}>)."),
        format!("Closes {PAGE}?x=1#note"),
    ] {
        assert_eq!(found(&text), [PAGE], "{text:?}");
    }
    let kaneo = "https://kaneo.example.test/acme/task/KAN-4";
    assert_eq!(found(&format!("Closes {kaneo}, {PAGE}")), [kaneo, PAGE]);
}

#[test]
fn the_forge_closes_its_own_references() {
    assert_eq!(found("Closes #12, PS-3"), ["PS-3"]);
    for text in [
        "Closes #12",
        "Closes !12",
        "Closes acme/web#12",
        "Closes https://github.com/acme/web/issues/12",
        "Closes https://github.com/acme/web/pull/12",
        "Closes https://gitlab.com/acme/web/-/issues/12",
    ] {
        assert!(found(text).is_empty(), "{text:?}");
    }
}

#[test]
fn prose_does_not_count() {
    for text in [
        "This closes PS-1",
        "Closes PS-1 once deployed",
        "Closes PS-1 PS-2",
        "Closes PS-1,",
        "ClosesPS-1",
        "Closes PS-1..",
        "Implements PS-1",
        "Closes PS",
        "Closes 1-2",
        "Closes [a note](#closing)",
    ] {
        assert!(found(text).is_empty(), "{text:?}");
    }
}

#[test]
fn a_code_span_does_not_count() {
    for text in ["Closes `PS-1`", "`Closes PS-1`", "Closes PS-1, `PS-2`"] {
        assert!(found(text).is_empty(), "{text:?}");
    }
}

#[test]
fn a_code_block_does_not_count() {
    for text in [
        "```\nCloses PS-1\n```",
        "~~~text\nCloses PS-1\n~~~",
        "Text\n\n    Closes PS-1",
        "```\nCloses PS-1",
    ] {
        assert!(found(text).is_empty(), "{text:?}");
    }
}

#[test]
fn a_quote_does_not_count() {
    for text in [
        "> Closes PS-1",
        "> - Closes PS-1",
        "- > Closes PS-1",
        "> a\nCloses PS-1",
    ] {
        assert!(found(text).is_empty(), "{text:?}");
    }
}

#[test]
fn a_comment_does_not_count_and_does_not_spoil_the_line_beside_it() {
    for text in [
        "<!-- Closes PS-1 -->",
        "<!--\nCloses PS-1\n-->",
        "Text\n<!--\nCloses PS-1\n-->",
        "Text <!--\nCloses PS-1\n--> more",
    ] {
        assert!(found(text).is_empty(), "{text:?}");
    }
    assert_eq!(found("Closes PS-1 <!-- note -->"), ["PS-1"]);
}

#[test]
fn headings_tables_and_emphasis_do_not_count() {
    for text in [
        "# Closes PS-1",
        "Closes PS-1\n---",
        "| a |\n|---|\n| Closes PS-1 |",
        "**Closes** PS-1",
        "~~Closes PS-1~~",
        "<details>\nCloses PS-1\n</details>",
        "Closes PS-1 ![x](https://example.test/x.png)",
        "Note[^1]\n\n[^1]: Closes PS-1",
    ] {
        assert!(found(text).is_empty(), "{text:?}");
    }
}

#[test]
fn a_reference_counts_once() {
    assert_eq!(
        found(&format!(
            "Closes PS-1, ps-1\nFixes {PAGE}\nFixes {PAGE}?x=2"
        )),
        ["PS-1", PAGE]
    );
}

#[test]
fn a_hostile_nesting_ends_the_reading_and_keeps_what_came_before() {
    for hostile in [
        "> ".repeat(20_000),
        "- ".repeat(20_000),
        "1. ".repeat(20_000),
    ] {
        for ending in ["\n", "\r\n", "\r"] {
            let text = format!("Closes PS-1{ending}{ending}{hostile}x{ending}{ending}Closes PS-2");
            assert_eq!(found(&text), ["PS-1"], "{ending:?}");
        }
    }
}

#[test]
fn a_thematic_break_and_a_nested_list_are_read() {
    let text = "- a\n  - b\n    - Closes PS-1\n\n- - - - - -\n***\n\nCloses PS-2";
    assert_eq!(found(text), ["PS-1", "PS-2"]);
}

#[test]
fn emphasis_nested_thousands_deep_does_not_overflow() {
    let hostile = "*a ".repeat(5_000) + &" a*".repeat(5_000);
    assert_eq!(found(&format!("Closes PS-1\n\n{hostile}")), ["PS-1"]);
}

#[test]
fn long_runs_of_emphasis_marks_do_not_overflow() {
    for mark in ["*", "_", "~"] {
        let run = mark.repeat(32_700);
        let text = format!("Closes PS-1\n\n{run}a{run}\n\nCloses PS-2");
        assert_eq!(found(&text), ["PS-1"], "{mark}");
    }
}

#[test]
fn a_line_ending_written_as_a_character_reference_splits_no_line() {
    for reference in ["&#10;", "&#x0A;", "&#13;", "&NewLine;"] {
        let text = format!("Example{reference}Closes PS-1");
        assert!(found(&text).is_empty(), "{text:?}");
    }
    assert_eq!(found("Closes PS-1\n\nA &amp; B &#10; C"), ["PS-1"]);
}

#[test]
fn nothing_past_the_first_64_kib_is_read() {
    let filler = "word\n\n".repeat(12_000);
    assert_eq!(
        found(&format!("Closes PS-1\n\n{filler}Closes PS-2")),
        ["PS-1"]
    );
}

#[test]
fn an_empty_list_of_issues_is_empty() {
    assert!(ClosingIssues::default().is_empty());
    let issues = ClosingIssues {
        issues: Vec::new(),
        unnamed: 1,
    };
    assert!(!issues.is_empty());
}

#[test]
fn a_failed_issue_keeps_its_reason_and_an_older_record_still_reads() {
    let read = |json: &str| serde_json::from_str::<ClosingIssue>(json).unwrap();
    let older = r#"{"name":"PS-1","url":null,"fate":"failed"}"#;
    assert_eq!(read(older).reason, None);
    assert_eq!(serde_json::to_string(&read(older)).unwrap(), older);
    let newer = r#"{"name":"PS-1","url":null,"fate":"failed","reason":"rate_limited"}"#;
    assert_eq!(read(newer).reason, Some(ClosingReason::RateLimited));
    let later = r#"{"name":"PS-1","url":null,"fate":"failed","reason":"moved_away"}"#;
    assert_eq!(read(later).reason, Some(ClosingReason::Unknown));
}

#[test]
fn failed_issues_are_grouped_by_their_reason() {
    let issue = |name: &str, fate, reason| ClosingIssue {
        name: name.to_owned(),
        url: None,
        fate,
        reason,
    };
    let refused = Some(ClosingReason::Refused);
    let issues = ClosingIssues {
        issues: vec![
            issue("PS-1", ClosingFate::Failed, refused),
            issue("PS-2", ClosingFate::Completes, None),
            issue("PS-3", ClosingFate::Failed, None),
            issue("PS-4", ClosingFate::Failed, refused),
        ],
        unnamed: 0,
    };

    assert_eq!(
        issues.failures(),
        [(refused, vec!["PS-1", "PS-4"]), (None, vec!["PS-3"])]
    );
}
