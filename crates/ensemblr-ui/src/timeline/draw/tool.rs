//! A tool call: one 28 px line, the kind's icon, the verb, the target, and
//! at the right edge the duration, with a mark only where the call still
//! runs, failed, waits for the user or was stopped. One click opens its
//! input and the start of its output under it (`tool_detail`).

use std::path::PathBuf;

use crate::tooltip::{Tip, Tipped as _};
use gpui::{
    AnyElement, App, Div, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::focus::Reach as _;
use crate::parts::Dense as _;
use crate::probe::Probe as _;

use super::{Column, frame, read_image, tool_detail};
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::actions::{FilePlace, OpenTab, TabShown};
use crate::timeline::model::{
    CallState, ChatTab, Id, RichResult, ToBackground, ToolCall, ToolKind,
};
use crate::timeline::preset::{RichResults, ToolLine};
use crate::timeline::words;
use crate::words::msg;

/// The line of `call`, and once opened what it opens to.
///
/// A shell command or a path shortened for the line shows whole in a tip in
/// the mono font, wrapping anywhere, unless the path is a link with a tip of
/// its own.
///
/// `column` holds the preset and actions, `id` names the row, `call` is the
/// tool call. Returns the line, with its detail under it when open.
pub(super) fn call(column: &Column, id: &Id, call: &ToolCall, cx: &mut App) -> AnyElement {
    let key = id.key.clone();
    let mut line = frame::line("tool", id, cx)
        .debug_selector(move || format!("tool-{key}"))
        .child(frame::icon(icon_of(call), cx))
        .child(words_of(column, id, call, cx))
        .children(counts(column, call, cx))
        .child(
            to_background(column, id, call)
                .unwrap_or_else(|| end(column, call, cx).into_any_element()),
        )
        .child(frame::chevron(call.open, cx))
        .probe(format!("tool-{}", id.key));
    let linked = path_link_of(column, call).is_some();
    if let Some(full) = call.target_full.clone().filter(|_| !linked) {
        line = line.tip(Tip::code(full));
    }
    let line = frame::toggles(line, column, id, cx).into_any_element();
    let line = match (&call.file, &column.actions.wrap_file) {
        (Some(path), Some(wrap)) => wrap(id, path, FilePlace::Call, line, cx),
        _ => line,
    };
    if !call.open {
        return line;
    }
    let detail = match &call.image {
        Some(image) => read_image::detail(column, id, call, image, cx),
        None => tool_detail::detail(column, id, call, cx),
    };
    v_flex().child(line).child(detail).into_any_element()
}

/// The line's icon, which `frame::icon` sizes: the picture's for an image
/// read, else its kind's.
fn icon_of(call: &ToolCall) -> gpui_component::Icon {
    if call.image.is_some() {
        gpui::assets::IconName::Image.into()
    } else {
        frame::kind_icon(&call.kind)
    }
}

/// The verb and the target: one sentence under the plain preset, the verb
/// in ink and the target in mono under the technical one.
fn words_of(column: &Column, id: &Id, call: &ToolCall, cx: &App) -> Div {
    if matches!(call.kind, ToolKind::Control { .. } | ToolKind::Worktree) {
        return control_words(column, id, call, cx);
    }
    match column.preset.tool_line {
        ToolLine::Plain => {
            let sentence: SharedString = match (&call.target, &call.verb_after) {
                (Some(target), Some(after)) => format!("{}{target}{after}", call.verb).into(),
                (Some(target), None) => format!("{} {target}", call.verb).into(),
                (None, _) => call.verb.clone(),
            };
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().foreground)
                .child(sentence)
        }
        ToolLine::Technical => h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .gap_2()
            .children(
                Some(call.verb.trim().to_owned())
                    .filter(|verb| !verb.is_empty())
                    .map(|verb| frame::strong(verb, cx)),
            )
            .children(
                call.target
                    .clone()
                    .map(|target| target_of(column, id, call, target, cx)),
            )
            .children(
                call.verb_after
                    .as_ref()
                    .map(|after| after.trim())
                    .filter(|after| !after.is_empty())
                    .map(|after| frame::strong(after.to_owned(), cx)),
            ),
    }
}

/// The action and file a path link opens, when the technical line is drawn
/// by a column that can open a tab and the call names a file.
fn path_link_of(column: &Column, call: &ToolCall) -> Option<(OpenTab, PathBuf)> {
    if column.preset.tool_line != ToolLine::Technical || call.target.is_none() {
        return None;
    }
    column.actions.open_tab.clone().zip(call.file.clone())
}

/// The target in mono: a quiet link that opens the call's file in a tab
/// when `path_link_of` allows, else plain text.
///
/// At rest it looks like plain text. While the pointer is anywhere on the
/// line the path takes an underline in its own ink; under the pointer the path alone
/// takes link ink and a link-coloured underline, which wins over the line's;
/// a press dims it. It is as tall as the line, so a press anywhere in the
/// band over the path opens it rather than folding the call. The
/// keyboard rings the path alone. Its tip says "Open
/// in a tab" and shows the full path in mono only when the shown one was
/// shortened.
///
/// `column`, `id` and `call` say where the line is; `target` is the shown
/// path. Returns the link, or plain mono text.
fn target_of(
    column: &Column,
    id: &Id,
    call: &ToolCall,
    target: SharedString,
    cx: &App,
) -> AnyElement {
    let Some((open, file)) = path_link_of(column, call) else {
        return frame::mono(target, cx).flex_1().into_any_element();
    };
    let full = call.target_full.clone().unwrap_or_else(|| target.clone());
    let shown = TabShown::of(call);
    let key = format!("tool-path-{}", id.key);
    let probe_name = if call.target_full.is_some() {
        "tool-path-detail"
    } else {
        "tool-path"
    };
    let id = id.clone();
    let hovered = cx.theme().link;
    let tip = Tip::new(words::OPEN_IN_TAB.get());
    let tip = match &call.target_full {
        Some(full) => tip.detail(full.clone()),
        None => tip,
    };
    let link = h_flex()
        .h_full()
        .min_w_0()
        .child(frame::mono(target, cx))
        .probe(probe_name)
        .id(frame::element_id("tool-path", &id))
        .relative()
        .rounded_sm()
        .cursor_pointer()
        .group_hover(frame::LINE_GROUP, gpui::Styled::underline)
        .hover(move |style| {
            style
                .text_color(hovered)
                .underline()
                .text_decoration_color(hovered)
        })
        .active(|style| style.opacity(frame::PRESSED_OPACITY))
        .debug_selector(move || key)
        .aria_label(words::open_file_in_tab(&full))
        .tip(tip)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            open(&id, &file, shown, window, cx);
        })
        .reachable();
    h_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(link)
        .into_any_element()
}

/// Draws the control action, optional chat tab, and description in a single ledger row.
fn control_words(column: &Column, id: &Id, call: &ToolCall, cx: &App) -> Div {
    let tab = match &call.kind {
        ToolKind::Control { tab, .. } => tab.as_deref(),
        _ => None,
    };
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .child(
            frame::strong(call.verb.clone(), cx)
                .flex_shrink_1()
                .min_w_0()
                .truncate(),
        )
        .children(tab.and_then(|tab| tab_title(column, id, tab, cx)))
        .children(
            call.target
                .clone()
                .map(|target| div().min_w_0().truncate().child(target)),
        )
}

/// Draws the named tab. An open tab in a column that can act is a link the
/// user can focus: link ink, underlined on hover, with the keyboard ring and
/// no button fill, so the link and the row's own hover read as two targets.
/// A closed or unknown tab is muted ink, so it doesn't look like a dead link.
fn tab_title(column: &Column, id: &Id, tab: &ChatTab, cx: &App) -> Option<AnyElement> {
    let title = tab.title.clone()?;
    let Some(focus) = column.actions.focus_chat_tab.as_ref().filter(|_| tab.open) else {
        return Some(
            div()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().muted_foreground)
                .child(title)
                .into_any_element(),
        );
    };
    let focus = focus.clone();
    let tab = tab.id.clone();
    let key = format!("tool-tab-{}", id.key);
    Some(
        div()
            .id(SharedString::from(key.clone()))
            .relative()
            .min_w_0()
            .truncate()
            .rounded_sm()
            .cursor_pointer()
            .text_color(cx.theme().link)
            .hover(gpui::Styled::underline)
            .debug_selector(move || key)
            .role(gpui::Role::Link)
            .aria_label(words::focus_tab(&title))
            .child(title.clone())
            .tip(Tip::new(words::focus_tab(&title)))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                focus(&tab, window, cx);
            })
            .reachable()
            .into_any_element(),
    )
}

/// What a line says before its end: an edit's +/− and a test run's counts,
/// where the preset shows them.
fn counts(column: &Column, call: &ToolCall, cx: &App) -> Option<Div> {
    let tests = match (&call.rich, column.preset.rich_results) {
        (Some(RichResult::Tests(run)), RichResults::DiffsAndTests) => Some(run),
        _ => None,
    };
    if let Some(run) = tests {
        let tone = if run.failed > 0 {
            marks::tone_color(Tone::Failed, cx)
        } else {
            cx.theme().muted_foreground
        };
        return Some(frame::figure(words::tests(run.passed, run.failed), cx).text_color(tone));
    }
    let (added, removed) = call.counts.filter(|_| column.preset.edit_counts)?;
    Some(frame::plus_minus(added, removed, cx))
}

/// The room a dense button keeps on either side of its label.
const LABEL_INSET: f32 = crate::space::INLINE;

/// The button that moves the command of `call` at `id` to the background,
/// through `column`'s action: none unless the call runs and offers it. It
/// stands where the line's end would, its label in the column the durations
/// end in, doesn't open the line, and is off from the press until the app has
/// an answer.
fn to_background(column: &Column, id: &Id, call: &ToolCall) -> Option<AnyElement> {
    let act =
        column.actions.to_background.clone().filter(|_| {
            call.state == CallState::Running && call.to_background != ToBackground::No
        })?;
    let (key, line) = (format!("to-background-{}", id.key), id.clone());
    let button = Button::new(frame::element_id("to-background", id))
        .ghost()
        .dense()
        .label(words::MOVE_TO_BACKGROUND)
        .loading(call.to_background == ToBackground::Asked)
        .tip(words::MOVE_TO_BACKGROUND_TIP)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            act(&line, window, cx);
        });
    let probed = key.clone();
    Some(
        div()
            .debug_selector(move || key)
            .relative()
            .flex_none()
            .mr(px(-LABEL_INSET))
            .child(button)
            .probe(probed)
            .into_any_element(),
    )
}

/// The line's end: its mark where it has one, then its duration.
fn end(column: &Column, call: &ToolCall, cx: &App) -> Div {
    let duration = call
        .duration
        .map(|took| frame::timed(frame::figure(words::duration(took), cx), column));
    let row = h_flex().flex_none().gap_2();
    match &call.state {
        // The diamond and its words, as Stopped and Refused have theirs, so
        // the mark is never read alone (docs/timeline.md). A duration here
        // is how long it has waited, as a stopwatch reads.
        CallState::AwaitingApproval => row
            .child(marks::mark(Shape::NeedsYou, Tone::Needs, cx))
            .child(frame::label(words::WAITING_FOR_YOU, cx))
            .children(call.duration.map(|waited| {
                frame::tabular(div())
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("· {}", words::elapsed(waited)))
            })),
        // A failed call's duration shows with its mark, whatever the preset.
        CallState::Failed { .. } => row.children(frame::state_mark(&call.state, cx)).children(
            call.duration
                .map(|took| frame::figure(words::duration(took), cx)),
        ),
        // Stopped and refused say so in words, so the mark isn't read alone.
        CallState::Stopped => row
            .children(frame::state_mark(&call.state, cx))
            .child(frame::label(msg("ui-timeline-draw-stopped"), cx)),
        CallState::Refused => row
            .children(frame::state_mark(&call.state, cx))
            .child(frame::label(msg("ui-timeline-draw-refused"), cx)),
        state => row
            .children(frame::state_mark(state, cx))
            .children(duration),
    }
}

#[cfg(test)]
mod tests;
