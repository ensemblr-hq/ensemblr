use std::thread;

use image::{DynamicImage, ImageFormat, RgbImage};

use super::*;

/// A picture `width` by `height`, encoded as `format`.
fn picture(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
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
        Err(CopyError::NotAPicture)
    ));
}

#[test]
fn a_damaged_picture_is_refused() {
    let mut jpeg = picture(4, 3, ImageFormat::Jpeg);
    jpeg.truncate(20);

    assert!(matches!(formats(&jpeg), Err(CopyError::NotAPicture)));
}

#[test]
fn a_picture_over_the_cap_is_refused_unread() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("huge.png");
    File::create(&path)
        .unwrap()
        .set_len(MAX_PICTURE_BYTES + 1)
        .unwrap();

    assert!(matches!(read_picture(&path), Err(CopyError::TooLarge)));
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
fn a_missing_file_says_it_couldnt_be_read() {
    let directory = tempfile::tempdir().unwrap();

    let error = read_picture(&directory.path().join("gone.png")).unwrap_err();

    assert!(matches!(error, CopyError::Read(_)));
    assert!(
        error
            .user_message()
            .starts_with("Couldn't read the picture: ")
    );
}

#[test]
fn no_clipboard_at_all_is_said_plainly() {
    assert_eq!(CopyError::NoDataControl.user_message(), NO_CLIPBOARD);
    assert_eq!(
        CopyError::Taken.user_message(),
        "Another app took the clipboard first."
    );
}

#[test]
fn a_paste_gets_the_bytes_of_the_type_it_asks_for() {
    let formats = [
        Format {
            mime_type: PNG,
            bytes: Arc::from(&b"png"[..]),
        },
        Format {
            mime_type: "image/jpeg",
            bytes: Arc::from(&b"jpeg"[..]),
        },
    ];

    assert_eq!(
        bytes_for(&formats, "image/jpeg").map(|bytes| &**bytes),
        Some(&b"jpeg"[..])
    );
    assert_eq!(bytes_for(&formats, "text/plain"), None);
}

#[test]
fn a_paste_is_written_whole_to_a_reader_that_keeps_reading() {
    let (mut reader, writer) = io::pipe().unwrap();
    let bytes: Vec<u8> = (0..1_000_000_u32).map(|n| n.to_le_bytes()[0]).collect();
    let reading = thread::spawn(move || {
        let mut read = Vec::new();
        reader.read_to_end(&mut read).unwrap();
        read
    });

    write_within(writer.into(), &bytes, Duration::from_secs(5)).unwrap();

    assert_eq!(reading.join().unwrap(), bytes);
}

#[test]
fn a_reader_that_never_reads_is_given_up_on() {
    let (reader, writer) = io::pipe().unwrap();
    let bytes = vec![0_u8; 4 << 20];

    let written = write_within(writer.into(), &bytes, Duration::from_millis(20));

    assert_eq!(written.unwrap_err().kind(), io::ErrorKind::TimedOut);
    drop(reader);
}

#[test]
fn a_reader_that_went_away_ends_the_paste() {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);

    let written = write_within(writer.into(), b"png", Duration::from_secs(5));

    assert_eq!(written.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
}

/// Copies a picture to the desktop's clipboard the way the file menu does,
/// and keeps serving it for half a minute so it can be pasted into another
/// app by hand. Large enough to go in pieces on X11. Run it with
/// `CONCIERGE_LIVE_COPY_IMAGE=1 cargo nextest run -p concierge-linux
/// --no-capture the_desktops_clipboard_takes_a_copied_picture`.
#[test]
fn the_desktops_clipboard_takes_a_copied_picture() {
    if std::env::var_os("CONCIERGE_LIVE_COPY_IMAGE").is_none() {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("copied.jpg");
    File::create(&path)
        .unwrap()
        .write_all(&picture(1200, 800, ImageFormat::Jpeg))
        .unwrap();

    match image(&path) {
        Ok(()) => println!("Copied a 1200×800 picture; paste it somewhere in the next 30 seconds."),
        Err(message) => panic!("{message}"),
    }
    thread::sleep(Duration::from_secs(30));
}
