//! Putting text on the clipboard and saying so for a moment.

use std::time::Duration;

use gpui::{ClipboardItem, Context, Task};

/// How long "Copied" shows after a copy.
pub const COPIED_FOR: Duration = Duration::from_secs(2);

/// Puts `text` on the clipboard, sets the flag `copied` of `this`, and
/// clears it after [`COPIED_FOR`], notifying `cx` both times. Keep the task
/// this returns where the next copy replaces it, which cancels the earlier
/// wait.
#[must_use = "dropping the task leaves the flag set"]
pub fn copy<T: 'static>(
    this: &mut T,
    text: String,
    copied: fn(&mut T) -> &mut bool,
    cx: &mut Context<'_, T>,
) -> Task<()> {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    *copied(this) = true;
    let clearing = cx.spawn(async move |this, cx| {
        cx.background_executor().timer(COPIED_FOR).await;
        let _gone = this.update(cx, |this, cx| {
            *copied(this) = false;
            cx.notify();
        });
    });
    cx.notify();
    clearing
}
