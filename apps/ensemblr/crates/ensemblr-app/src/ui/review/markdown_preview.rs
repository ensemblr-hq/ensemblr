//! A Markdown file's preview (plan §1.5): a flat frontmatter block draws
//! as a band of keys and values; the body renders as Markdown, scrolled
//! in a box as wide as the pane, its scrollbar on the pane's right edge
//! and its text in the centred reading column. Up to [`WHOLE_UP_TO`]
//! lines, the room above the first line and below the last scrolls with
//! the text, so scrolled text runs to the pane's edges; a longer file
//! scrolls in a virtualized list. A relative link opens its file in a tab; an
//! absolute or `~/` one opens read-only, badged; the web is left to the
//! system; one that can't be placed does nothing. An image inside the
//! worktree is drawn from its file; one that leaves it shows its alt text.

use ensemblr_client::FileRef;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::base::ScrollBounce;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, div, px, relative,
};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::review::markdown_doc::{self, Target};
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState};

/// The band's key column.
const KEY: f32 = 120.;

/// The most of the pane's height the band takes; a longer one scrolls,
/// so the body stays in reach in the smallest window.
const BAND_SHARE: f32 = 0.4;

/// The column the preview reads in: the transcript's reading column with
/// its side padding, centred in the pane as the transcript is.
const MEASURE: f32 = ensemblr_ui::timeline::READING_WIDTH + 2. * SIDE;

/// The room on each side of the column.
const SIDE: f32 = 24.;

/// The longest file, in lines, whose preview is laid out whole; a longer
/// one scrolls the text view's own list, which builds only what shows.
const WHOLE_UP_TO: u32 = 800;

/// The preview of `doc`, a Markdown file, scrolled by `scroll`.
pub(crate) fn preview(
    review: &Entity<ReviewState>,
    doc: &CodeDoc,
    scroll: &ScrollHandle,
    cx: &App,
) -> AnyElement {
    let Content::File {
        lines: Some(lines),
        root,
        ..
    } = doc.content()
    else {
        return gpui::Empty.into_any_element();
    };
    let text = lines.text().clone();
    let split = markdown_doc::split(&text);
    let document = doc.path().cloned();
    let workspace = doc.workspace();
    let opener = review.clone();
    let body: SharedString = match &document {
        Some(document) => {
            markdown_doc::rewrite_images(split.body, document, root.as_deref()).into()
        }
        None => split.body.to_owned().into(),
    };
    let title = doc.title();
    let whole = lays_out_whole(lines.len());
    let view = TextView::markdown(SharedString::from(format!("preview-{title}")), body);
    // GPUI fetches a path-like image URI over HTTP: a worktree image the
    // rewrite made a path under `root` is drawn from that file, within the
    // picture budget: a small GIF can unpack into gigabytes.
    let images = root.clone();
    let view = view.image_source(move |uri| {
        markdown_doc::local_image(uri, images.as_deref())
            .map_or_else(|| uri.clone().into(), ensemblr_ui::bounded_image::source)
    });
    let view = view.on_link_click(move |url, _, _, cx| {
        let Some(document) = &document else { return };
        match markdown_doc::resolve(document, url) {
            Target::Web(url) => cx.open_url(&url),
            Target::Workspace(path) => opener.update(cx, |review, cx| {
                review.open(
                    Preview::File {
                        workspace,
                        file: FileRef::Workspace { path },
                    },
                    cx,
                );
            }),
            Target::Outside(path) => opener.update(cx, |review, cx| {
                review.open(
                    Preview::File {
                        workspace,
                        file: FileRef::External { path: path.into() },
                    },
                    cx,
                );
            }),
            Target::Plain => {}
        }
    });
    // The box spans the pane, so its scrollbar sits on the pane's edge;
    // the text's padding keeps it in the centred column, clear of the bar.
    let room = px(side_room(doc.width() + ensemblr_ui::scrollbars::GUTTER));
    let pane = div().flex_1().min_h_0().w_full().text_reading();
    let pane = if whole {
        // Laid out whole, not as the text view's own list: that list keeps
        // its padding outside what scrolls, cutting the text off short of
        // the edges.
        let scrolled = div()
            .id(SharedString::from(format!("preview-scroll-{title}")))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .child(view.w_full().px(room).py_4());
        pane.relative()
            .child(ScrollBounce::new(
                SharedString::from(format!("preview-bounce-{title}")),
                scroll,
                scrolled,
            ))
            .child(ensemblr_ui::scrollbars::pane_edge(scroll))
    } else {
        // shortcut: past WHOLE_UP_TO lines the padding stays put, upgrade when gpui-base's TextView lets its list carry padding
        // A text view's own scrolling, named so the menu scan, which looks
        // for a menu's scroll flag, can tell it apart.
        pane.child(TextView::scrollable(view, true).size_full().px(room).py_4())
    };
    v_flex()
        .size_full()
        .items_center()
        .children((!split.frontmatter.is_empty()).then(|| band(&split.frontmatter, cx)))
        .child(pane)
        .into_any_element()
}

/// Whether a body `lines` long is laid out whole, its padding scrolling
/// with it, rather than built only where it shows.
const fn lays_out_whole(lines: u32) -> bool {
    lines <= WHOLE_UP_TO
}

/// The room on each side of the text in a pane `pane` wide: the column,
/// at most [`MEASURE`], centred, and [`SIDE`] inside it.
fn side_room(pane: f32) -> f32 {
    (pane - MEASURE).max(0.) / 2. + SIDE
}

/// The frontmatter's band: a sunken block of keys and values.
fn band(entries: &[(&str, &str)], cx: &App) -> AnyElement {
    let block = v_flex()
        .px_3()
        .py_2()
        .gap_1()
        .rounded_lg()
        .bg(cx.theme().muted)
        .text_body()
        .children(entries.iter().map(|(key, value)| {
            h_flex()
                .gap_3()
                .items_start()
                .child(
                    div()
                        .w(px(KEY))
                        .flex_none()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_small()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().muted_foreground)
                        .child((*key).to_owned()),
                )
                .child(div().min_w_0().child((*value).to_owned()))
        }));
    div()
        .id("preview-frontmatter")
        .flex_none()
        .max_h(relative(BAND_SHARE))
        .overflow_y_scroll()
        .w_full()
        .max_w(px(MEASURE))
        .px(px(SIDE))
        .mt_4()
        .child(block)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{MEASURE, SIDE, WHOLE_UP_TO, lays_out_whole, side_room};

    #[test]
    fn a_file_up_to_the_cap_is_laid_out_whole_and_a_longer_one_is_not() {
        assert!(lays_out_whole(0));
        assert!(lays_out_whole(WHOLE_UP_TO));
        assert!(!lays_out_whole(WHOLE_UP_TO + 1));
    }

    #[test]
    fn a_wide_pane_centres_the_column_and_a_narrow_one_keeps_its_side_room() {
        assert!((side_room(MEASURE + 200.) - (100. + SIDE)).abs() < f32::EPSILON);
        assert!((side_room(300.) - SIDE).abs() < f32::EPSILON);
    }

    #[test]
    fn the_text_keeps_clear_of_the_panes_scrollbar() {
        assert!(side_room(0.) >= ensemblr_ui::scrollbars::GUTTER);
    }
}
