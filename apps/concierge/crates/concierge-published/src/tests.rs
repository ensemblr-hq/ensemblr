use ensemblr_sync::wire::{
    PublishedCopy, PublishedEntry, PublishedEntryKind as Kind, PublishedFile, PublishedQuestion,
};

use super::{CopyPage, Preview, body, reader_document};

fn entry(at: u64, kind: Kind) -> PublishedEntry {
    PublishedEntry {
        at,
        subagent: None,
        kind,
    }
}
fn user(at: u64, text: &str) -> PublishedEntry {
    entry(
        at,
        Kind::UserMessage {
            text: text.into(),
            sender: None,
        },
    )
}
fn note(at: u64, text: &str) -> PublishedEntry {
    entry(at, Kind::ClaudeMessage { text: text.into() })
}
fn call(at: u64, id: &str, tool: &str, input: &str) -> PublishedEntry {
    entry(
        at,
        Kind::ToolCall {
            call: id.into(),
            tool: tool.into(),
            input: input.into(),
        },
    )
}
fn result(at: u64, id: &str, output: &str, failed: bool, refused: bool) -> PublishedEntry {
    entry(
        at,
        Kind::ToolResult {
            call: id.into(),
            output: output.into(),
            failed,
            refused,
        },
    )
}
fn copy(entries: Vec<PublishedEntry>) -> PublishedCopy {
    PublishedCopy {
        task: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
        title: None,
        working: false,
        entries,
        files: vec![],
    }
}
fn held() -> concierge_event::BlobHash {
    concierge_event::BlobHash::of(b"sealed")
}
fn page(copy: &PublishedCopy, previews: &[Preview]) -> String {
    body(&CopyPage {
        published: 1_792_672_300_000,
        copy,
        previews,
    })
}

#[test]
fn document_and_visitor_content_is_escaped_in_every_context() {
    let mut document = copy(vec![
        entry(
            0,
            Kind::UserMessage {
                text: "<script>alert(1)</script><img onerror=x>".into(),
                sender: Some("<sender>".into()),
            },
        ),
        note(1, "<script>alert(2)</script> [bad](javascript:alert(1))"),
        call(2, "a", "<tool>", "{\"path\":\"<input>\"}"),
        result(3, "a", "<output>", false, false),
        entry(
            4,
            Kind::Output {
                file: 0,
                created: true,
            },
        ),
    ]);
    document.title = Some("<title>".into());
    document.files.push(PublishedFile {
        path: "<path>.txt".into(),
        size: 2,
        blob: Some(held()),
    });
    let html = page(&document, &[Preview::Text("<lines>".into())]);
    for escaped in [
        "&lt;script&gt;",
        "&lt;img onerror=x&gt;",
        "&lt;sender&gt;",
        "&lt;title&gt;",
        "&lt;tool&gt;",
        "&lt;input&gt;",
        "&lt;output&gt;",
        "&lt;path&gt;",
        "&lt;lines&gt;",
    ] {
        assert!(html.contains(escaped), "missing {escaped}");
    }
    assert!(!html.contains("<script"));
    assert!(!html.contains("href=\"javascript:"));
}

#[test]
fn finished_turn_folds_calls_but_not_its_answer() {
    let doc = copy(vec![
        user(1000, "Hi"),
        call(2000, "a", "Read", "{}"),
        result(3000, "a", "ok", false, false),
        note(4000, "Working on it"),
        call(5000, "b", "Bash", "{}"),
        result(6000, "b", "ok", false, false),
        note(84000, "Final answer"),
    ]);
    let html = page(&doc, &[]);
    assert!(html.contains("Worked for 1m 23s · 2 tool calls"));
    assert_eq!(html.matches("<details class=tool>").count(), 2);
    let fold_end = html.find("</details></details>").unwrap();
    assert!(html.find("Final answer").unwrap() > fold_end);
}

#[test]
fn a_turn_without_tools_has_no_work_row() {
    assert!(!page(&copy(vec![user(0, "hi"), note(1, "hello")]), &[]).contains("class=work"));
}

#[test]
fn failed_last_call_only_surfaces_if_not_refused_or_followed_by_an_answer() {
    let mut entries = vec![
        user(0, "hi"),
        call(1, "a", "Bash", "{}"),
        result(2, "a", "bad first line\nmore", true, false),
    ];
    assert!(page(&copy(entries.clone()), &[]).contains("Bash failed: bad first line"));
    entries.push(note(3, "Recovered"));
    assert!(!page(&copy(entries.clone()), &[]).contains("Bash failed:"));
    entries.pop();
    entries[2] = result(2, "a", "refused", true, true);
    assert!(!page(&copy(entries), &[]).contains("Bash failed:"));
}

#[test]
fn subagent_card_stays_outside_fold_and_contains_its_steps_once() {
    let mut tool = call(2000, "child", "Read", "{}");
    tool.subagent = Some("agent".into());
    let mut tool_result = result(3000, "child", "done", false, false);
    tool_result.subagent = Some("agent".into());
    let mut message = note(4000, "Subagent answer");
    message.subagent = Some("agent".into());
    let doc = copy(vec![
        user(0, "hi"),
        call(1000, "a", "Bash", "{}"),
        call(
            1500,
            "agent",
            "Agent",
            "{\"description\":\"Explore\",\"subagent_type\":\"Explore\"}",
        ),
        tool,
        tool_result,
        message,
        result(5000, "a", "ok", false, false),
        result(6000, "agent", "Subagent answer", false, false),
    ]);
    let html = page(&doc, &[]);
    assert!(html.contains("Explore · Explore · <span class=quiet>done</span> · 4s · 1 tool"));
    assert_eq!(html.matches("Subagent answer").count(), 1);
    assert_eq!(html.matches("<details class=tool>").count(), 2);
    assert!(html.find("class=agent-group").unwrap() > html.find("class=work").unwrap());
    assert!(html.find("class=agent-steps").unwrap() < html.rfind("Read ·").unwrap());
}

#[test]
fn an_agent_concierge_started_is_a_card_that_names_its_harness() {
    let start = "mcp__concierge-agents__start_agent";
    let input = "{\"description\":\"Totals\",\"harness\":\"codex\",\"model\":\"gpt-6.3-astra\"}";
    let mut step = call(2000, "b1", "Bash", "{}");
    step.subagent = Some("a1".into());
    let doc = copy(vec![
        user(0, "hi"),
        call(1000, "a1", start, input),
        call(1000, "a2", start, "{\"description\":\"Letter\"}"),
        step,
        result(5000, "a1", "4812", false, false),
    ]);

    let html = page(&doc, &[]);

    assert!(
        html.contains(
            "Totals · Codex · gpt-6.3-astra · <span class=quiet>done</span> · 4s · 1 tool<"
        ),
        "{html}"
    );
    assert!(html.contains("Letter · Agent · "), "{html}");
}

#[test]
fn nested_and_stopped_subagents_keep_their_steps() {
    let mut nested = call(2000, "inner", "Agent", "{\"description\":\"Nested\"}");
    nested.subagent = Some("outer".into());
    let mut step = call(3000, "step", "Read", "{}");
    step.subagent = Some("inner".into());
    let mut finished = result(4000, "step", "read", false, false);
    finished.subagent = Some("inner".into());
    let mut refused = result(5000, "inner", "No access", true, true);
    refused.subagent = Some("outer".into());
    let doc = copy(vec![
        user(0, "go"),
        call(1000, "outer", "Task", "{\"description\":\"Outer\"}"),
        nested,
        step,
        finished,
        refused,
    ]);
    let html = page(&doc, &[]);
    assert!(html.contains("Outer · Agent · <span class=quiet>stopped</span> · 4s · 1 tool"));
    assert!(html.contains("Nested · Agent · <span class=quiet>stopped</span> · 3s · 1 tool"));
    assert_eq!(html.matches("<details class=agent>").count(), 2);
    assert!(html.contains("Read ·"));
}

#[test]
fn last_words_before_the_final_call_stay_visible() {
    let doc = copy(vec![
        user(1000, "go"),
        note(1200, "Early note"),
        call(1400, "a", "Read", "{}"),
        result(1500, "a", "ok", false, false),
        note(1700, "Last words"),
        call(1800, "b", "Bash", "{}"),
        result(1900, "b", "ok", false, false),
    ]);
    let html = page(&doc, &[]);
    let fold_end = html.find("</details></details>").unwrap();
    assert!(html.find("Early note").unwrap() < fold_end);
    assert!(html.find("Last words").unwrap() > fold_end);
}

#[test]
fn answered_questions_stay_visible_when_calls_fold() {
    let doc = copy(vec![
        user(1000, "go"),
        entry(
            1100,
            Kind::Questions {
                questions: vec![PublishedQuestion {
                    header: "Format".into(),
                    question: "Which?".into(),
                    answer: Some("PDF".into()),
                    notes: Some("Please".into()),
                }],
                declined: false,
            },
        ),
        call(1200, "a", "Write", "{}"),
        result(1300, "a", "done", false, false),
    ]);
    let html = page(&doc, &[]);
    assert!(html.find("class=questions").unwrap() > html.find("class=work").unwrap());
    assert!(html.contains("Answer: PDF"));
    assert!(html.contains("Note: Please"));
}

#[test]
fn working_last_turn_does_not_fold_and_unfinished_calls_are_running() {
    let mut doc = copy(vec![
        user(1000, "first"),
        call(1100, "a", "Read", "{}"),
        result(1200, "a", "done", false, false),
        user(2000, "second"),
        call(2100, "b", "Bash", "{}"),
        call(2200, "agent", "Agent", "{\"description\":\"Research\"}"),
    ]);
    doc.working = true;
    let html = page(&doc, &[]);
    assert_eq!(html.matches("class=work").count(), 1);
    assert!(html.contains("Bash · {}<span class=quiet> · running</span>"));
    assert!(html.contains("Research · Agent · <span class=quiet>running</span>"));
    assert!(!html.contains(" · stopped"));
}

#[test]
fn a_subagents_last_message_repeating_its_answer_is_shown_once() {
    let mut step = call(1200, "step", "Read", "{}");
    step.subagent = Some("agent".into());
    let mut words = note(1300, "  Unique answer  \n");
    words.subagent = Some("agent".into());
    let mut tool_result = result(1400, "step", "ok", false, false);
    tool_result.subagent = Some("agent".into());
    let doc = copy(vec![
        user(1000, "go"),
        call(1100, "agent", "Agent", "{}"),
        step,
        words,
        tool_result,
        result(1500, "agent", "Unique answer", false, false),
    ]);
    assert_eq!(page(&doc, &[]).matches("Unique answer").count(), 1);
}

#[test]
fn subagent_steps_do_not_lengthen_the_work_row() {
    let mut child = note(90_000, "Still investigating");
    child.subagent = Some("agent".into());
    let doc = copy(vec![
        user(1000, "go"),
        call(1500, "a", "Read", "{}"),
        result(1800, "a", "ok", false, false),
        call(2000, "agent", "Agent", "{}"),
        child,
    ]);
    let html = page(&doc, &[]);
    assert!(html.contains("Worked for 1s · 1 tool call"));
    assert!(!html.contains("Worked for 1m"));
}

#[test]
fn subsecond_work_row_only_counts_tool_calls() {
    let doc = copy(vec![
        user(1000, "go"),
        call(1200, "a", "Read", "{}"),
        result(1500, "a", "ok", false, false),
    ]);
    let html = page(&doc, &[]);
    assert!(html.contains("<details class=work><summary>1 tool call</summary>"));
    assert!(!html.contains("Worked for"));
}

#[test]
fn failure_reason_uses_the_first_nonempty_trimmed_line() {
    let doc = copy(vec![
        user(1000, "go"),
        call(1500, "a", "Bash", "{}"),
        result(2000, "a", " \n\n  Something broke  \nmore", true, false),
    ]);
    let html = page(&doc, &[]);
    assert!(html.contains("Bash failed: Something broke</span>"));
}

#[test]
fn a_missing_blob_is_listed_without_a_broken_link() {
    let mut doc = copy(vec![
        user(0, "go"),
        entry(
            1,
            Kind::Output {
                file: 0,
                created: true,
            },
        ),
    ]);
    doc.files.push(PublishedFile {
        path: "gone.txt".into(),
        size: 8,
        blob: Some(concierge_event::BlobHash::of(b"missing")),
    });
    let html = page(&doc, &[Preview::Missing]);
    assert!(html.contains("The copy doesn't include this file."));
    assert!(!html.contains("data-file"));
}

#[test]
fn repeated_outputs_keep_first_touch_order_and_any_created_mark() {
    let mut doc = copy(vec![
        user(0, "go"),
        entry(
            1,
            Kind::Output {
                file: 1,
                created: false,
            },
        ),
        entry(
            2,
            Kind::Output {
                file: 0,
                created: false,
            },
        ),
        entry(
            3,
            Kind::Output {
                file: 1,
                created: true,
            },
        ),
        entry(
            4,
            Kind::Output {
                file: 0,
                created: false,
            },
        ),
        entry(
            5,
            Kind::Output {
                file: 1,
                created: false,
            },
        ),
    ]);
    for path in ["first.txt", "second.txt"] {
        doc.files.push(PublishedFile {
            path: path.into(),
            size: 1,
            blob: Some(held()),
        });
    }
    let html = page(&doc, &[Preview::Other, Preview::Other]);
    assert_eq!(html.matches("<article class=file>").count(), 2);
    assert!(html.find("second.txt</strong>").unwrap() < html.find("first.txt</strong>").unwrap());
    assert!(html.contains("second.txt</strong></a><small>TXT · 1 B · created"));
    assert!(html.contains("first.txt</strong></a><small>TXT · 1 B</small>"));
    assert!(html.contains("<a data-file=1 data-download><strong>second.txt"));
}

#[test]
fn outputs_collect_once_at_turn_end_and_show_every_preview() {
    let mut doc = copy(vec![
        user(0, "hi"),
        entry(
            1,
            Kind::Output {
                file: 0,
                created: false,
            },
        ),
        note(2, "Answer"),
        entry(
            3,
            Kind::Output {
                file: 1,
                created: false,
            },
        ),
        entry(
            4,
            Kind::Output {
                file: 0,
                created: true,
            },
        ),
        entry(
            5,
            Kind::Output {
                file: 2,
                created: true,
            },
        ),
        entry(
            6,
            Kind::Output {
                file: 3,
                created: false,
            },
        ),
    ]);
    for (path, size) in [("a.png", 4), ("b.txt", 5), ("c.pdf", 12288), ("d.zip", 9)] {
        doc.files.push(PublishedFile {
            path: path.into(),
            size,
            blob: Some(held()),
        });
    }
    let html = page(
        &doc,
        &[
            Preview::Picture,
            Preview::Text("first lines".into()),
            Preview::Other,
            Preview::Missing,
        ],
    );
    assert!(html.find("Answer").unwrap() < html.find("<section class=outputs>").unwrap());
    assert_eq!(html.matches("<article class=file>").count(), 4);
    assert_eq!(html.matches("a.png</strong>").count(), 1);
    assert!(html.contains("<a data-file=0><img data-file=0 alt=\"a.png\"></a>"));
    assert!(html.contains("<a data-file=1><strong>b.txt</strong></a>"));
    assert!(html.contains("<pre class=lines>first lines</pre>"));
    assert!(html.contains("PDF · 12 KB"));
    assert!(html.contains("<a data-file=2 data-download><strong>c.pdf"));
    assert!(html.contains("The copy doesn't include this file."));
    assert!(!html.contains("data-file=3"));
    assert_eq!(html.matches("data-download>Download").count(), 3);
    assert!(
        !html.contains("src="),
        "the reader page loads every file itself"
    );
}

#[test]
fn working_copy_says_its_snapshot_was_in_progress() {
    let mut doc = copy(vec![]);
    doc.working = true;
    assert!(page(&doc, &[]).contains("Claude was still working when this copy was published."));
}

#[test]
fn the_reader_document_names_the_title_and_the_files_that_have_bytes() {
    let mut doc = copy(vec![user(0, "hi")]);
    doc.title = Some("Trip <plan>".into());
    for (path, blob) in [
        ("pics/a.PNG", Some(held())),
        ("notes.md", Some(held())),
        ("huge.bin", None),
        ("gone.svg", Some(held())),
    ] {
        doc.files.push(PublishedFile {
            path: path.into(),
            size: 3,
            blob,
        });
    }
    let previews = [
        Preview::Picture,
        Preview::Text("x".into()),
        Preview::Missing,
        Preview::Missing,
    ];

    let document: serde_json::Value = serde_json::from_str(&reader_document(&CopyPage {
        published: 0,
        copy: &doc,
        previews: &previews,
    }))
    .unwrap();

    assert_eq!(document["version"], 1);
    assert_eq!(document["title"], "Trip <plan>");
    assert!(
        document["body"]
            .as_str()
            .unwrap()
            .starts_with("<header><h1>Trip &lt;plan&gt;</h1>")
    );
    assert_eq!(
        document["files"],
        serde_json::json!([
            { "number": 0, "name": "a.PNG", "type": "image/png", "size": 3 },
            { "number": 1, "name": "notes.md", "type": "text/plain", "size": 3 },
        ])
    );
}

#[test]
fn a_file_is_typed_by_its_extension_and_previewed_from_its_bytes() {
    use super::{media_type, preview};

    assert_eq!(media_type("a/b.JPG"), "image/jpeg");
    assert_eq!(media_type("logo.svg"), "image/svg+xml");
    assert_eq!(media_type("plan.md"), "text/plain");
    assert_eq!(media_type("report.pdf"), "application/octet-stream");
    assert_eq!(media_type("dir.png/readme"), "application/octet-stream");
    assert_eq!(preview("a.svg", b"<svg/>"), Preview::Picture);
    assert_eq!(preview("a.pdf", b"%PDF"), Preview::Other);
    assert_eq!(
        preview("a.txt", b"1\n2\n3\n4\n5\n6\n7\n"),
        Preview::Text("1\n2\n3\n4\n5\n6".into())
    );
    assert_eq!(preview("a.txt", &[0xff, 0xfe]), Preview::Other);
    // A character cut by the preview's limit still previews.
    let mut long = vec![b'a'; 4095];
    long.extend("é".as_bytes());
    assert!(matches!(preview("a.txt", &long), Preview::Text(_)));
}

#[test]
fn an_answer_shows_the_copys_own_pictures_and_links_to_remote_ones() {
    let mut document = copy(vec![
        user(0, "Plot it"),
        note(
            1,
            "![Spend](/home/ada/scratch/report/spend.png) ![Logo](https://example.com/logo.png) ![Elsewhere](/etc/secret.png)",
        ),
    ]);
    document.files.push(PublishedFile {
        path: "report/spend.png".into(),
        size: 2,
        blob: Some(held()),
    });
    let html = page(&document, &[Preview::Picture]);
    assert!(html.contains("<img data-file=0 alt=\"Spend\">"), "{html}");
    assert!(
        html.contains("<a href=\"https://example.com/logo.png\">Logo</a>"),
        "{html}"
    );
    assert!(!html.contains("secret.png"), "{html}");
    assert!(html.contains("Elsewhere"), "{html}");
}

#[test]
fn a_picture_whose_bytes_arent_in_the_copy_shows_its_alt_text() {
    let mut document = copy(vec![
        user(0, "Plot it"),
        note(1, "![Spend](report/spend.png)"),
    ]);
    document.files.push(PublishedFile {
        path: "report/spend.png".into(),
        size: 2,
        blob: None,
    });
    let html = page(&document, &[Preview::Missing]);
    assert!(!html.contains("<img"), "{html}");
    assert!(html.contains("Spend"), "{html}");
}

#[test]
fn an_answer_draws_its_chart_block_and_keeps_one_that_fails() {
    let chart = r#"{"mark":"line","data":{"values":[{"t":1,"v":2},{"t":2,"v":3}]},
"encoding":{"x":{"field":"t","type":"quantitative"},"y":{"field":"v","type":"quantitative"}}}"#;
    let document = copy(vec![
        user(0, "Chart it"),
        note(
            1,
            &format!("```chart\n{chart}\n```\n\n```chart\n{{\"mark\":\"pie\"}}\n```"),
        ),
    ]);
    let html = page(&document, &[]);
    assert_eq!(
        html.matches("<img data-svg=\"&lt;svg ").count(),
        1,
        "{html}"
    );
    assert!(html.contains("&lt;polyline"), "{html}");
    assert!(
        html.contains("{&quot;mark&quot;:&quot;pie&quot;}"),
        "{html}"
    );
    assert!(
        html.contains("<p class=quiet>Couldn't draw this chart.</p>"),
        "{html}"
    );
}
