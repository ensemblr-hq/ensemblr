//! A paragraph of pictures, videos or a link card, drawn from what the
//! resolver answers: a picture as a preview the column's width at most and
//! [`MAX_HEIGHT`] tall, its alt text under it; a video as its poster or a
//! tile with a play button; a link as a card. What the resolver didn't
//! show is a placeholder that names it and says why.

use crate::bounded_image;
use crate::tooltip::{Tip, Tipped as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, EntityId, ImageCacheError, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, RenderImage, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, canvas, div, img, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::{MarkdownNode, TextView};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

use super::media::{Media, Opened, Resolver, is_web, name_of, openable};
use super::parse::{self, Kind, Reference};
use super::store;
use crate::parts::Dense as _;
use crate::state::Fill;
use crate::type_ramp::TypeRamp as _;
use crate::words::msg;
use ensemblr_lang::Msg;

/// The tallest a picture's preview is.
pub(crate) const MAX_HEIGHT: f32 = 360.;
/// A link card's thumbnail, 16:9.
const THUMBNAIL: (f32, f32) = (128., 72.);

/// What *Load image* says.
pub const LOAD_IMAGE: Msg = msg("ui-markdown-picture-load-image");
/// What a picture on its way says.
const LOADING: Msg = msg("ui-markdown-picture-loading");
/// The play button's tooltip.
const PLAY: Msg = msg("ui-markdown-picture-play");
/// A preview's tooltip.
const OPEN_PICTURE: Msg = msg("ui-markdown-picture-open");

/// Draws the pictures, videos or link card `node` holds, asking `resolver`.
pub(super) fn render(
    node: &MarkdownNode,
    resolver: &Arc<dyn Resolver>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(media) = node.data::<parse::Media>() else {
        return node.as_text().to_owned().into_any_element();
    };
    let key = node.source_range().map_or(0, |range| range.start);
    let view = Some(window.current_view());
    v_flex()
        .w_full()
        .gap_2()
        .children(media.references.iter().enumerate().map(|(n, reference)| {
            let at = Place {
                key: format!("{key}-{n}").into(),
                view,
                resolver: resolver.clone(),
            };
            show(&at, reference, &media.source, window, cx)
        }))
        .into_any_element()
}

/// Where a reference shows: its key among the window's, the view to redraw,
/// and who resolves it.
struct Place {
    key: SharedString,
    view: Option<EntityId>,
    resolver: Arc<dyn Resolver>,
}

/// One reference, as the resolver answers for it.
fn show(
    at: &Place,
    reference: &Reference,
    source: &str,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let target = reference.target.as_str();
    // A video on the web is asked about as a link: it is never fetched as a
    // picture, and gets a card on a known host.
    let link = reference.kind == Kind::Link || (reference.kind == Kind::Video && is_web(target));
    let media = store::media(&at.resolver, target, link, at.view, cx);
    match (reference.kind, media) {
        (
            _,
            Media::LinkCard {
                title,
                thumbnail,
                host,
                url,
            },
        ) => link_card(at, (title, host, url), thumbnail.as_deref(), window, cx),
        (Kind::Link, _) => plain(at, source),
        (Kind::Picture, Media::File { path, .. }) => picture(at, &path, &reference.alt, window, cx),
        (
            Kind::Video,
            Media::File {
                path,
                poster,
                duration,
            },
        ) => {
            let name = name_of(target);
            video(
                at,
                (&name, duration),
                poster.as_deref(),
                Owned::Video(path),
                window,
                cx,
            )
        }
        (Kind::Video, Media::Link) => {
            let name = name_of(target);
            video(
                at,
                (&name, None),
                None,
                Owned::Page(target.to_owned()),
                window,
                cx,
            )
        }
        (_, Media::Blocked { name, reason, load }) => {
            placeholder(at, (name, reason), load.then(|| target.to_owned()), cx)
        }
        (_, Media::Pending | Media::Link) => {
            placeholder(at, (name_of(target).into(), LOADING.into()), None, cx)
        }
    }
}

/// What a press opens, owned.
enum Owned {
    Video(PathBuf),
    Page(String),
}

/// A link that gets no card: the paragraph as it was written.
fn plain(at: &Place, source: &str) -> AnyElement {
    TextView::markdown(
        SharedString::from(format!("media-link-{}", at.key)),
        source.to_owned(),
    )
    .selectable(true)
    .plugin(crate::markdown::Answer)
    .on_link_click(crate::markdown::open_address)
    .into_any_element()
}

/// What a picture's preview keeps between frames: the column's width.
struct Measured(Option<f32>);

/// The picture at `path`, read from the file the resolver handed back,
/// fitted to the column and [`MAX_HEIGHT`], `alt` as its caption.
fn picture(at: &Place, path: &Path, alt: &str, window: &mut Window, cx: &mut App) -> AnyElement {
    let image = match load(path, window, cx) {
        Some(Ok(image)) => image,
        loading_or_failed => {
            let reason = match &loading_or_failed {
                Some(Err(error)) => bounded_image::reason(error),
                _ => LOADING.get(),
            };
            return placeholder(
                at,
                (
                    name_of(&path.to_string_lossy()).into(),
                    reason.to_owned().into(),
                ),
                None,
                cx,
            );
        }
    };
    let measured = window.use_keyed_state(
        SharedString::from(format!("picture-width-{}", at.key)),
        cx,
        |_, _| Measured(None),
    );
    let column = measured.read(cx).0;
    let (width, height) = fit(image_size(&image), column);
    let (resolver, opened) = (at.resolver.clone(), path.to_path_buf());
    let theme = cx.theme();
    v_flex()
        .w_full()
        .gap_1()
        .child(width_watch(&measured))
        .child(
            div()
                .id(SharedString::from(format!("picture-{}", at.key)))
                .debug_selector({
                    let key = at.key.clone();
                    move || format!("picture-{key}")
                })
                // An SVG never goes to the system's app: it offers no open.
                .when(openable(&opened), |preview| {
                    preview
                        .cursor_pointer()
                        .tip(OPEN_PICTURE)
                        .on_click(move |_, _, cx| resolver.open(Opened::Picture(&opened), cx))
                })
                .child(
                    img(image)
                        .w(px(width))
                        .h(px(height))
                        .rounded_lg()
                        .object_fit(ObjectFit::Contain),
                ),
        )
        .when(!alt.is_empty(), |column| {
            column.child(
                div()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(alt.to_owned()),
            )
        })
        .into_any_element()
}

/// An element as wide as the column that keeps its width in `measured`.
fn width_watch(measured: &Entity<Measured>) -> impl IntoElement {
    let measured = measured.clone();
    div().w_full().h_0().child(
        canvas(
            move |bounds, _, cx| {
                let width = f32::from(bounds.size.width);
                measured.update(cx, |measured, cx: &mut Context<'_, Measured>| {
                    if measured.0.is_none_or(|known| (known - width).abs() > 0.5) {
                        measured.0 = Some(width);
                        cx.notify();
                    }
                });
            },
            |_, (), _, _| {},
        )
        .w_full()
        .h_0(),
    )
}

/// The picture at `path`, once read within [`bounded_image`]'s budget;
/// `None` while it loads.
pub(crate) fn load(
    path: &Path,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    #[cfg(test)]
    super::tests::DRAWN.with(|drawn| drawn.borrow_mut().push(path.to_path_buf()));
    bounded_image::use_picture(&Arc::from(path), window, cx)
}

/// `image`'s size in px.
fn image_size(image: &RenderImage) -> (f32, f32) {
    let size = image.size(0);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a picture's side is far below f32's exact range"
    )]
    (size.width.0 as f32, size.height.0 as f32)
}

/// How big a picture of `(width, height)` shows in a column `column` wide:
/// never wider than the column or its own width, never taller than
/// [`MAX_HEIGHT`], its shape kept.
pub(crate) fn fit((width, height): (f32, f32), column: Option<f32>) -> (f32, f32) {
    if width <= 0. || height <= 0. {
        return (0., 0.);
    }
    let room = column.unwrap_or(crate::timeline::READING_WIDTH);
    let scale = (room / width).min(MAX_HEIGHT / height).min(1.);
    (width * scale, height * scale)
}

/// A video: its poster with a play button over it, or a tile with its name
/// and length.
fn video(
    at: &Place,
    (name, duration): (&str, Option<Duration>),
    poster: Option<&Path>,
    opens: Owned,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let resolver = at.resolver.clone();
    let play_key = at.key.clone();
    let play = Button::new(SharedString::from(format!("play-{}", at.key)))
        .icon(gpui::assets::IconName::Play)
        .tip(PLAY)
        .on_click(move |_, _, cx| match &opens {
            Owned::Video(path) => resolver.open(Opened::Video(path), cx),
            Owned::Page(url) => resolver.open(Opened::Page(url), cx),
        });
    let framed = |button: Button| {
        div()
            .debug_selector(move || format!("play-{play_key}"))
            .child(button)
    };
    let poster = poster.and_then(|poster| load(poster, window, cx)?.ok());
    let key = at.key.clone();
    let theme = cx.theme();
    let facts = duration.map(crate::timeline::words::duration);
    let label = v_flex()
        .min_w_0()
        .child(
            div()
                .text_body()
                .font_weight(gpui::FontWeight::MEDIUM)
                .truncate()
                .child(name.to_owned()),
        )
        .children(facts.map(|facts| {
            div()
                .text_small()
                .text_color(theme.muted_foreground)
                .child(facts)
        }));
    let tile = h_flex()
        .debug_selector(move || format!("video-{key}"))
        .w_full()
        .gap_3()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted);
    match poster {
        Some(poster) => {
            let (width, height) = fit(image_size(&poster), None);
            v_flex()
                .gap_1()
                .child(
                    div()
                        .relative()
                        .w(px(width))
                        .h(px(height))
                        .child(
                            img(poster)
                                .size_full()
                                .rounded_lg()
                                .object_fit(ObjectFit::Cover),
                        )
                        .child(
                            h_flex()
                                .absolute()
                                .inset_0()
                                .justify_center()
                                .items_center()
                                .child(framed(play.primary())),
                        ),
                )
                .child(label)
                .into_any_element()
        }
        None => tile
            .child(framed(play.outline()))
            .child(label)
            .into_any_element(),
    }
}

/// A link to a known host, as a card: its thumbnail, title and host. One
/// click opens it in the browser.
fn link_card(
    at: &Place,
    (title, host, url): (SharedString, SharedString, SharedString),
    thumbnail: Option<&Path>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let thumbnail = thumbnail.and_then(|path| load(path, window, cx)?.ok());
    let resolver = at.resolver.clone();
    let key = at.key.clone();
    let theme = cx.theme();
    h_flex()
        .id(SharedString::from(format!("link-card-{}", at.key)))
        .debug_selector(move || format!("link-card-{key}"))
        .w_full()
        .gap_3()
        .p_2()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .cursor_pointer()
        .hover(|card| card.bg(Fill::Hover.on(theme.background, cx)))
        .tip(Tip::code(url.clone()))
        .on_click(move |_, _, cx| resolver.open(Opened::Page(&url), cx))
        .children(thumbnail.map(|thumbnail| {
            img(thumbnail)
                .flex_none()
                .w(px(THUMBNAIL.0))
                .h(px(THUMBNAIL.1))
                .rounded_md()
                .object_fit(ObjectFit::Cover)
        }))
        .child(
            v_flex()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_body()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(title),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .child(Icon::new(gpui::assets::IconName::Globe).xsmall())
                        .child(host),
                ),
        )
        .into_any_element()
}

/// What the resolver didn't show: its name and why, and *Load image* for a
/// picture on the web, which `load` names.
fn placeholder(
    at: &Place,
    (name, reason): (SharedString, SharedString),
    load: Option<String>,
    cx: &mut App,
) -> AnyElement {
    let key = at.key.clone();
    let theme = cx.theme();
    let load = load.map(|url| {
        let resolver = at.resolver.clone();
        let key = at.key.clone();
        let view = at.view;
        div()
            .debug_selector(move || format!("load-image-{key}"))
            .child(
                Button::new(SharedString::from(format!("load-image-{}", at.key)))
                    .outline()
                    .dense()
                    .label(LOAD_IMAGE)
                    .on_click(move |_, _, cx| store::load_once(&resolver, &url, view, cx)),
            )
    });
    h_flex()
        .debug_selector(move || format!("placeholder-{key}"))
        .w_full()
        .gap_3()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .child(
            Icon::new(gpui::assets::IconName::ImageOff)
                .small()
                .text_color(theme.muted_foreground),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_body()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .truncate()
                        .child(name),
                )
                .child(
                    div()
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .child(reason),
                ),
        )
        .children(load)
        .into_any_element()
}
