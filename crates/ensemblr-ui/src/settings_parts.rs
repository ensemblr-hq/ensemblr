//! The pieces every Settings page is built from (phase 15), shaped as
//! Linear's preferences are: a centred [`page`] column of one width with
//! its title, sections under a heading and an optional muted line, and
//! each section's settings as rows in a filled, rounded [`group`], a
//! row's title and one-line description on the left, its control on the
//! right, a hairline inset between rows. Then a fact, code, an alert, a
//! note, chips and key caps; in [`choices`], radios and a picker; in
//! [`nav`], the nav beside the page. Both apps' Settings are built from
//! them (ADR 0116, 0129); Concierge's Harness section, status dot and
//! loading state stay in Concierge.
//!
//! A row holds a sentence at most. A longer explanation goes on the
//! section's line, or behind a link, never in a row.

pub mod choices;
pub mod nav;

use crate::parts::Dense as _;
use crate::space;
use crate::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, StyledText, TextRun, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

/// How wide a fact's label column is.
const FACT_LABEL_WIDTH: f32 = 150.;

/// The least room a row keeps for its words beside what goes with them: a
/// row's label beside its control, a fact's value beside its label. With
/// less, the control or the value goes on a line of its own rather than
/// squeeze the words into a sliver a letter wide.
const WORDS_ROOM: f32 = 160.;

/// How wide a row's picker is at least, and a row's text field: a pane's
/// controls then start in one column, however short a picker's choice.
pub const CONTROL_WIDTH: f32 = 240.;

/// How wide a Settings page's column is at most, whatever the window: at
/// 1440 px a row's description runs in one line beside its control, and a
/// wider window centres the column rather than stretching the rows apart.
/// History and the other pages laid out as Settings share it, so every
/// one starts at the same left edge.
pub const PAGE_WIDTH: f32 = 760.;

/// A Settings page: `title` and an optional muted `line` over `body`, in a
/// column [`PAGE_WIDTH`] wide at most, centred in what holds it. The
/// scrolling stays with the app, which keeps its handle.
pub fn page(
    title: impl Into<SharedString>,
    line: Option<AnyElement>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    page_sized(title, line, body, false, cx)
}

/// How tall a window is, at most, for its Settings page to be [`short`]: a
/// laptop's half-height window.
///
/// [`short`]: page_sized
pub const SHORT_WINDOW: f32 = 640.;

/// A [`page`] that, when `short`, keeps a page's inset above its title and
/// between its title and its sections, not the larger room it has in a tall
/// window, so the first sections' controls stay in view.
pub fn page_sized(
    title: impl Into<SharedString>,
    line: Option<AnyElement>,
    body: impl IntoElement,
    short: bool,
    cx: &App,
) -> Div {
    page_with(title, line, None, body, short, cx)
}

/// A [`page_sized`] with `trailing` at the right of its title's line: a
/// control that sets what the whole page is about, such as whose settings
/// it shows.
pub fn page_with(
    title: impl Into<SharedString>,
    line: Option<AnyElement>,
    trailing: Option<AnyElement>,
    body: impl IntoElement,
    short: bool,
    cx: &App,
) -> Div {
    let (around, under_title) = if short {
        (space::PAGE, space::PAGE)
    } else {
        (space::HERO, space::SECTION)
    };
    h_flex().w_full().justify_center().child(
        v_flex()
            .w_full()
            .max_w(px(PAGE_WIDTH + 2. * space::PAGE))
            .px(px(space::PAGE))
            .pt(px(around))
            .pb(px(around))
            .gap(px(under_title))
            .child(
                v_flex()
                    .px(px(space::CARD))
                    .gap_1()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_page_title()
                                    .child(title.into()),
                            )
                            .children(trailing),
                    )
                    .children(line.map(|line| {
                        div()
                            .text_body()
                            .text_color(cx.theme().muted_foreground)
                            .child(line)
                    })),
            )
            .child(body),
    )
}

/// The room between two of a page's sections: a section step and a line's
/// more, so each heading starts a group of its own and the page doesn't
/// read as one flat list.
pub const SECTION_GAP: f32 = space::SECTION + space::INLINE;

/// A page's sections, one under the other.
#[must_use]
pub fn sections() -> Div {
    v_flex().w_full().gap(px(SECTION_GAP))
}

/// A section: its heading and an optional muted line under it, over
/// `body`. The heading lines up with the rows' words, inside the group's
/// edge. `title` is the heading, `line` the note under it, and `cx` gives the
/// theme. Returns the section.
pub fn section(
    title: &'static str,
    line: Option<&'static str>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .px(px(space::CARD))
                .gap_1()
                .child(div().child(title).text_section())
                .children(line.map(|line| note(line, cx))),
        )
        .child(body)
}

/// A [`section`] with `action`, the button that adds to it, at the right of
/// its heading row, so it belongs to the section rather than floating
/// under its last row.
pub fn section_with_action(
    title: &'static str,
    line: Option<SharedString>,
    action: AnyElement,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    v_flex()
        .gap_3()
        .child(
            h_flex()
                .items_end()
                .gap_4()
                .px(px(space::CARD))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(div().text_section().child(title))
                        .children(line.map(|line| note(line, cx))),
                )
                .child(div().flex_none().child(action)),
        )
        .child(body)
}

/// Rows in a filled, rounded box, a hairline between each two.
pub fn group(rows: Vec<AnyElement>, cx: &App) -> Div {
    card(rules(rows, cx), cx)
}

/// `body` in a [`group`]'s box: filled, rounded and edged.
pub fn card(body: Div, cx: &App) -> Div {
    body.rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(card_fill(cx))
}

/// A group's fill: a step lighter than the page under it in both modes,
/// as Linear's cards are. In light mode the page is all but white, so the
/// card takes the raised controls' white wash.
#[must_use]
pub fn card_fill(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        cx.theme().group_box
    } else {
        crate::chrome::raised_fill_color(cx)
    }
}

/// Rows with a hairline between each two, inset to the rows' words, and
/// no box: a [`group`]'s rows for a box that scrolls, which draws the box
/// itself so its edges stay put while the rows move.
pub fn rules(rows: Vec<AnyElement>, cx: &App) -> Div {
    let color = cx.theme().border;
    v_flex().children(rows.into_iter().enumerate().flat_map(move |(index, row)| {
        (index > 0)
            .then(|| hairline(color))
            .into_iter()
            .chain([row])
    }))
}

/// The line between two rows, inset to their words.
fn hairline(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .h(px(1.))
        .mx(px(space::CARD))
        .bg(color)
        .into_any_element()
}

/// A row: its label and optional description on the left, `control` on
/// the right, and `below` under both. In a pane too narrow for both side
/// by side, `control` goes under the label.
pub fn row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    dimmable_row(label, description, control, below, true, cx)
}

/// A [`row`] whose label is muted when it isn't `enabled`, so a control
/// that can't be used doesn't read as one that can.
pub fn dimmable_row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    enabled: bool,
    cx: &App,
) -> AnyElement {
    marked_row(label, None, description, control, below, enabled, cx)
}

/// A [`dimmable_row`] with `mark` right after its label: a small muted
/// sign of where the value comes from, such as [`file_mark`], so it stays
/// with the words and never competes with the control.
pub fn marked_row(
    label: impl Into<SharedString>,
    mark: Option<AnyElement>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    enabled: bool,
    cx: &App,
) -> AnyElement {
    let text = div()
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .when(!enabled, |label| {
            label.text_color(cx.theme().muted_foreground)
        })
        .child(label.into());
    let label = match mark {
        Some(mark) => div().child(
            h_flex()
                .gap(px(space::TIGHT))
                .items_center()
                .child(text)
                .child(mark),
        ),
        None => text,
    };
    row_of(label, description, control, below, cx)
}

/// A small muted circled i that names, in its tooltip, the file a value
/// is set in: "Set in config.json". Every settings note uses this glyph.
pub fn file_mark(
    id: impl Into<SharedString>,
    tip: impl Into<SharedString>,
    cx: &App,
) -> AnyElement {
    use crate::tooltip::Tipped as _;
    div()
        .id(gpui::ElementId::Name(id.into()))
        .flex_none()
        .child(
            // META, beside the label's small step.
            Icon::new(IconName::Info)
                .xsmall()
                .text_color(cx.theme().muted_foreground),
        )
        .tip(tip.into())
        .into_any_element()
}

/// A [`row`] whose label is one line, cut short with an ellipsis rather
/// than broken mid-word: an Account's address, which has no spaces to wrap
/// at.
pub fn one_line_row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let label = div()
        .truncate()
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .child(label.into());
    row_of(label, description, control, below, cx)
}

/// An [`one_line_row`] for a name the user or a service gave something: the
/// whole of it is in the label's tooltip, which `id` keeps apart from another
/// row's.
pub fn named_row(
    id: impl Into<gpui::ElementId>,
    name: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    use crate::tooltip::Tipped as _;
    let name = name.into();
    let label = div().child(
        div()
            .id(id)
            .truncate()
            .text_body()
            .font_weight(FontWeight::MEDIUM)
            .child(name.clone())
            .tip(name),
    );
    row_of(label, description, control, below, cx)
}

/// A row whose label is `label`, as [`row`] lays it out.
fn row_of(
    label: Div,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_1()
        .px(px(space::CARD))
        .py_3()
        .child(
            h_flex()
                .flex_wrap()
                .gap_x_4()
                .gap_y_1()
                .child(
                    v_flex()
                        .debug_selector(|| "row-words".to_owned())
                        .flex_grow_1()
                        .flex_basis(px(WORDS_ROOM))
                        .min_w_0()
                        .gap_1()
                        .child(label)
                        .children(description.map(|description| note(description, cx))),
                )
                .child(control),
        )
        .children(below)
        .into_any_element()
}

/// Where a row's control would be, for a setting something outside the
/// app decides, such as a Nix configuration (ADR 0143): what it is now,
/// `value`, in a neutral pill behind a lock. It reads as fixed, where a
/// greyed-out switch would read as one that is merely off.
#[must_use]
pub fn locked_value(value: impl Into<SharedString>, cx: &App) -> AnyElement {
    let ink = cx.theme().muted_foreground;
    crate::pill::frame(crate::pill::Tone::Neutral, cx)
        .child(
            Icon::default()
                .path("icons/lock.svg")
                .size(px(crate::icon_size::META))
                .text_color(ink),
        )
        .child(value.into())
        .into_any_element()
}

/// A fact: its label in a column on the left and its value beside it,
/// wrapping, for Diagnostics and About. In a pane too narrow for both side
/// by side, the value goes under the label.
///
/// # Arguments
/// * `label` - The fact's name.
/// * `value` - What the fact is.
/// * `cx` - The app, for the theme.
///
/// # Returns
/// The row, its label column [`FACT_LABEL_WIDTH`] wide.
pub fn fact(label: impl Into<SharedString>, value: impl IntoElement, cx: &App) -> AnyElement {
    fact_row(FACT_LABEL_WIDTH, false, label.into(), value, cx)
}

/// [`fact`] with the label column `width` wide; the label keeps one line.
/// A page whose labels may be longer than [`FACT_LABEL_WIDTH`] in some
/// language takes `width` from [`fact_label_width`], so every row's value
/// starts at one edge.
///
/// # Arguments
/// * `width` - The label column's width in pixels.
/// * `label` - The fact's name.
/// * `value` - What the fact is.
/// * `cx` - The app, for the theme.
///
/// # Returns
/// The row.
pub fn fact_in(
    width: f32,
    label: impl Into<SharedString>,
    value: impl IntoElement,
    cx: &App,
) -> AnyElement {
    fact_row(width, true, label.into(), value, cx)
}

/// The row [`fact`] and [`fact_in`] draw.
///
/// # Arguments
/// * `width` - The label column's width in pixels.
/// * `one_line` - The label keeps one line, for a column measured to hold it;
///   otherwise it wraps inside the column.
/// * `label` - The fact's name.
/// * `value` - What the fact is.
/// * `cx` - The app, for the theme.
///
/// # Returns
/// The row.
fn fact_row(
    width: f32,
    one_line: bool,
    label: SharedString,
    value: impl IntoElement,
    cx: &App,
) -> AnyElement {
    h_flex()
        .flex_wrap()
        .items_start()
        .gap_x_4()
        .gap_y_1()
        .px(px(space::CARD))
        .py_2()
        .child(
            div()
                .w(px(width))
                .flex_none()
                .when(one_line, gpui::Styled::whitespace_nowrap)
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_grow_1()
                .flex_basis(px(WORDS_ROOM))
                .min_w_0()
                .text_body()
                .child(value),
        )
        .into_any_element()
}

/// How wide a fact's label column must be to hold the widest of `labels` on
/// one line, never under [`FACT_LABEL_WIDTH`], so a page whose labels all
/// fit keeps the usual column.
///
/// # Arguments
/// * `labels` - Every label the page's facts show.
/// * `window` - The window, for its text system and font.
///
/// # Returns
/// The column's width in pixels.
pub fn fact_label_width(labels: &[SharedString], window: &Window) -> f32 {
    label_column(
        labels,
        FACT_LABEL_WIDTH,
        crate::type_ramp::BODY.size,
        FontWeight::NORMAL,
        window,
    )
}

/// How wide a column of labels must be to hold the widest on one line, and
/// never under `floor`, so rows that stack share one value edge in any
/// language.
///
/// # Arguments
/// * `labels` - Every label in the column.
/// * `floor` - The least width, in pixels.
/// * `size` - The labels' font size, in pixels.
/// * `weight` - The labels' font weight.
/// * `window` - The window, for its text system and font.
///
/// # Returns
/// The column's width in pixels.
pub fn label_column(
    labels: &[SharedString],
    floor: f32,
    size: f32,
    weight: FontWeight,
    window: &Window,
) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let widest = labels
        .iter()
        .map(|label| {
            let runs = [style.to_run(label.len())];
            f32::from(
                window
                    .text_system()
                    .layout_line(label, px(size), &runs, None)
                    .width,
            )
        })
        .fold(0., f32::max);
    floor.max(widest.ceil() + 1.)
}

/// Text in the code font, for paths and commands. Ligatures are off: the
/// code font joins `://` into one wide glyph that reads as `ssh: //`.
pub fn code(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .font_features(gpui::FontFeatures(std::sync::Arc::new(vec![
            ("calt".into(), 0),
            ("liga".into(), 0),
        ])))
        .text_small()
        .child(text.into())
}

/// A message in `color` over the groups, such as the daemon refusing a
/// change.
pub fn alert(icon: IconName, color: Hsla, text: impl Into<SharedString>, cx: &App) -> AnyElement {
    alert_of(icon, color, text.into(), cx)
}

/// An [`alert`] whose body is `body`, such as text with code in it.
pub fn alert_of(icon: IconName, color: Hsla, body: impl IntoElement, cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(color.opacity(0.28))
        .bg(color.opacity(0.08))
        .text_body()
        .text_color(cx.theme().foreground)
        .child(
            div()
                .pt_0p5()
                .child(Icon::new(icon).small().text_color(color)),
        )
        .child(div().flex_1().min_w_0().child(body))
        .into_any_element()
}

/// A line of small muted text.
pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// A [`note`] with each `backticked` part, a command or a path, in the code
/// font, inline with the words around it.
pub fn note_with_code(text: &str, cx: &App) -> Div {
    let color = cx.theme().muted_foreground;
    div()
        .text_small()
        .text_color(color)
        .child(with_code(text, color, cx))
}

/// `text` in `color`, each `backticked` part in the code font.
pub fn with_code(text: &str, color: Hsla, cx: &App) -> StyledText {
    let theme = cx.theme();
    let mut plain = String::with_capacity(text.len());
    let mut runs = Vec::new();
    for (index, part) in text.split('`').enumerate() {
        if part.is_empty() {
            continue;
        }
        let family = if index % 2 == 1 {
            theme.mono_font_family.clone()
        } else {
            theme.font_family.clone()
        };
        plain.push_str(part);
        runs.push(TextRun {
            len: part.len(),
            font: gpui::font(family),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }
    StyledText::new(plain).with_runs(runs)
}

/// The one disclosure of settings, rows, notices, the sign-in run, the start
/// block and the popovers: a chevron and `label`, in the muted ink with no
/// underline and no accent, that show or hide what follows it, `open` saying
/// which. It is pulled out by its own padding, so its chevron starts on the
/// text edge of what stands above it and its quiet hover fill doesn't end
/// flush on the label. The theme in `cx` gives the button its ink and fills.
/// Returns the button, `id` its id; the caller adds `on_click`.
pub fn disclosure(
    id: impl Into<gpui::ElementId>,
    open: bool,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    crate::composer_frame::quiet(Button::new(id), cx)
        .dense()
        .ml(px(-space::INLINE))
        .icon(if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
        .label(label)
}

/// Hosts or paths as small code-font chips that wrap, for a list read at a
/// glance rather than row by row: a fill and no edge, close together, so a
/// long list stays a block rather than a wall of boxes.
pub fn chips(items: &[String], cx: &App) -> Div {
    h_flex()
        .flex_wrap()
        .gap_1()
        .children(items.iter().map(|item| {
            div()
                .px_2()
                .py_1()
                .rounded(cx.theme().radius * 0.5)
                .bg(cx.theme().secondary)
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .text_color(cx.theme().secondary_foreground)
                .child(item.clone())
        }))
}

/// A chord's keys, `["Ctrl", "Shift", "N"]` or `["⌘", "N"]`, as one
/// [`crate::parts::keycap`]: `Ctrl+Shift+N`, `⌘N`, as the sidebar and the
/// menus write it.
pub fn key_caps(caps: &[String], cx: &App) -> Div {
    crate::parts::keycap(chord_text(caps), cx)
}

/// A chord's keys as one line: the Mac's symbols run together, the words
/// joined with `+`.
#[must_use]
pub fn chord_text(caps: &[String]) -> String {
    let mac = caps
        .iter()
        .any(|cap| cap.chars().count() == 1 && cap.starts_with(MAC_MODIFIERS));
    caps.join(if mac { "" } else { "+" })
}

/// The caps of a global shortcut's keys as the desktop describes them,
/// such as "Ctrl+Alt+Space", or as macOS writes them, its modifier symbols
/// run together: "⌃⌥Space". Any other description is one cap. A `+` that is
/// the key itself, written as its separators are, as in "Meta++" or
/// "Meta + +", is a cap of its own; "Meta+ +" holds an empty field instead.
/// Returns the caps.
pub fn caps_of_trigger(keys: &str) -> Vec<String> {
    if !keys.contains('+') {
        let key = keys.trim_start_matches(MAC_MODIFIERS);
        let modifiers = keys
            .chars()
            .take_while(|symbol| MAC_MODIFIERS.contains(symbol))
            .map(String::from);
        return modifiers
            .chain((!key.trim().is_empty()).then(|| key.trim().to_owned()))
            .collect();
    }
    let plus = keys
        .strip_suffix('+')
        .filter(|held| held.is_empty() || held.ends_with('+') || held.ends_with(" + "));
    plus.unwrap_or(keys)
        .split('+')
        .map(str::trim)
        .filter(|cap| !cap.is_empty())
        .chain(plus.map(|_| "+"))
        .map(str::to_owned)
        .collect()
}

/// The symbols macOS writes modifier keys with.
const MAC_MODIFIERS: [char; 4] = ['⌃', '⌥', '⇧', '⌘'];

#[cfg(test)]
mod tests {
    use super::{caps_of_trigger, chord_text};

    #[test]
    fn a_chord_reads_as_its_platform_writes_it_in_one_cap() {
        let caps = |keys: &[&str]| keys.iter().map(|key| (*key).to_owned()).collect::<Vec<_>>();
        assert_eq!(chord_text(&caps(&["⌘", ","])), "⌘,");
        assert_eq!(chord_text(&caps(&["⌥", "⌘", "↓"])), "⌥⌘↓");
        assert_eq!(chord_text(&caps(&["Ctrl", ","])), "Ctrl+,");
        assert_eq!(chord_text(&caps(&["Esc"])), "Esc");
    }

    #[test]
    fn a_plus_key_keeps_a_cap_of_its_own() {
        assert_eq!(caps_of_trigger("Meta++"), ["Meta", "+"]);
        assert_eq!(caps_of_trigger("Meta + +"), ["Meta", "+"]);
        assert_eq!(caps_of_trigger("Meta+ +"), ["Meta"]);
        assert_eq!(caps_of_trigger("+"), ["+"]);
        assert_eq!(caps_of_trigger("Ctrl+Alt+Space"), ["Ctrl", "Alt", "Space"]);
    }
}
