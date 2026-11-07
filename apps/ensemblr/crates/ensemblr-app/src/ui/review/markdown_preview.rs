//! A Markdown file's preview (plan §1.5): a flat frontmatter block draws
//! as a band of keys and values; the body renders as Markdown, scrolled
//! in a virtualized list. A relative link opens its file in a tab; an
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
    v_flex()
        .size_full()
        .items_center()
        .children((!split.frontmatter.is_empty()).then(|| band(&split.frontmatter, cx)))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .max_w(px(MEASURE))
                .px(px(SIDE))
                .py_4()
                .text_reading()
                .child(view),
        )
        .into_any_element()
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
