//! Code blocks in Claude's answer, in the Main window: one with its
//! language in a slim header, one without a language whose long line
//! wraps, at rest; with the
//! pointer over the first, which shows its "Copy code" in the header's
//! corner; and just after a click on it, which shows "Copied" until the
//! pointer leaves. The button never covers the first line of code.

use super::message;
use std::path::Path;

use concierge_client::{Author, ClaudeOptions, TaskInfo, TaskState, TaskStatus};
use gpui_component::ThemeMode;

use super::surfaces::{Opened, open_main};
use super::{task_id, tasks};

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
const ON_BLOCK: (f32, f32) = (700., 300.);
/// "Copy code" in the first block's header.
const COPY: (f32, f32) = (1105., 223.);

/// The question and the answer on `opened`'s Task view, `task` idle and with
/// the default options.
fn attach(opened: &mut Opened, task: TaskInfo) {
    let state = TaskState {
        options: ClaudeOptions::default(),
        ..super::task_state(task)
    };
    opened.attach_state(
        state,
        vec![
            message(1, Author::User, QUESTION),
            message(2, Author::Claude, ANSWER),
        ],
    );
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
    super::render_scenes(
        &[
            (Scene::Rest, "code-rest"),
            (Scene::Hovered, "code-hovered"),
            (Scene::Copied, "code-copied"),
        ],
        render,
    );
}
