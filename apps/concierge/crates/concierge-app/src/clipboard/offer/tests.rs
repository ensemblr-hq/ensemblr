use std::fs::File;
use std::io::Cursor;

use image::{DynamicImage, ImageFormat, RgbImage};

use super::*;

/// A picture `width` by `height`, encoded as `format`.
pub(in crate::clipboard) fn picture(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let pixels = RgbImage::from_fn(width, height, |x, y| {
        // Noise rather than a gradient, so the PNG doesn't compress away.
        let seed = x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503);
        let [r, g, b, _] = seed.wrapping_mul(2_246_822_519).to_le_bytes();
        image::Rgb([r, g, b])
    });
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(pixels)
        .write_to(&mut bytes, format)
        .unwrap();
    bytes.into_inner()
}

#[test]
fn a_png_is_offered_as_it_is() {
    let png = picture(4, 3, ImageFormat::Png);

    let formats = formats(&png).unwrap();

    assert_eq!(
        formats,
        [Format {
            mime_type: PNG,
            bytes: png.into()
        }]
    );
}

#[test]
fn another_picture_is_offered_as_a_png_first_and_as_itself_after() {
    let jpeg = picture(4, 3, ImageFormat::Jpeg);

    let formats = formats(&jpeg).unwrap();

    let types: Vec<_> = formats.iter().map(|format| format.mime_type).collect();
    assert_eq!(types, [PNG, "image/jpeg"]);
    let png = image::load_from_memory_with_format(&formats[0].bytes, ImageFormat::Png).unwrap();
    assert_eq!((png.width(), png.height()), (4, 3));
    assert_eq!(&*formats[1].bytes, &jpeg[..]);
}

#[test]
fn a_file_that_isnt_a_picture_is_refused() {
    assert!(matches!(
        formats(b"#!/bin/sh\necho hello\n"),
        Err(PictureError::NotAPicture)
    ));
}

#[test]
fn a_damaged_picture_is_refused() {
    let mut jpeg = picture(4, 3, ImageFormat::Jpeg);
    jpeg.truncate(20);

    assert!(matches!(formats(&jpeg), Err(PictureError::NotAPicture)));
}

#[test]
fn a_picture_over_the_cap_is_refused_unread() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("huge.png");
    File::create(&path)
        .unwrap()
        .set_len(MAX_PICTURE_BYTES + 1)
        .unwrap();

    assert!(matches!(read_picture(&path), Err(PictureError::TooLarge)));
}

#[test]
fn a_picture_at_the_cap_is_read() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("big.png");
    File::create(&path)
        .unwrap()
        .set_len(MAX_PICTURE_BYTES)
        .unwrap();

    let bytes = read_picture(&path).unwrap();

    assert_eq!(u64::try_from(bytes.len()).unwrap(), MAX_PICTURE_BYTES);
}

#[test]
fn an_error_reads_as_a_sentence() {
    assert_eq!(
        sentence("the picture is larger than 64 MB"),
        "The picture is larger than 64 MB."
    );
    assert_eq!(sentence(""), ".");
}
