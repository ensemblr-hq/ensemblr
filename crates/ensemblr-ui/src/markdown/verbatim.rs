//! Code blocks, both kinds: a message as the user typed it, which both
//! apps fence as one ([`verbatim`]) and draw plain with a style of their
//! own, and the code in Claude's text, which [`super::Answer`] and
//! [`super::History`] give a header ([`header`]): its language, muted, and
//! "Copy code" at its right while the pointer is over the block.
//!
//! The code stays gpui-base's own block, so it selects with the text around
//! it and keeps its syntax colours; the header is what gpui-base draws in a
//! block's corner (`TextView::code_block_actions`). That corner knows
//! nothing of the block, so the block hides its overflow ([`block_style`])
//! and the header reads the block's bounds from the content mask that sets:
//! where the pointer is over it, and how wide it is.

use crate::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, FocusHandle, HitboxBehavior,
    InteractiveElement as _, IntoElement, MouseMoveEvent, ParentElement as _, SharedString,
    StyleRefinement, Styled as _, Subscription, Window, canvas, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, IconName};

use crate::parts::{DENSE_CONTROL, Dense as _};
use crate::space::TIGHT;
use crate::type_ramp::TypeRamp as _;

/// The fewest backticks a Markdown code fence takes.
const FENCE: usize = 3;

/// The name of a code block's state.
const NAME: &str = "concierge-code";
/// "Copy code", a dense icon button, at the controls' 28 px floor.
const BUTTON: f32 = DENSE_CONTROL;
/// The room the header takes at the block's top: the button, [`TIGHT`]
/// below the block's edge, so the code starts under it.
const HEADER: f32 = TIGHT + BUTTON;
/// How far in gpui-base puts a block's corner element, `top_2` and
/// `right_2`.
const CORNER: f32 = 8.;
/// How far the code is from the block's left, gpui-base's `p_3`.
const CODE_INSET: f32 = 12.;

/// `text` as Markdown that shows it exactly as the user typed it: line
/// breaks, spaces and `*`, `_` or `#` stay what they are, and selecting it
/// copies the same text back.
///
/// What the user wrote becomes paragraphs: every punctuation mark escaped,
/// each line break a hard break, the spaces that start a line written as
/// character references so they keep their place, and each link
/// ([`super::links`]) a Markdown link to where it goes. What they pasted, a
/// log or a stack trace ([`pasted`]), becomes a code block, whose fence is
/// longer than any run of backticks in it, so nothing in it closes the
/// block; the style draws it in the code face.
///
/// Draw it with a `TextViewStyle` of its own, never through
/// [`super::Answer`] or [`super::History`], which would give a code block a
/// header.
#[must_use]
pub fn verbatim(text: &str) -> String {
    let mut parts: Vec<(bool, String)> = Vec::new();
    for paragraph in text.split("\n\n") {
        let code = pasted(paragraph);
        match parts.last_mut() {
            Some((kind, run)) if *kind == code => {
                run.push_str("\n\n");
                run.push_str(paragraph);
            }
            _ => parts.push((code, paragraph.to_owned())),
        }
    }
    parts
        .iter()
        .map(|(code, run)| {
            if *code {
                fenced(run)
            } else {
                linked(run, &super::links::find(run))
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Whether a paragraph of a message reads as pasted rather than typed:
/// three lines or more, not a list, with lines indented under the first or
/// mostly lines that don't end as a sentence does (a log, a stack trace).
#[must_use]
pub(super) fn pasted(paragraph: &str) -> bool {
    let lines: Vec<&str> = paragraph.lines().collect();
    if lines.len() < 3 {
        return false;
    }
    let listed = |line: &&str| {
        let line = line.trim_start();
        line.starts_with(['-', '*', '+'])
            || line
                .split_once(['.', ')'])
                .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    };
    if lines.iter().all(listed) {
        return false;
    }
    let indented = lines
        .iter()
        .skip(1)
        .any(|line| line.starts_with([' ', '\t']) && !line.trim().is_empty());
    let sentences = lines
        .iter()
        .filter(|line| line.trim_end().ends_with(['.', '?', '!', ',']))
        .count();
    indented || sentences * 2 < lines.len()
}

/// `text` as one code block, links and all, its fence longer than any run
/// of backticks in it: what a tool's input or output shows, selectable.
#[must_use]
pub fn fenced(text: &str) -> String {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(FENCE.max(longest + 1));
    format!("{fence}\n{text}\n{fence}")
}

/// `text` as one Markdown paragraph that reads as typed, its `found`
/// links live.
fn linked(text: &str, found: &[super::links::Found]) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    let mut at = 0;
    for link in found {
        let before = text.get(at..link.range.start).unwrap_or_default();
        out.push_str(&escaped(before, starts_line(text, at)));
        out.push('[');
        let shown = text.get(link.range.clone()).unwrap_or_default();
        out.push_str(&escaped(shown, false));
        out.push_str("](<");
        out.push_str(&link.href.replace('\\', "\\\\"));
        out.push_str(">)");
        at = link.range.end;
    }
    let rest = text.get(at..).unwrap_or_default();
    out.push_str(&escaped(rest, starts_line(text, at)));
    // A break at the paragraph's end would show as a backslash.
    while out.ends_with("\\\n") {
        out.truncate(out.len() - 2);
    }
    out
}

/// `text` with every punctuation mark escaped, each line break a hard
/// break, and the spaces and tabs that start a line as character
/// references, which Markdown keeps where it would drop whitespace;
/// `line_start` when `text` starts a line.
fn escaped(text: &str, mut line_start: bool) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for c in text.chars() {
        match c {
            '\r' => {}
            '\n' => {
                out.push_str("\\\n");
                line_start = true;
                continue;
            }
            ' ' if line_start => out.push_str("&#32;"),
            '\t' if line_start => out.push_str("&#9;"),
            c if c.is_ascii_punctuation() => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
        line_start = line_start && (c == ' ' || c == '\t');
    }
    out
}

/// Whether byte `at` of `text` starts a line.
fn starts_line(text: &str, at: usize) -> bool {
    at == 0 || text.get(..at).is_some_and(|before| before.ends_with('\n'))
}

/// How a code block in Claude's text is drawn: with room at its top for
/// [`header`], and its overflow hidden, so the header can read its bounds.
/// gpui-base wraps code at the block's width, so nothing is cut off.
pub(super) fn block_style() -> StyleRefinement {
    StyleRefinement::default().pt(px(HEADER)).overflow_hidden()
}

/// What a code block keeps between frames.
struct CodeState {
    /// The block's width, as the last frame drew it.
    width: Option<f32>,
    /// Whether the pointer is over the block.
    hovered: bool,
    /// Whether "Copy code" just copied it, until the pointer leaves.
    copied: bool,
    /// Whether the keyboard is on "Copy code", which shows it.
    keyboard: bool,
    /// Holds "Copy code", so the block hears its focus come and go.
    focus: FocusHandle,
    _focus_moves: [Subscription; 2],
}

impl CodeState {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let focus = cx.focus_handle();
        let focus_moves = [
            cx.on_focus_in(&focus, window, |state, window, cx| {
                state.keyboard = window.last_input_was_keyboard();
                cx.notify();
            }),
            cx.on_focus_out(&focus, window, |state, _, _, cx| {
                state.keyboard = false;
                cx.notify();
            }),
        ];
        Self {
            width: None,
            hovered: false,
            copied: false,
            keyboard: false,
            focus,
            _focus_moves: focus_moves,
        }
    }
}

/// The header of `block`, in its corner: its language, muted, and "Copy
/// code" at its right while the pointer is over the block or the keyboard
/// is on the button. The language waits for the frame after the block's
/// first, which knows how wide the header is.
pub(super) fn header(
    block: &gpui::base::text::CodeBlock,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let key = block.span.map_or(0, |span| span.start);
    let state = window.use_keyed_state((NAME, key), cx, CodeState::new);
    let (width, copied, shown, focus) = {
        let state = state.read(cx);
        let shown = state.hovered || state.copied || state.keyboard;
        (state.width, state.copied, shown, state.focus.clone())
    };
    let theme = cx.theme();
    let language = block
        .lang()
        .filter(|lang| !lang.is_empty())
        .filter(|_| width.is_some())
        .map(|lang| {
            div()
                .pl(px(CODE_INSET - CORNER + TIGHT))
                .font_family(theme.font_family.clone())
                .text_small()
                .text_color(theme.muted_foreground)
                .child(lang)
        });
    // Out from gpui-base's corner to the block's own edges, less `TIGHT`.
    div()
        .debug_selector(move || format!("code-header-{key}"))
        .absolute()
        .top(px(TIGHT - CORNER))
        .right(px(TIGHT - CORNER))
        .h(px(BUTTON))
        .when_some(width, |row, width| row.w(px(width - 2. * TIGHT)))
        .flex()
        .items_center()
        .justify_between()
        .child(watch(&state))
        .child(language.unwrap_or_else(div))
        .child(copy_code(&state, &focus, block.code(), (copied, shown)))
        .into_any_element()
}

/// What tells `state` where the pointer is and how wide the block is: the
/// content mask its hidden overflow sets is the block's bounds, less what
/// is scrolled out of view.
fn watch(state: &Entity<CodeState>) -> impl IntoElement {
    let measuring = state.clone();
    canvas(
        move |_, window, cx| {
            let bounds = window.content_mask().bounds;
            let width = f32::from(bounds.size.width);
            measuring.update(cx, |state, cx| {
                if state.width.is_none_or(|known| (known - width).abs() > 0.5) {
                    state.width = Some(width);
                    cx.notify();
                }
            });
            (
                window.insert_hitbox(bounds, HitboxBehavior::Normal),
                measuring,
            )
        },
        |_, (hitbox, state), window, _| {
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                if phase.capture() {
                    let inside = hitbox.is_hovered(window);
                    state.update(cx, |state, cx| {
                        if state.hovered != inside {
                            state.hovered = inside;
                            state.copied &= inside;
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// "Copy code": copies `code` as written, without its fence or language.
/// See-through while `shown` is false, but still in the tab order, where
/// the keyboard reaching it shows it.
fn copy_code(
    state: &Entity<CodeState>,
    focus: &FocusHandle,
    code: SharedString,
    (copied, shown): (bool, bool),
) -> impl IntoElement {
    let state = state.clone();
    div()
        .track_focus(focus)
        .when(!shown, |corner| corner.opacity(0.))
        .child(
            Button::new("copy-code")
                .ghost()
                .dense()
                .icon(if copied {
                    IconName::Check
                } else {
                    IconName::Copy
                })
                // Copied says so in words beside its check.
                .when(copied, |button| button.label("Copied"))
                .tip(if copied { "Copied" } else { "Copy code" })
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
                    state.update(cx, |state, cx| {
                        state.copied = true;
                        cx.notify();
                    });
                }),
        )
}

#[cfg(test)]
mod tests;
