//! Which tool calls read a picture, on every Harness. Each driver hands its
//! read as Claude Code's `Read` with a `file_path`: Claude Code's own, Pi's
//! `read`, Codex's `imageView`. A read is an image read when its file is
//! called as a picture is, or when its result says the tool returned an
//! image: `ensemblr_harness::image_note`'s "[an image, image/png]", which
//! the daemons and Pi's driver write in place of the picture.

use std::path::Path;

/// The extensions an image read's file may have.
const PICTURES: [&str; 10] = [
    "png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tif", "tiff", "svg",
];

/// How a result's note of an image starts, as `ensemblr_harness::IMAGE_NOTE`.
const NOTE: &str = "[an image, ";

/// Whether `path` is called as a picture is.
#[must_use]
pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PICTURES
                .iter()
                .any(|picture| picture.eq_ignore_ascii_case(extension))
        })
}

/// Whether a result's `output` says the tool returned an image.
#[must_use]
pub fn carries_image(output: &str) -> bool {
    output
        .lines()
        .any(|line| line.trim_start().starts_with(NOTE))
}

/// Whether a call of `tool` on `file`, which returned `output` once it
/// finished, read a picture.
#[must_use]
pub fn is_image_read(tool: &str, file: Option<&Path>, output: Option<&str>) -> bool {
    tool == "Read" && (file.is_some_and(is_picture) || output.is_some_and(carries_image))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{carries_image, is_image_read};

    #[test]
    fn a_read_of_a_file_called_as_a_picture_is_an_image_read() {
        for path in [
            "/w/rewind.jpg",
            "a.PNG",
            "shot.webp",
            "x.heic",
            "logo.svg",
            "s.tiff",
        ] {
            assert!(is_image_read("Read", Some(Path::new(path)), None), "{path}");
        }
    }

    #[test]
    fn a_read_whose_result_returned_an_image_is_one_whatever_its_name() {
        let output = "[an image, image/png]";

        assert!(is_image_read(
            "Read",
            Some(Path::new("/w/scan")),
            Some(output)
        ));
        assert!(carries_image("Read it.\n[an image, image/jpeg]"));
    }

    #[test]
    fn text_reads_writes_and_commands_are_not_image_reads() {
        assert!(!is_image_read(
            "Read",
            Some(Path::new("src/main.rs")),
            Some("fn main() {}")
        ));
        assert!(!is_image_read(
            "Read",
            Some(Path::new("notes.jpg.txt")),
            None
        ));
        assert!(!is_image_read("Read", None, None));
        assert!(!is_image_read("Write", Some(Path::new("chart.png")), None));
        assert!(!is_image_read("Bash", None, Some("cat a.png")));
        assert!(!carries_image("It said [an image, maybe] mid-line"));
    }
}
