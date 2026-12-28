//! The code surface's header (plan §3.2): the file, its status and
//! `+a −r`, the Outside workspace badge; the toolbar (unified or split,
//! wrap, hidden characters, whole file, a Markdown file's preview or
//! source, Viewed); and the notices under it: a side over the display
//! limit, a binary file, a conflict with Ask the agent to resolve.

use ensemblr_client::ConflictKind;
use ensemblr_core::review::ChangeStatus;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex};

use crate::command::CommandId;
use crate::command::review::ReviewCommand;
use crate::model::review::language;
use crate::model::review::notices::{FileNotice, diff_truncated_lines, file_notice};
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Prefs, ReviewState};
use crate::strings::review::{self as review_words, surface as words};
use crate::ui::review::{commands, parts};
use crate::ui::sidebar::nav::tip_with_keys;

/// The header's height (DL §2.8: the strips are 36).
pub(super) const HEIGHT: f32 = 36.;

/// How much faster the folder shrinks than the file's name, so a header
/// too narrow for both cuts the folder away first.
const FOLDER_GIVES_WAY: f32 = 64.;

/// A toolbar toggle that runs `command`: an icon, named by its tooltip,
/// lit in the accent while on, as Plan and AFK are.
fn toggle(
    id: &'static str,
    icon: impl Into<Icon>,
    tip: &'static str,
    on: bool,
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    cx: &App,
) -> Button {
    let review = review.clone();
    let button = Button::new(id)
        .ghost()
        .dense()
        .icon(icon)
        .tip(tip_with_keys(tip, CommandId::Review(command)))
        .debug_selector(move || id.to_owned())
        .on_click(move |_, window, cx| commands::run(command, &review, window, cx));
    ensemblr_ui::state::toggle(button, on, cx)
}

/// A two-way choice as one segmented control: a sunken track, the chosen
/// side raised, as Settings' segmented controls draw.
fn segments(sides: [Button; 2], cx: &App) -> impl IntoElement {
    let (track, _) = ensemblr_ui::settings_parts::choices::segment_fills(cx);
    h_flex()
        .flex_none()
        .p(px(ensemblr_ui::settings_parts::choices::SEGMENT_INSET))
        .gap(px(ensemblr_ui::settings_parts::choices::SEGMENT_INSET))
        .rounded(cx.theme().radius)
        .bg(track)
        .children(sides)
}

/// One side of a two-way choice: runs `command` only when it isn't the
/// one chosen already.
fn choice(
    id: &'static str,
    label: &'static str,
    chosen: bool,
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    cx: &App,
) -> Button {
    let review = review.clone();
    let (_, thumb) = ensemblr_ui::settings_parts::choices::segment_fills(cx);
    let radius = cx.theme().radius - px(ensemblr_ui::settings_parts::choices::SEGMENT_INSET);
    Button::new(id)
        .ghost()
        .dense()
        .label(label)
        .rounded(radius)
        .when(chosen, |button| {
            button
                .bg(thumb)
                .border_1()
                .border_color(ensemblr_ui::chrome::raised_edge(cx))
                .text_color(cx.theme().foreground)
        })
        .on_click(move |_, window, cx| {
            if !chosen {
                commands::run(command, &review, window, cx);
            }
        })
}

/// The header.
pub(super) fn header(
    doc: &CodeDoc,
    review: &Entity<ReviewState>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let title = doc.title();
    let (dir, name) = match title.rsplit_once('/') {
        Some((dir, name)) => (Some(dir.to_owned()), name.to_owned()),
        None => (None, title.clone()),
    };
    let (status, lines, outside) = match doc.content() {
        Content::Diff { diff, conflict, .. } => (
            Some(if conflict.is_some() {
                ChangeStatus::Conflicted
            } else {
                diff.status.clone()
            }),
            diff.lines,
            false,
        ),
        Content::File { answer, .. } => (None, None, answer.outside),
        Content::Loading | Content::Failed(_) => (None, None, false),
    };
    let glyph = ensemblr_ui::file_icon::file(&name);
    parts::hairline_bottom(h_flex(), window, cx)
        .h(px(HEIGHT))
        .flex_none()
        .px_3()
        .gap_2()
        .children(
            status
                .as_ref()
                .map(|status| parts::status_letter(status, cx)),
        )
        .child(
            h_flex()
                .min_w_0()
                .gap_2()
                .child(glyph.render(px(14.)))
                .child(
                    // Cut with an ellipsis rather than run under the stats
                    // and the toolbar, but only once the folder is gone.
                    div()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .when(
                            status == Some(ChangeStatus::Deleted),
                            gpui::Styled::line_through,
                        )
                        .child(name),
                )
                .children(dir.map(|dir| {
                    div()
                        .min_w_0()
                        .flex_shrink(FOLDER_GIVES_WAY)
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(dir)
                })),
        )
        .when(outside, |row| {
            row.child(parts::pill(parts::Tone::Neutral, words::OUTSIDE, cx))
        })
        .children(parts::diff_stats(lines, cx))
        .child(div().flex_1())
        .child(toolbar(doc, review, cx))
        .into_any_element()
}

/// Under this width the toolbar folds wrap, hidden characters and whole
/// file into the View menu.
const COMPACT_UNDER: f32 = 720.;

/// The View menu: the toggles that don't fit, each checked while on.
fn view_menu(
    prefs: Prefs,
    diff: bool,
    source: bool,
    review: &Entity<ReviewState>,
) -> impl IntoElement + use<> {
    let review = review.clone();
    Button::new("surface-view")
        .probe("surface-view")
        .ghost()
        .dense()
        .label(words::VIEW)
        .dropdown_caret(true)
        .dropdown_menu(move |menu, window, cx| {
            let item = |label: &'static str, on: bool, command: ReviewCommand| {
                let review = review.clone();
                Row::new(label)
                    .checked(on)
                    .on_click(move |_, window, cx| commands::run(command, &review, window, cx))
            };
            let rows = Menu::new();
            let rows = if source {
                rows.row(item(
                    words::MENU_WRAP.get(),
                    prefs.wrap,
                    ReviewCommand::ToggleWrap,
                ))
                .row(item(
                    words::MENU_HIDDEN.get(),
                    prefs.hidden,
                    ReviewCommand::ToggleHiddenChars,
                ))
            } else {
                rows
            };
            let rows = if diff {
                rows.row(item(
                    words::MENU_WHOLE.get(),
                    prefs.whole,
                    ReviewCommand::ToggleFileMode,
                ))
            } else {
                rows
            };
            rows.build(menu, window, cx)
        })
}

/// The toolbar.
fn toolbar(doc: &CodeDoc, review: &Entity<ReviewState>, cx: &App) -> AnyElement {
    let prefs: Prefs = review.read(cx).prefs();
    // A picture shows no rows: the text's toggles have nothing to act on.
    let picture = doc.shown_picture(prefs.source).is_some();
    let diff = doc.content_is_diff() && !picture;
    // Markdown and an SVG show a preview of their text, or the text.
    let markdown =
        !doc.content_is_diff() && (language::is_markdown(&doc.title()) || doc.picture_has_source());
    let source = !picture && (!markdown || prefs.source);
    let split_on = prefs.split && doc.can_split();
    // The doc measures its rows, which leave the scrollbar's strip.
    let compact = doc.width() > 0. && doc.width() + ensemblr_ui::scrollbars::GUTTER < COMPACT_UNDER;
    // Viewed marks are the root's, as is the list that holds them then.
    let marks = doc.worktree().is_none() && !review.read(cx).read_only();
    let viewed = doc.path().filter(|_| marks).and_then(|path| {
        let list = review.read(cx).shown().changes.as_deref()?;
        list.files
            .iter()
            .any(|file| &file.path == path)
            .then(|| list.viewed.contains(path))
    });
    h_flex()
        .flex_none()
        .gap_1()
        .when(diff, |bar| {
            bar.child(segments(
                [
                    choice("surface-unified", words::UNIFIED.get(), !split_on, ReviewCommand::ToggleSplit, review, cx),
                    choice("surface-split", words::SPLIT.get(), split_on, ReviewCommand::ToggleSplit, review, cx)
                        .disabled(!doc.can_split())
                        .when(!doc.can_split(), |button| button.tip(words::SPLIT_NARROW)),
                ],
                cx,
            ))
            .child(div().w(px(ensemblr_ui::space::INLINE)))
        })
        .when(markdown, |bar| {
            bar.child(segments(
                [
                    choice("surface-preview", words::PREVIEW.get(), !prefs.source, ReviewCommand::ToggleMarkdownSource, review, cx),
                    choice("surface-source", words::SOURCE.get(), prefs.source, ReviewCommand::ToggleMarkdownSource, review, cx),
                ],
                cx,
            ))
            .child(div().w(px(ensemblr_ui::space::INLINE)))
        })
        // A Markdown preview draws prose: wrap and hidden characters are the
        // source's. On a narrow surface they fold into one View menu, so
        // the file's name and folder keep their room.
        .when(compact && (diff || source), |bar| {
            bar.child(view_menu(prefs, diff, source, review))
        })
        .when(!compact && source, |bar| {
            bar.child(toggle("surface-wrap", Icon::default().path("icons/wrap-text.svg"), words::WRAP.get(), prefs.wrap, ReviewCommand::ToggleWrap, review, cx))
                .child(toggle("surface-hidden", IconName::Eye, words::HIDDEN.get(), prefs.hidden, ReviewCommand::ToggleHiddenChars, review, cx))
        })
        .when(!compact && diff, |bar| {
            bar.child(toggle("surface-whole", Icon::default().path("icons/unfold-vertical.svg"), words::WHOLE.get(), prefs.whole, ReviewCommand::ToggleFileMode, review, cx))
        })
        .children(viewed.map(|viewed| {
            let review = review.clone();
            div().pl_2().child(
                Checkbox::new("surface-viewed")
                    .checked(viewed)
                    .label(words::VIEWED.get())
                    .on_click(move |_, window, cx| {
                        commands::run(ReviewCommand::ToggleViewed, &review, window, cx);
                    }),
            )
        }))
        .into_any_element()
}

/// The notices under the header: a truncated side, a binary file, a
/// conflict and its one action.
///
/// # Parameters
/// - `doc`: the open file or diff.
/// - `review`: the review state, for the split preference.
/// - `cx`: the app context.
///
/// # Returns
/// The notice strips, top to bottom.
pub(super) fn notices(doc: &CodeDoc, review: &Entity<ReviewState>, cx: &App) -> Vec<AnyElement> {
    let strip = |text: String| {
        div()
            .flex_none()
            .px_3()
            .py_1()
            .bg(cx.theme().muted)
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(text)
            .into_any_element()
    };
    let mut notices = Vec::new();
    match doc.content() {
        Content::Diff {
            old, new, conflict, ..
        } => {
            if old.meta.binary || new.meta.binary {
                let size = |meta: &ensemblr_client::TextMeta| {
                    meta.hash.map(|_| review_words::size(meta.bytes))
                };
                notices.push(strip(words::binary(size(&old.meta), size(&new.meta))));
            }
            if let Some(lines) = diff_truncated_lines(&old.meta, &new.meta) {
                notices.push(strip(words::truncated(lines)));
            }
            if let Some(kind) = conflict {
                let split = review.read(cx).prefs().split && doc.can_split();
                notices.push(conflict_bar(*kind, split, review, cx));
            }
        }
        Content::File { answer, .. } => match file_notice(answer) {
            FileNotice::Truncated(lines) => notices.push(strip(words::truncated(lines))),
            FileNotice::Binary => notices.push(strip(words::binary(
                None,
                Some(review_words::size(answer.bytes)),
            ))),
            FileNotice::None => {}
        },
        Content::Loading | Content::Failed(_) => {}
    }
    notices
}

/// A conflict's line: which kind, where each side shows, and Ask the agent
/// to resolve.
fn conflict_bar(
    kind: ConflictKind,
    split: bool,
    review: &Entity<ReviewState>,
    cx: &App,
) -> AnyElement {
    let review = review.clone();
    h_flex()
        .flex_none()
        .px_3()
        .py_1()
        .gap_3()
        .bg(cx.theme().muted)
        .text_small()
        .child(div().flex_1().min_w_0().child(words::conflict(kind, split)))
        .child(
            Button::new("conflict-ask")
                .dense()
                .outline()
                .label(words::ASK_AGENT)
                .on_click(move |_, window, cx| {
                    commands::run(ReviewCommand::ResolveConflicts, &review, window, cx);
                }),
        )
        .into_any_element()
}
