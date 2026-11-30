use std::io::Write as _;

use gpui::TestAppContext;
use image::codecs::gif::GifEncoder;
use image::codecs::webp::WebPEncoder;
use image::{Delay, ExtendedColorType, Frame, RgbaImage};

use std::path::Path;
use std::sync::Arc;

use super::{Bounded, Kept, MAX_DECODED, PICTURES, decode, fits, reason};
use crate::timeline::read_pictures::TOO_LARGE;

/// A 16² GIF whose canvas then claims 65535²: 16 GiB a frame.
fn huge_canvas() -> Vec<u8> {
    let mut bytes = gif(16, 1);
    bytes[6..10].copy_from_slice(&[0xFF; 4]);
    bytes
}

/// Where the image descriptor of `gif`'s first frame starts.
fn first_frame(gif: &[u8]) -> usize {
    let flags = gif[10];
    let mut at = 13
        + if flags & 0x80 == 0 {
            0
        } else {
            3 << ((flags & 7) + 1)
        };
    while gif[at] == 0x21 {
        at += 2;
        while gif[at] != 0 {
            at += usize::from(gif[at]) + 1;
        }
        at += 1;
    }
    assert_eq!(gif[at], 0x2C);
    at
}

/// An animated WebP of `count` 1×1 frames on a `side`² canvas, each
/// decoded as the whole canvas.
fn webp(side: u32, count: usize) -> Vec<u8> {
    fn chunk(name: [u8; 4], body: &[u8]) -> Vec<u8> {
        let mut chunk = name.to_vec();
        chunk.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
        chunk.extend(body);
        if body.len() % 2 == 1 {
            chunk.push(0);
        }
        chunk
    }
    let u24 = |value: u32| value.to_le_bytes()[..3].to_vec();
    let mut still = Vec::new();
    WebPEncoder::new_lossless(&mut still)
        .encode(&[0; 4], 1, 1, ExtendedColorType::Rgba8)
        .unwrap();
    // Past `RIFF`, its size and `WEBP`: the one `VP8L` chunk.
    let picture = &still[12..];
    // Alpha and animation.
    let mut header = vec![0b0001_0010, 0, 0, 0];
    header.extend(u24(side - 1));
    header.extend(u24(side - 1));
    let mut body = b"WEBP".to_vec();
    body.extend(chunk(*b"VP8X", &header));
    body.extend(chunk(*b"ANIM", &[0; 6]));
    for _ in 0..count {
        let mut frame = [u24(0), u24(0), u24(0), u24(0), u24(100)].concat();
        frame.push(0);
        frame.extend(picture);
        body.extend(chunk(*b"ANMF", &frame));
    }
    chunk(*b"RIFF", &body)
}

fn gif(side: u32, count: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = GifEncoder::new_with_speed(&mut bytes, 30);
        let frames = (0..count).map(|_| {
            Frame::from_parts(
                RgbaImage::new(side, side),
                0,
                0,
                Delay::from_numer_denom_ms(10, 1),
            )
        });
        encoder.encode_frames(frames).unwrap();
    }
    bytes
}

#[test]
fn an_animation_whose_frames_together_pass_the_budget_does_not_fit() {
    // 2048² RGBA is 16 MiB a frame: 16 fit, 17 don't.
    let fitting = usize::try_from(MAX_DECODED / (2048 * 2048 * 4)).unwrap();
    assert!(fits(&gif(2048, fitting)));
    assert!(!fits(&gif(2048, fitting + 1)));
}

#[test]
fn an_animated_webp_whose_frames_together_pass_the_budget_does_not_fit() {
    let fitting = usize::try_from(MAX_DECODED / (2048 * 2048 * 4)).unwrap();
    assert!(fits(&webp(2048, fitting)));
    assert!(!fits(&webp(2048, fitting + 1)));
}

#[test]
fn a_gif_cut_off_is_refused_as_gpui_would_never_stop_decoding_it() {
    let mut bytes = gif(16, 3);
    // The trailer, the last block's end and two bytes of its pixels.
    bytes.truncate(bytes.len() - 4);
    assert!(!fits(&bytes));
    // Only the trailer gone: every frame whole, the stream never ends.
    let mut bytes = gif(1, 1);
    bytes.pop();
    assert!(!fits(&bytes));
}

#[test]
fn a_frame_claiming_more_than_its_canvas_does_not_fit() {
    let mut bytes = gif(16, 1);
    let at = first_frame(&bytes);
    // Its width and height, past the descriptor's mark, left and top.
    bytes[at + 5..at + 9].copy_from_slice(&[0xFF; 4]);
    assert!(!fits(&bytes));
    assert!(!fits(&huge_canvas()));
}

#[test]
fn a_small_picture_and_a_plain_svg_fit_and_a_compressed_svg_does_not() {
    assert!(fits(&gif(16, 3)));
    assert!(fits(b"<svg xmlns='http://www.w3.org/2000/svg'/>"));
    assert!(!fits(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0]));
}

#[gpui::test]
fn a_file_is_decoded_from_the_bytes_checked(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| {
        let path = dir.path().join(name);
        std::fs::File::create(&path)
            .unwrap()
            .write_all(bytes)
            .unwrap();
        path
    };
    let svg = cx.update(|cx| cx.svg_renderer());
    let bomb = write("bomb.gif", &huge_canvas());
    let error = decode(&bomb, svg.clone()).err().unwrap();
    assert_eq!(reason(&error), TOO_LARGE);
    let small = write("small.gif", &gif(16, 2));
    let shown = decode(&small, svg).unwrap();
    assert_eq!(shown.frame_count(), 2);
}

/// An SVG whose one `<image>` embeds `base64` as an SVG.
fn embedding(base64: &str) -> String {
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg'>\
         <image width='1' height='1' href='data:image/svg+xml;base64,{base64}'/></svg>"
    )
}

#[test]
fn an_svg_embedding_a_compressed_svg_at_any_depth_does_not_fit() {
    // A plain SVG, then the gzip header of a compressed one.
    assert!(fits(
        embedding("PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnLz4=").as_bytes()
    ));
    assert!(!fits(embedding("H4sIAAAAAAAA").as_bytes()));
    // A plain SVG that itself embeds the compressed one.
    assert!(!fits(
        embedding(
            "PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnPjxpbWFnZSB3aWR0aD0nMScgaGVpZ2h0\
             PScxJyBocmVmPSdkYXRhOmltYWdlL3N2Zyt4bWw7YmFzZTY0LEg0c0lBQUFBQUFBQScvPjwvc3ZnPg=="
        )
        .as_bytes()
    ));
}

#[gpui::test]
fn a_still_format_gpui_lists_no_variant_for_still_shows(cx: &mut TestAppContext) {
    // One opaque red Farbfeld pixel: GPUI 0.3.12 turns on `image`'s `ff`.
    let mut farbfeld = b"farbfeld".to_vec();
    farbfeld.extend(1u32.to_be_bytes());
    farbfeld.extend(1u32.to_be_bytes());
    farbfeld.extend([0xFF, 0xFF, 0, 0, 0, 0, 0xFF, 0xFF]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("red.ff");
    std::fs::write(&path, farbfeld).unwrap();
    let svg = cx.update(|cx| cx.svg_renderer());
    let shown = decode(&path, svg).unwrap();
    assert_eq!(shown.as_bytes(0), Some(&[0, 0, 0xFF, 0xFF][..]));
}

#[gpui::test]
fn a_named_pipe_is_refused_without_waiting_for_a_writer(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let pipe = dir.path().join("pipe.png");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap();
    assert!(made.success());
    let svg = cx.update(|cx| cx.svg_renderer());
    assert!(decode(&pipe, svg).is_err());
}

#[test]
fn an_svg_naming_any_outside_file_does_not_fit() {
    for href in ["/dev/zero", "other.png"] {
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg'><image width='1' height='1' href='{href}'/></svg>"
        );
        assert!(!fits(svg.as_bytes()), "{href}");
    }
}

#[test]
fn keeping_past_the_budget_frees_the_oldest_never_the_path_just_kept() {
    let path = |name: &str| -> Arc<Path> { Arc::from(Path::new(name)) };
    let (a, b, c) = (path("a"), path("b"), path("c"));
    let mut kept = Kept::new();
    assert_eq!(kept.keep(&a, 1, 40, "a", 100), (vec![], None));
    assert_eq!(kept.keep(&b, 2, 40, "b", 100), (vec![], None));
    // Touching `a` makes `b` the oldest.
    assert_eq!(kept.keep(&a, 1, 40, "a", 100), (vec![], None));
    let (freed, replaced) = kept.keep(&c, 3, 40, "c", 100);
    assert_eq!(freed, [(b, "b")]);
    assert_eq!(replaced, None);
    // A picture past the budget alone stays: it is the one just kept. The
    // decode it replaced comes back, so its texture can go too.
    let (freed, replaced) = kept.keep(&c, 4, 500, "c2", 100);
    assert_eq!(freed, [(a, "a")]);
    assert_eq!(replaced, Some("c"));
}

#[gpui::test]
fn a_load_is_counted_when_it_lands_though_no_view_asks_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path: Arc<Path> = Arc::from(dir.path().join("left.gif"));
    std::fs::write(&path, gif(16, 1)).unwrap();
    cx.update(|cx| cx.fetch_asset::<Bounded>(&path));
    cx.run_until_parked();
    let kept = PICTURES.lock().unwrap();
    assert!(kept.entries.iter().any(|entry| entry.path == path));
}

#[test]
fn forgetting_a_path_answers_its_payload_once_and_leaves_the_others() {
    let one: Arc<Path> = Arc::from(Path::new("/a/one"));
    let two: Arc<Path> = Arc::from(Path::new("/a/two"));
    let mut kept = Kept::new();
    kept.keep(&one, 1, 10, "one", 100);
    kept.keep(&two, 2, 10, "two", 100);
    assert_eq!(kept.forget(&one), Some("one"));
    assert_eq!(kept.forget(&one), None);
    assert_eq!(kept.forget(&two), Some("two"));
}
