//! Code blocks in Claude's answer, in the Main window: one with its
//! language in a slim header, one without a language whose long line
//! wraps, at rest; with the
//! pointer over the first, which shows its "Copy code" in the header's
//! corner; and just after a click on it, which shows "Copied" until the
//! pointer leaves. The button never covers the first line of code.

use std::path::Path;

use concierge_client::{Author, ClaudeOptions, EntryKind, TaskInfo, TaskState, TaskStatus};
use gpui_component::ThemeMode;

use super::surfaces::{Opened, open_main, render_each};
use super::{entry, task_id, tasks};
use crate::state::task::TaskFeed;

const QUESTION: &str = "How do I find the biggest files in my Documents?";

const ANSWER: &str = "This lists the twenty largest, biggest first:\n\n\
```python\n\
from pathlib import Path\n\
\n\
docs = Path.home() / \"Documents\"\n\
biggest = sorted(docs.rglob(\"*\"), key=lambda path: path.stat().st_size, reverse=True)\n\
for path in biggest[:20]:\n    print(path)\n\
```\n\n\
Or from the terminal, every file over 100 MB:\n\n\
```\n\
find ~/Documents -type f -size +100M -exec ls -lh {} \\; | awk '{ print $5, $9 }' | sort -rh | head -n 20 # biggest first\n\
```\n\n\
Both only read; nothing is moved or deleted.";

/// Where a scene leaves the pointer.
#[derive(Clone, Copy)]
enum Scene {
    Rest,
    Hovered,
    Copied,
}

/// A point on the first code block, away from its button.
const ON_BLOCK: (f32, f32) = (700., 235.);
/// "Copy code" in the first block's header.
const COPY: (f32, f32) = (1109., 210.);

/// The question and the answer, the Task idle.
fn attach(opened: &mut Opened, task: TaskInfo) {
    let says = |author, text: &str| EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    };
    let main = opened.main.clone();
    opened.cx.update(|cx| {
        let model = main
            .read(cx)
            .task_view()
            .map(|view| view.read(cx).model().clone())
            .unwrap();
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: vec![
                        entry(1, says(Author::User, QUESTION)),
                        entry(2, says(Author::Claude, ANSWER)),
                    ],
                    state: Box::new(TaskState {
                        task,
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                        questions: Vec::new(),
                        options: ClaudeOptions::default(),
                        context_window: None,
                        subagents: Vec::new(),
                        held: Vec::new(),
                        waiting: Vec::new(),
                        sharing: concierge_client::Sharing::default(),
                        typing: Vec::new(),
                    }),
                },
                cx,
            );
        });
    });
    opened.redraw();
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let mut opened = open_main(mode, |app, cx| app.select(Some(task_id(1)), cx));
    attach(
        &mut opened,
        TaskInfo {
            status: TaskStatus::Idle,
            ..tasks().remove(0)
        },
    );
    match scene {
        Scene::Rest => {}
        Scene::Hovered => opened.hover(ON_BLOCK.0, ON_BLOCK.1),
        Scene::Copied => {
            opened.hover(ON_BLOCK.0, ON_BLOCK.1);
            opened.click(COPY.0, COPY.1);
        }
    }
    opened.save(path);
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_code_blocks() {
    render_each(
        &[
            (Scene::Rest, "code-rest"),
            (Scene::Hovered, "code-hovered"),
            (Scene::Copied, "code-copied"),
        ],
        render,
    );
}
