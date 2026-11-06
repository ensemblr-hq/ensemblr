//! A picture Codex looks at with its `view_image` tool, an `imageView`
//! item in codex-cli 0.166.0's schema, as the `Read` Claude Code makes of
//! one, so a timeline shows it as the image read it is.

use ensemblr_harness::{ContentBlock, Event, IMAGE_NOTE, Turns as _};
use serde_json::{Value, json};

use super::{Output, Translator};
use crate::wire;

const THREAD: &str = "01a15d9d-9385-7c73-9d4b-e17628db38e0";

fn notify(translator: &mut Translator, method: &str, item: &Value) -> Vec<Event> {
    let line = json!({"method": method, "params": {
        "threadId": THREAD, "turnId": "t", "item": item,
    }});
    translator
        .incoming(wire::parse(&line.to_string()).unwrap())
        .into_iter()
        .filter_map(|output| match output {
            Output::Event(event) => Some(event),
            Output::Send(_) => None,
        })
        .collect()
}

fn blocks(events: &[Event]) -> Vec<ContentBlock> {
    events
        .iter()
        .flat_map(|event| match event {
            Event::Assistant(message) => message.message.content.clone(),
            Event::User(message) => message.message.content.clone(),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn a_viewed_picture_is_a_read_of_its_path_that_returned_an_image() {
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(THREAD.to_owned(), "gpt-sol".to_owned());
    translator.user_message("what's in the photo?");
    let item = json!({"type": "imageView", "id": "v1", "path": "/work/shots/rewind.JPG"});

    let mut events = notify(&mut translator, "item/started", &item);
    events.extend(notify(&mut translator, "item/completed", &item));

    let [call, result] = &blocks(&events)[..] else {
        panic!("{events:#?}");
    };
    let ContentBlock::ToolUse { name, input, .. } = call else {
        panic!("{call:?}");
    };
    assert_eq!(name, "Read");
    assert_eq!(input, &json!({"file_path": "/work/shots/rewind.JPG"}));
    let ContentBlock::ToolResult {
        content, is_error, ..
    } = result
    else {
        panic!("{result:?}");
    };
    assert!(!is_error);
    assert_eq!(content, &json!("[an image, image/jpeg]"));
    assert!(content.as_str().unwrap().starts_with(IMAGE_NOTE));
}

#[test]
fn a_viewed_picture_codex_never_started_still_reads_and_returns() {
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(THREAD.to_owned(), "gpt-sol".to_owned());
    translator.user_message("what's in the photo?");
    let item = json!({"type": "imageView", "id": "v2", "path": "/work/a.png"});

    let events = notify(&mut translator, "item/completed", &item);

    let names: Vec<_> = blocks(&events)
        .iter()
        .map(|block| match block {
            ContentBlock::ToolUse { name, .. } => format!("call {name}"),
            ContentBlock::ToolResult { content, .. } => format!("result {content}"),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(names, ["call Read", "result \"[an image, image/png]\""]);
}
