//! A Markdown file's preview (plan §1.5): a flat frontmatter block draws
//! as a band of keys and values; the body renders as Markdown, scrolled
//! in a virtualized list as wide as the pane, its scrollbar on the pane's
//! right edge and its text in the centred reading column. A relative link opens its file in a tab; an
//! absolute or `~/` one opens read-only, badged; the web is left to the
//! system; one that can't be placed does nothing. An image inside the
//! worktree is drawn from its file; one that leaves it shows its alt text.

use ensemblr_client::FileRef;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::review::markdown_doc::{self, Target};
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState};

/// The band's key column.
const KEY: f32 = 120.;

/// The column the preview reads in: the transcript's reading column with
/// its side padding, centred in the pane as the transcript is.
const MEASURE: f32 = ensemblr_ui::timeline::READING_WIDTH + 2. * SIDE;

/// The room on each side of the column.
const SIDE: f32 = 24.;

/// The preview of `doc`, a Markdown file.
pub(crate) fn preview(review: &Entity<ReviewState>, doc: &CodeDoc, cx: &App) -> AnyElement {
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
    let view = TextView::markdown(SharedString::from(format!("preview-{}", doc.title())), body);
    // A text view's own scrolling, named so the menu scan, which looks for
    // a menu's scroll flag, can tell it apart.
    let view = TextView::scrollable(view, true).on_link_click(move |url, _, _, cx| {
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
    // The view spans the pane, so its scrollbar sits on the pane's edge;
    // its padding keeps the text in the centred column, clear of the bar.
    let room = px(side_room(doc.width() + ensemblr_ui::scrollbars::GUTTER));
    v_flex()
        .size_full()
        .items_center()
        .children((!split.frontmatter.is_empty()).then(|| band(&split.frontmatter, cx)))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .text_reading()
                .child(view.size_full().px(room).py_4()),
        )
        .into_any_element()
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
        .flex_none()
        .w_full()
        .max_w(px(MEASURE))
        .px(px(SIDE))
        .mt_4()
        .child(block)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{MEASURE, SIDE, side_room};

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
