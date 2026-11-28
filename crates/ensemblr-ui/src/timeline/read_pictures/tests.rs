use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui::{App, AppContext as _, SharedString, TestAppContext};
use image::{ImageBuffer, Rgba};

use super::{LARGEST, NO_FILE, ReadPictures, TOO_LARGE, UNREADABLE, read, shown_when_open};
use crate::markdown::{Media, Resolver, Resolving};
use crate::timeline::ImageShown;

/// A resolver that answers every read with `media`, and counts what it is
/// asked.
struct Fixed {
    media: Media,
    asked: Mutex<Vec<(String, String)>>,
}

impl Resolver for Fixed {
    fn scope(&self) -> SharedString {
        "fixed".into()
    }

    fn resolve(&self, _: &str, _: bool, _: &mut App) -> Resolving {
        Box::pin(std::future::ready(Media::Link))
    }

    fn resolve_read(&self, call: &str, path: &str, _: &mut App) -> Resolving {
        self.asked
            .lock()
            .unwrap()
            .push((call.to_owned(), path.to_owned()));
        Box::pin(std::future::ready(self.media.clone()))
    }

    fn load_once(&self, _: &str, _: &mut App) -> Resolving {
        Box::pin(std::future::ready(Media::Pending))
    }
}

fn png(dir: &Path, name: &str, (width, height): (u32, u32)) -> PathBuf {
    let path = dir.join(name);
    ImageBuffer::from_pixel(width, height, Rgba([200_u8, 80, 40, 255]))
        .save(&path)
        .unwrap();
    path
}

fn read_in(path: &Path, cx: &mut TestAppContext) -> ImageShown {
    cx.update(|cx| read(path, &cx.svg_renderer()))
}

fn reason(shown: &ImageShown) -> String {
    match shown {
        ImageShown::Unshown { reason } => reason.text().to_string(),
        other => panic!("shown: {other:?}"),
    }
}

#[gpui::test]
fn a_picture_reads_at_its_own_size_and_a_big_one_is_made_down(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();

    let ImageShown::Picture { size, picture, .. } =
        read_in(&png(dir.path(), "a.png", (40, 30)), cx)
    else {
        panic!("not read");
    };
    assert_eq!(size, (40, 30));
    assert_eq!(picture.size(0).width.0, 40);

    let ImageShown::Picture { size, picture, .. } =
        read_in(&png(dir.path(), "wide.png", (4_000, 1_000)), cx)
    else {
        panic!("not read");
    };
    assert_eq!(size, (4_000, 1_000));
    assert!(picture.size(0).width.0 <= 1_440);
}

#[gpui::test]
fn a_missing_huge_or_broken_file_shows_why_it_cant(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(NO_FILE, reason(&read_in(&dir.path().join("gone.jpg"), cx)));

    let heavy = dir.path().join("heavy.png");
    std::fs::File::create(&heavy)
        .unwrap()
        .set_len(LARGEST + 1)
        .unwrap();
    assert_eq!(TOO_LARGE, reason(&read_in(&heavy, cx)));

    let tall = png(dir.path(), "tall.png", (1, 20_000));
    assert_eq!(TOO_LARGE, reason(&read_in(&tall, cx)));

    let broken = dir.path().join("broken.png");
    std::fs::write(&broken, b"not a picture").unwrap();
    assert_eq!(UNREADABLE, reason(&read_in(&broken, cx)));

    // A compressed SVG, which usvg would unpack with no limit.
    let packed = dir.path().join("packed.svg");
    std::fs::write(&packed, [0x1f, 0x8b, 8, 0]).unwrap();
    assert_eq!(TOO_LARGE, reason(&read_in(&packed, cx)));
}

#[gpui::test]
fn a_read_asks_its_resolver_once_and_shows_what_it_handed_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = png(dir.path(), "kept.png", (12, 8));
    let fixed = Arc::new(Fixed {
        media: Media::file(&file),
        asked: Mutex::default(),
    });
    let pictures = cx.new(|cx| ReadPictures::new(fixed.clone(), cx));

    let first = pictures.update(cx, |pictures, cx| pictures.shown("toolu_1", "/w/a.png", cx));
    assert_eq!(first, ImageShown::Loading);
    cx.run_until_parked();
    let shown = pictures.update(cx, |pictures, cx| pictures.shown("toolu_1", "/w/a.png", cx));

    let ImageShown::Picture { path, size, .. } = shown else {
        panic!("{shown:?}");
    };
    assert_eq!((path, size), (file, (12, 8)));
    assert_eq!(
        *fixed.asked.lock().unwrap(),
        [("toolu_1".to_owned(), "/w/a.png".to_owned())]
    );
}

#[gpui::test]
fn a_read_the_resolver_refused_shows_its_reason(cx: &mut TestAppContext) {
    let fixed = Arc::new(Fixed {
        media: Media::Blocked {
            name: "id_rsa.png".into(),
            reason: "It's outside this Task's Folders.".into(),
            load: false,
        },
        asked: Mutex::default(),
    });
    let pictures = cx.new(|cx| ReadPictures::new(fixed, cx));

    pictures.update(cx, |pictures, cx| {
        pictures.shown("c", "/etc/id_rsa.png", cx)
    });
    cx.run_until_parked();
    let shown = pictures.update(cx, |pictures, cx| {
        pictures.shown("c", "/etc/id_rsa.png", cx)
    });

    assert_eq!(reason(&shown), "It's outside this Task's Folders.");
}

#[gpui::test]
fn a_tall_svg_keeps_its_own_size_and_fits_both_sides(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let small = dir.path().join("small.svg");
    std::fs::write(
        &small,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"/>"#,
    )
    .unwrap();
    let tall = dir.path().join("tall.svg");
    std::fs::write(
        &tall,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="900"/>"#,
    )
    .unwrap();
    // Past GPUI's 8,192-pixel raster cap: its own size still shows.
    let huge = dir.path().join("huge.svg");
    std::fs::write(
        &huge,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10000" height="5000"/>"#,
    )
    .unwrap();
    for (path, own) in [
        (small, (400, 300)),
        (tall, (400, 900)),
        (huge, (10_000, 5_000)),
    ] {
        let ImageShown::Picture { picture, size, .. } = read_in(&path, cx) else {
            panic!("{} didn't show", path.display());
        };
        assert_eq!(size, own, "{}", path.display());
        let drawn = picture.size(0);
        assert!(
            drawn.width.0 <= 1_440 && drawn.height.0 <= 640,
            "{}: {drawn:?}",
            path.display()
        );
    }
}

#[gpui::test]
fn a_folded_read_lets_its_picture_go_and_reads_it_again_when_opened(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = png(dir.path(), "seen.png", (12, 8));
    let fixed = Arc::new(Fixed {
        media: Media::file(&file),
        asked: Mutex::default(),
    });
    let pictures = cx.new(|cx| ReadPictures::new(fixed.clone(), cx));
    let path = PathBuf::from("/w/a.png");
    let shown = |open: bool, cx: &mut TestAppContext| {
        cx.update(|cx| shown_when_open(&pictures, ("toolu_1", &path), open, cx))
    };

    shown(true, cx);
    cx.run_until_parked();
    assert!(matches!(shown(true, cx), ImageShown::Picture { .. }));
    assert_eq!(shown(false, cx), ImageShown::Loading);
    pictures.read_with(cx, |pictures, _| assert!(pictures.slots.is_empty()));
    shown(true, cx);
    assert_eq!(fixed.asked.lock().unwrap().len(), 2);
}
