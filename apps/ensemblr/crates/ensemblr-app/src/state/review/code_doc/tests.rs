use ensemblr_client::TextAnswer;
use gpui::{AppContext as _, TestAppContext};

use super::*;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;

/// Creates the offline review in `cx` and returns it with the preview
/// identity of a text file.
fn fixture(cx: &mut TestAppContext) -> (Entity<ReviewState>, Preview) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    let review = cx.new(|cx| ReviewState::new(app, cx));
    let preview = Preview::File {
        worktree: None,
        workspace: workspace_id(1),
        file: FileRef::Workspace {
            path: RepoPath::parse("a.rs").unwrap(),
        },
    };
    (review, preview)
}

/// Creates an offline document in `cx` for `preview` with three lines
/// of text and observes its `review` for reveal requests.
fn file_doc(
    review: Entity<ReviewState>,
    preview: Preview,
    cx: &mut TestAppContext,
) -> Entity<CodeDoc> {
    cx.new(|cx| {
        CodeDoc::offline(
            review,
            preview,
            Content::File {
                answer: Box::new(TextAnswer {
                    hash: ContentHash::from_bytes([1; 20]),
                    text: None,
                    bytes: 5,
                    lines: 3,
                    truncated: false,
                    outside: false,
                    resolved: None,
                }),
                lines: Some(Lines::new("a\nb\nc".into())),
                root: None,
            },
            cx,
        )
    })
}

/// Checks that a pending reveal is applied when the matching file loads.
#[gpui::test]
fn a_file_opened_at_a_line_puts_the_cursor_on_it(cx: &mut TestAppContext) {
    let (review, preview) = fixture(cx);
    review.update(cx, |review, cx| review.open_at(preview.clone(), 2, cx));
    let doc = file_doc(review.clone(), preview.clone(), cx);
    cx.run_until_parked();
    doc.read_with(cx, |doc, _| {
        assert_eq!(doc.cursor(), 1);
        assert_eq!(doc.list().logical_scroll_top().item_ix, 1);
    });
    review.update(cx, |review, _| {
        assert_eq!(review.take_reveal(&preview), None);
    });
}

/// Checks that another open moves the cursor in an existing document and
/// that a line beyond the current file lands on its last line.
#[gpui::test]
fn opening_an_open_file_at_a_line_moves_its_cursor_there(cx: &mut TestAppContext) {
    let (review, preview) = fixture(cx);
    let doc = file_doc(review.clone(), preview.clone(), cx);
    for (line, row) in [(2, 1), (40, 2), (1, 0)] {
        review.update(cx, |review, cx| review.open_at(preview.clone(), line, cx));
        cx.run_until_parked();
        doc.read_with(cx, |doc, _| assert_eq!(doc.cursor(), row));
    }
}

/// Checks that a different document leaves the pending reveal available.
#[gpui::test]
fn a_reveal_for_another_preview_is_left_alone(cx: &mut TestAppContext) {
    let (review, preview) = fixture(cx);
    let other = Preview::File {
        worktree: None,
        workspace: workspace_id(1),
        file: FileRef::External {
            path: "/other.rs".into(),
        },
    };
    let doc = file_doc(review.clone(), other, cx);
    review.update(cx, |review, cx| review.open_at(preview.clone(), 2, cx));
    cx.run_until_parked();
    doc.read_with(cx, |doc, _| assert_eq!(doc.cursor(), 0));
    let matching = file_doc(review, preview, cx);
    cx.run_until_parked();
    matching.read_with(cx, |doc, _| assert_eq!(doc.cursor(), 1));
}
