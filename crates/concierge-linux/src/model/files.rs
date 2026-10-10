//! What kind of file an Output is, from its name, for the icon it shows.

use std::path::Path;

/// The kinds of file the views tell apart, the way Zed's file icons do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    Image,
    Audio,
    Video,
    Pdf,
    /// A word-processor document, or markup meant to be read as one.
    Document,
    Spreadsheet,
    Presentation,
    Archive,
    Code,
    /// Structured data: JSON, YAML, a database.
    Data,
    Font,
    /// Plain text and logs.
    Text,
    /// Anything else, or no extension.
    Other,
}

impl FileKind {
    /// The kind of the file at `path`, from its extension, whatever its case.
    pub(crate) fn of(path: &Path) -> Self {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return Self::Other;
        };
        match extension.to_ascii_lowercase().as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "heic" | "heif" | "bmp" | "tif"
            | "tiff" | "svg" | "ico" | "raw" | "cr2" | "nef" | "dng" => Self::Image,
            "mp3" | "wav" | "flac" | "ogg" | "oga" | "opus" | "m4a" | "aac" | "aiff" | "wma" => {
                Self::Audio
            }
            "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" | "wmv" | "flv" => Self::Video,
            "pdf" => Self::Pdf,
            "doc" | "docx" | "odt" | "rtf" | "pages" | "md" | "markdown" | "rst" | "tex"
            | "epub" => Self::Document,
            "xls" | "xlsx" | "ods" | "csv" | "tsv" | "numbers" => Self::Spreadsheet,
            "ppt" | "pptx" | "odp" | "key" => Self::Presentation,
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "dmg" | "iso" => {
                Self::Archive
            }
            "rs" | "py" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "go" | "c" | "h" | "cpp"
            | "hpp" | "java" | "kt" | "swift" | "rb" | "php" | "sh" | "bash" | "fish" | "zsh"
            | "nix" | "lua" | "html" | "css" | "scss" | "sql" | "scad" => Self::Code,
            "json" | "jsonl" | "yaml" | "yml" | "toml" | "xml" | "ini" | "conf" | "cfg" | "db"
            | "sqlite" | "parquet" => Self::Data,
            "ttf" | "otf" | "woff" | "woff2" => Self::Font,
            "txt" | "log" | "text" => Self::Text,
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::FileKind;

    #[test]
    fn the_extension_decides_the_kind_whatever_its_case() {
        assert_eq!(
            FileKind::of(Path::new("/tmp/delorean-spb.png")),
            FileKind::Image
        );
        assert_eq!(FileKind::of(Path::new("Scan.JPEG")), FileKind::Image);
        assert_eq!(FileKind::of(Path::new("totals.csv")), FileKind::Spreadsheet);
        assert_eq!(
            FileKind::of(Path::new("march-summary.md")),
            FileKind::Document
        );
        assert_eq!(FileKind::of(Path::new("notes.txt")), FileKind::Text);
        assert_eq!(FileKind::of(Path::new("Invoice.PDF")), FileKind::Pdf);
    }

    #[test]
    fn a_file_without_a_known_extension_is_other() {
        assert_eq!(FileKind::of(Path::new("Makefile")), FileKind::Other);
        assert_eq!(FileKind::of(Path::new("data.unknown")), FileKind::Other);
        assert_eq!(FileKind::of(Path::new("/")), FileKind::Other);
    }
}
