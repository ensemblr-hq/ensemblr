use super::{LexMode, RedirectOp, Segment, lex};

/// Each segment of `command`, lexed strictly, as its words' texts.
fn words(command: &str) -> Vec<Vec<String>> {
    lex(command, LexMode::Strict)
        .unwrap()
        .into_iter()
        .map(|segment| segment.words.into_iter().map(|word| word.text).collect())
        .collect()
}

/// The segments of `command`, lexed tolerantly.
fn tolerant(command: &str) -> Vec<Segment> {
    lex(command, LexMode::Tolerant).unwrap()
}

#[test]
fn quotes_and_escapes_come_off_the_words() {
    assert_eq!(
        words(r#"grep -n "a b" 'c;d' e\ f"#),
        [["grep", "-n", "a b", "c;d", "e f"]]
    );
    assert_eq!(tolerant("cat a\\\nb")[0].words[1].text, "ab");
    assert_eq!(
        words("ls # rm -rf /\npwd"),
        [vec!["ls".to_owned()], vec!["pwd".to_owned()]]
    );
    assert_eq!(words("echo a#b"), [["echo", "a#b"]]);
}

#[test]
fn separators_split_segments() {
    let segments = words("a && b || c | d |& e ; f\ng");
    assert_eq!(segments.len(), 7);
}

#[test]
fn a_descriptor_before_a_redirection_is_not_a_word() {
    let segments = lex("cmd 2>/dev/null x2>y 2>&1", LexMode::Strict).unwrap();
    let segment = &segments[0];
    let texts: Vec<&str> = segment
        .words
        .iter()
        .map(|word| word.text.as_str())
        .collect();
    assert_eq!(texts, ["cmd", "x2"]);
    let ops: Vec<RedirectOp> = segment
        .redirects
        .iter()
        .map(|redirect| redirect.op)
        .collect();
    assert_eq!(
        ops,
        [RedirectOp::Write, RedirectOp::Write, RedirectOp::Duplicate]
    );
}

#[test]
fn opaque_words_are_those_that_can_become_a_flag() {
    let opaque = |command: &str| -> Vec<bool> {
        lex(command, LexMode::Strict).unwrap()[0]
            .words
            .iter()
            .map(|word| word.opaque)
            .collect()
    };
    assert_eq!(
        opaque(r#"c *.rs ./*.rs src/*.rs -* "$X" "x$X" $X x$X {a,b} '*' [ab] [ x{a"#),
        [
            false, true, false, false, true, true, false, true, true, true, false, true, false,
            false
        ]
    );
}

#[test]
fn tolerant_reads_inside_what_strict_refuses() {
    let heads = |command: &str| -> Vec<String> {
        tolerant(command)
            .into_iter()
            .filter_map(|segment| segment.words.first().map(|word| word.text.clone()))
            .collect()
    };
    assert!(heads("echo $(gh pr merge 1)").contains(&"gh".to_owned()));
    assert!(heads("echo \"`git push -f`\"").contains(&"git".to_owned()));
    assert!(heads("(cd x && cargo test) &").contains(&"cargo".to_owned()));
    assert!(heads("bash <<'EOF'\ndon't\ngit rebase main\nEOF\nls").contains(&"git".to_owned()));
    assert!(heads("cat 'unterminated && rm").contains(&"cat".to_owned()));
}

#[test]
fn strict_refuses_what_it_cant_read() {
    for command in [
        "echo $(id)",
        "echo `id`",
        "echo $((1+1))",
        "diff <(a) b",
        "echo $'\\x2d'",
        "echo ${x@P}",
        "cat <<EOF\nx\nEOF",
        "(ls)",
        "{ ls; }",
        "sleep 1 &",
        "FOO=1 ls",
        "echo 'open",
        "echo >",
        "echo \"${x:-$(id)}\"",
        "echo ${x:=a[$\\(id\\)]}",
        "echo ${HOME:x:1}",
        "echo \"${HOME[x]}\"",
        "cat a\\\nb",
        "echo $\\\n{_@P}",
        "echo \"${HOME\\\n:1:3}\"",
    ] {
        assert!(
            lex(command, LexMode::Strict).is_err(),
            "{command} lexed strictly"
        );
    }
}

#[test]
fn nesting_past_the_limit_is_refused_in_either_mode() {
    let deep = |depth: usize| format!("{}ls{}", "$(".repeat(depth), ")".repeat(depth));
    assert!(lex(&deep(20), LexMode::Tolerant).is_ok());
    for command in [deep(100_000), format!("{}ls", "(".repeat(100_000))] {
        assert_eq!(
            lex(&command, LexMode::Tolerant),
            Err(super::TOO_DEEP),
            "Tolerant read it"
        );
        assert!(lex(&command, LexMode::Strict).is_err());
    }
}
