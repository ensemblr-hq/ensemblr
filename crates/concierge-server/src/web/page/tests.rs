use concierge_sync::wire::{
    PublishedCopy, PublishedEntry, PublishedEntryKind as Kind, PublishedFile,
};

use super::{CopyPage, Preview, code_page, copy_page, message_page, sign_in_page};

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
fn page(copy: &PublishedCopy, previews: &[Preview]) -> String {
    copy_page(&CopyPage {
        id: "test",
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
        blob: None,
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
    assert!(message_page("<script>", "<img onerror=x>").contains("&lt;script&gt;"));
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
            blob: None,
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
    assert!(html.contains("<img src=\"/p/test/files/0\""));
    assert!(html.contains("<summary>First lines</summary><pre>first lines</pre>"));
    assert!(html.contains("PDF · 12 KB"));
    assert!(html.contains("Over the server's limit; not published"));
    assert_eq!(html.matches("?download").count(), 3);
}

#[test]
fn forms_post_to_local_paths_and_escape_email_and_notice() {
    let sign = sign_in_page("<id>", Some("<notice>"));
    let code = code_page("<id>", "\"<email>&", Some("<notice>"));
    assert!(sign.contains("action=\"/p/&lt;id&gt;/code\""));
    assert!(sign.contains("name=email type=email autocomplete=email required"));
    assert!(code.contains("action=\"/p/&lt;id&gt;/sign-in\""));
    assert!(code.contains("name=email value=\"&quot;&lt;email&gt;&amp;\""));
    assert!(code.contains("pattern=\"[0-9]{6}\""));
    assert!(code.contains("&lt;notice&gt;"));
}

#[test]
fn working_copy_says_its_snapshot_was_in_progress() {
    let mut doc = copy(vec![]);
    doc.working = true;
    assert!(page(&doc, &[]).contains("Claude was still working when this copy was published."));
}
