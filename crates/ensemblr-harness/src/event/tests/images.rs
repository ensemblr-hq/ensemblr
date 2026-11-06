//! Telling a tool result that returned an image, as Claude Code's `Read`
//! of a picture does.

use serde_json::json;

use crate::event::{IMAGE_NOTE, image_note, result_image};

#[test]
fn a_read_of_a_picture_returns_its_image_block() {
    let content = json!([
        {"type": "text", "text": "Read it."},
        {"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": "AAEC"}},
    ]);

    assert_eq!(result_image(&content), Some(("image/jpeg", "AAEC")));
}

#[test]
fn text_a_url_image_or_a_string_returns_no_image() {
    for content in [
        json!("the file's text"),
        json!([{"type": "text", "text": "fn main() {}"}]),
        json!([{"type": "image", "source": {"type": "url", "url": "https://x.test/a.png"}}]),
        json!(null),
    ] {
        assert_eq!(result_image(&content), None, "{content}");
    }
}

#[test]
fn the_note_names_the_media_type() {
    let note = image_note("image/png");

    assert_eq!(note, "[an image, image/png]");
    assert!(note.starts_with(IMAGE_NOTE));
}
