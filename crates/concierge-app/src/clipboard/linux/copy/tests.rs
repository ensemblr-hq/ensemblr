use std::io::Read as _;
use std::thread;

use image::ImageFormat;

use super::*;
use crate::clipboard::offer::PNG;
use crate::clipboard::offer::tests::picture;

#[test]
fn a_missing_file_says_it_couldnt_be_read() {
    let directory = tempfile::tempdir().unwrap();

    let error = CopyError::from(read_picture(&directory.path().join("gone.png")).unwrap_err());

    assert!(matches!(error, CopyError::Picture(PictureError::Read(_))));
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
/// `CONCIERGE_LIVE_COPY_IMAGE=1 cargo nextest run -p concierge-app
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
