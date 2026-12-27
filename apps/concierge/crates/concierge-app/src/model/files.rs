//! What kind of file an Output is, from its name, for how it previews.

use std::path::Path;

/// The kinds of file the previews tell apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    Image,
    /// A word-processor document, or markup meant to be read as one.
    Document,
    Spreadsheet,
    Code,
    /// Structured data: JSON, YAML, a database.
    Data,
    /// Plain text and logs.
    Text,
    /// Anything else, such as a PDF or an archive, or no extension.
    Other,
}

impl FileKind {
    /// Returns the kind of the file at `path`, from its extension, whatever
    /// its case.
    pub(crate) fn of(path: &Path) -> Self {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return Self::Other;
        };
        match extension.to_ascii_lowercase().as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "heic" | "heif" | "bmp" | "tif"
            | "tiff" | "svg" | "ico" | "raw" | "cr2" | "nef" | "dng" => Self::Image,
            "doc" | "docx" | "odt" | "rtf" | "pages" | "md" | "markdown" | "rst" | "tex"
            | "epub" => Self::Document,
            "xls" | "xlsx" | "ods" | "csv" | "tsv" | "numbers" => Self::Spreadsheet,
            "rs" | "py" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "go" | "c" | "h" | "cpp"
            | "hpp" | "java" | "kt" | "swift" | "rb" | "php" | "sh" | "bash" | "fish" | "zsh"
            | "nix" | "lua" | "html" | "css" | "scss" | "sql" | "scad" => Self::Code,
            "json" | "jsonl" | "yaml" | "yml" | "toml" | "xml" | "ini" | "conf" | "cfg" | "db"
            | "sqlite" | "parquet" => Self::Data,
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
    }

    #[test]
    fn a_file_without_a_known_extension_is_other() {
        assert_eq!(FileKind::of(Path::new("Makefile")), FileKind::Other);
        assert_eq!(FileKind::of(Path::new("data.unknown")), FileKind::Other);
        assert_eq!(FileKind::of(Path::new("/")), FileKind::Other);
    }
}
