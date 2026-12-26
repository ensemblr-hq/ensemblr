//! Attachments (`apps/ensemblr/GLOSSARY.md`): anything pinned into a
//! message, kept in the order it was added. The daemon stores a pasted or
//! dropped payload by content in the worktree's `.context/attachments/`
//! the moment it is attached, and references a file or folder of the
//! Workspace where it is (phase 8; Ensemblr 0.2 ADR 0036, 0047, 0079).
//!
//! What is pure lives here: what an attachment is, how a payload is named
//! after its bytes, and the limits. [`crate::message`] puts attachments in
//! a message and composes the prompt the Harness reads.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Pasted text longer than this, in characters, becomes an attachment in
/// the tray instead of landing in the draft, while config.json's
/// `app.general.autoConvertLongText` is on (Ensemblr 0.2 ADR 0047).
pub const AUTO_CONVERT_CHARS: usize = 5_000;

/// A file from outside the Workspace up to this many bytes is copied into
/// the store; a larger one is referenced where it is (10 MiB, Ensemblr 0.2
/// ADR 0036).
pub const COPY_MAX: u64 = 10 * 1024 * 1024;

/// The most bytes the store takes of a payload that has nowhere else to
/// live: text, or a temporary file the app wrote and removes (50 MiB).
pub const STORE_MAX: u64 = 50 * 1024 * 1024;

/// Where the store keeps payloads, relative to the worktree:
/// `<STORE_DIR>/<sha256>/<name>`.
pub const STORE_DIR: &str = ".context/attachments";

/// How many bytes of a payload naming it reads.
pub const HEAD_BYTES: usize = 512;

/// The longest preview of stored text, in characters.
const PREVIEW_CHARS: usize = 160;

/// What an attachment is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentKind {
    /// A file: one of the Workspace's, or one dropped or picked.
    File,
    /// A folder of the Workspace.
    Folder,
    /// A picture, its bytes one of the raster formats [`file_name`] knows.
    Image,
    /// Pasted text, kept in the tray.
    Text,
    /// What was selected in a terminal, named after its pane (phase 9).
    TerminalSelection,
    /// A diff, written out as a document (phase 10).
    Diff,
    /// Review threads, written out as a document (phase 10).
    ReviewThreads,
    /// An issue, written out as a document (phase 14).
    Issue,
    /// A Linear issue picked from `#`, by its page: a link, stored nowhere.
    LinearIssue,
    /// A Kaneo issue link.
    KaneoIssue,
    /// A GitHub issue picked from `#`, by its page.
    GithubIssue,
    /// A GitHub pull request picked from `#`, by its page.
    PullRequest,
    /// A GitLab issue picked from `#`, by its page.
    GitlabIssue,
    /// A GitLab merge request picked from `#`, by its page.
    MergeRequest,
    /// Another Session, a sub-agent's included, picked from `@`: its id,
    /// stored nowhere. The agent reads it through the control layer.
    Session,
    /// A Dock Shell the composer's `!` typed a command into: its id, stored
    /// nowhere, and the command as its name. The agent follows its output
    /// through the control layer (ADR 0188).
    Terminal,
}

impl AttachmentKind {
    /// Its word in the prompt's `<attached_file kind="…">` or
    /// `<attached_link kind="…">`: its serde name.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Folder => "folder",
            Self::Image => "image",
            Self::Text => "text",
            Self::TerminalSelection => "terminal_selection",
            Self::Diff => "diff",
            Self::ReviewThreads => "review_threads",
            Self::Issue => "issue",
            Self::LinearIssue => "linear_issue",
            Self::KaneoIssue => "kaneo_issue",
            Self::GithubIssue => "github_issue",
            Self::PullRequest => "pull_request",
            Self::GitlabIssue => "gitlab_issue",
            Self::MergeRequest => "merge_request",
            Self::Session => "session",
            Self::Terminal => "terminal",
        }
    }

    /// Whether it sits in the tray above the draft rather than inline in
    /// it (Ensemblr 0.2 ADR 0067): stored text does.
    #[must_use]
    pub const fn in_tray(self) -> bool {
        matches!(self, Self::Text | Self::TerminalSelection)
    }

    /// Whether it is a page on the web rather than a file: an issue or a
    /// pull request, its [`Attachment::path`] the page's URL.
    #[must_use]
    pub const fn is_link(self) -> bool {
        matches!(
            self,
            Self::KaneoIssue
                | Self::LinearIssue
                | Self::GithubIssue
                | Self::PullRequest
                | Self::GitlabIssue
                | Self::MergeRequest
        )
    }

    /// Whether it names something that is no file: a link, a Session or a
    /// terminal, its [`Attachment::path`] the Session's or the terminal's
    /// id. Its chip says its name.
    #[must_use]
    pub const fn is_reference(self) -> bool {
        self.is_link() || matches!(self, Self::Session | Self::Terminal)
    }
}

/// One attachment, as the daemon answered `StoreAttachment` with it and a
/// message carries it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Attachment {
    /// What it is.
    pub kind: AttachmentKind,
    /// What its token and the prompt call it: the file's name, the pane's.
    pub name: String,
    /// Where the agent reads it: relative to the worktree for what is in
    /// it, a stored copy under [`STORE_DIR`] included; absolute for a file
    /// referenced outside it; the page's URL for a link
    /// ([`AttachmentKind::is_link`]); the Session's id for a Session; the
    /// terminal's id for a terminal.
    pub path: PathBuf,
    /// Its size; for a folder, 0.
    pub bytes: u64,
    /// Stored text's first two lines, for the tray.
    #[serde(default)]
    pub preview: Option<String>,
}

/// Where a payload with the hex `sha256` and `name` is stored, relative to
/// the worktree.
#[must_use]
pub fn stored_path(sha256: &str, name: &str) -> PathBuf {
    Path::new(STORE_DIR).join(sha256).join(name)
}

/// The name a payload is stored under: `declared`'s, with the extension
/// its first bytes `head` say it has (a mislabelled picture keeps its
/// bytes' format, never refused: Ensemblr 0.2 ADR 0079). Bytes of no
/// format known keep `declared`'s extension; with none, valid UTF-8 is
/// `txt` and anything else `bin`. An empty file is text. A new extension
/// shortens the stem so the name stays within [`MAX_NAME_BYTES`].
#[must_use]
pub fn file_name(declared: Option<&str>, head: &[u8]) -> String {
    let declared = declared.and_then(safe_name);
    let (stem, extension) = match declared.as_deref().map(split_extension) {
        Some((stem, extension)) => (stem.to_owned(), extension.map(str::to_ascii_lowercase)),
        None => ("attachment".to_owned(), None),
    };
    match (sniffed(head), extension) {
        (Some(format), Some(extension)) if format.aliases.contains(&extension.as_str()) => {
            declared.unwrap_or_else(|| format!("{stem}.{extension}"))
        }
        (Some(format), _) => with_extension(&stem, format.extension),
        (None, Some(_)) => declared.unwrap_or_else(|| with_extension(&stem, "bin")),
        (None, None) if is_text(head) => with_extension(&stem, "txt"),
        (None, None) => with_extension(&stem, "bin"),
    }
}

/// The longest one file name may be on the filesystems the store uses.
const MAX_NAME_BYTES: usize = 255;

/// Returns `stem.extension`, the stem cut at a character boundary so the
/// whole name is at most [`MAX_NAME_BYTES`] bytes.
fn with_extension(stem: &str, extension: &str) -> String {
    let room = MAX_NAME_BYTES.saturating_sub(extension.len() + 1);
    let stem = stem
        .get(..stem.floor_char_boundary(room))
        .unwrap_or_default();
    format!("{stem}.{extension}")
}

/// The kind a stored file named `name` is: a picture by the extension
/// [`file_name`] gave it, else a file.
#[must_use]
pub fn kind_of(name: &str) -> AttachmentKind {
    let extension = split_extension(name).1.map(str::to_ascii_lowercase);
    let picture = extension.is_some_and(|extension| {
        FORMATS
            .iter()
            .any(|format| format.picture && format.aliases.contains(&extension.as_str()))
    });
    if picture {
        AttachmentKind::Image
    } else {
        AttachmentKind::File
    }
}

/// `name` as one path component the store can use: trimmed, without a
/// separator or a NUL, not `.` or `..`, at most [`MAX_NAME_BYTES`] bytes.
/// `None` when nothing is left.
#[must_use]
pub fn safe_name(name: &str) -> Option<String> {
    let name = name.trim();
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || name.len() > MAX_NAME_BYTES
        || name.contains(['/', '\\', '\0']);
    (!bad).then(|| name.to_owned())
}

/// Stored text's preview: its first two lines that aren't blank, at most
/// 160 characters.
#[must_use]
pub fn preview(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .take(2)
        .collect();
    lines.join("\n").chars().take(PREVIEW_CHARS).collect()
}

/// A format its bytes announce.
struct Format {
    /// The extension a payload of it is stored with.
    extension: &'static str,
    /// The extensions that already say it, kept as declared.
    aliases: &'static [&'static str],
    /// It is a picture.
    picture: bool,
}

/// Every format [`sniffed`] knows, with its own extension first.
static FORMATS: [Format; 10] = [
    known("png", &["png"], true),
    known("jpg", &["jpg", "jpeg"], true),
    known("gif", &["gif"], true),
    known("webp", &["webp"], true),
    known("bmp", &["bmp"], true),
    known("ico", &["ico"], true),
    known("tiff", &["tiff", "tif"], true),
    known("pdf", &["pdf"], false),
    known("mp4", &["mp4", "m4v"], false),
    known("mov", &["mov"], false),
];

const fn known(extension: &'static str, aliases: &'static [&'static str], picture: bool) -> Format {
    Format {
        extension,
        aliases,
        picture,
    }
}

/// The format `head` starts with, if it is one [`FORMATS`] lists.
fn sniffed(head: &[u8]) -> Option<&'static Format> {
    let at = |offset: usize, bytes: &[u8]| head.get(offset..offset + bytes.len()) == Some(bytes);
    let index = if at(0, b"\x89PNG\r\n\x1a\n") {
        0
    } else if at(0, b"\xff\xd8\xff") {
        1
    } else if at(0, b"GIF87a") || at(0, b"GIF89a") {
        2
    } else if at(0, b"RIFF") && at(8, b"WEBP") {
        3
    } else if at(0, b"BM") && at(6, b"\0\0\0\0") {
        // A bitmap's reserved bytes are zero, so text starting "BM" isn't one.
        4
    } else if at(0, b"\0\0\x01\0") {
        5
    } else if at(0, b"II*\0") || at(0, b"MM\0*") {
        6
    } else if at(0, b"%PDF-") {
        7
    } else if at(4, b"ftyp") {
        if at(8, b"qt  ") { 9 } else { 8 }
    } else {
        return None;
    };
    FORMATS.get(index)
}

/// Whether `head` reads as UTF-8, a character cut off at its end allowed.
fn is_text(head: &[u8]) -> bool {
    match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(error) => error.error_len().is_none(),
    }
}

/// `name`'s stem and extension: `shot.png` is `("shot", Some("png"))`; a
/// leading dot doesn't start one.
fn split_extension(name: &str) -> (&str, Option<&str>) {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && !extension.is_empty() => {
            (stem, Some(extension))
        }
        _ => (name, None),
    }
}

#[cfg(test)]
mod tests {
    use super::{AttachmentKind, file_name, kind_of, preview, safe_name, stored_path};

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    const WEBP: &[u8] = b"RIFF\x24\0\0\0WEBPVP8 ";
    const MP4: &[u8] = b"\0\0\0\x18ftypisom\0\0\x02\0";
    const MOV: &[u8] = b"\0\0\0\x14ftypqt  \0\0\x02\0";

    #[test]
    fn a_file_is_named_after_its_bytes() {
        let table: [(Option<&str>, &[u8], &str); 11] = [
            (Some("shot.png"), PNG, "shot.png"),
            (Some("shot.gif"), WEBP, "shot.webp"),
            (Some("clip.gif"), MP4, "clip.mp4"),
            (Some("clip.mp4"), MOV, "clip.mov"),
            (Some("photo.JPEG"), b"\xff\xd8\xff\xe0", "photo.JPEG"),
            (Some("empty"), b"", "empty.txt"),
            (Some("notes"), b"hello \xe2\x82", "notes.txt"),
            (Some("blob"), b"\0\xff\xfe\x01", "blob.bin"),
            (Some("data.parquet"), b"PAR1\0\x15", "data.parquet"),
            (None, PNG, "attachment.png"),
            (Some("BMW.md"), b"BMW cars are fast", "BMW.md"),
        ];
        for (declared, head, named) in table {
            assert_eq!(file_name(declared, head), named, "{declared:?}");
        }
    }

    #[test]
    fn a_new_extension_shortens_the_stem_to_fit_a_file_name() {
        let long = "a".repeat(253);
        assert_eq!(
            file_name(Some(&long), PNG),
            format!("{}.png", "a".repeat(251))
        );
        let split = format!("{}é", "a".repeat(250));
        assert_eq!(
            file_name(Some(&split), PNG),
            format!("{}.png", "a".repeat(250))
        );
    }

    #[test]
    fn a_picture_is_an_image_and_anything_else_a_file() {
        assert_eq!(kind_of("shot.webp"), AttachmentKind::Image);
        assert_eq!(kind_of("scan.TIF"), AttachmentKind::Image);
        assert_eq!(kind_of("paper.pdf"), AttachmentKind::File);
        assert_eq!(kind_of("README"), AttachmentKind::File);
    }

    #[test]
    fn an_issue_or_a_pull_request_is_a_link_in_the_field_named_as_serde_names_it() {
        for kind in [
            AttachmentKind::LinearIssue,
            AttachmentKind::GithubIssue,
            AttachmentKind::PullRequest,
            AttachmentKind::GitlabIssue,
            AttachmentKind::MergeRequest,
        ] {
            assert!(kind.is_link() && !kind.in_tray(), "{kind:?}");
            let serde = serde_json::to_string(&kind).unwrap();
            assert_eq!(serde, format!("\"{}\"", kind.word()));
        }
        assert!(!AttachmentKind::Issue.is_link());
        assert!(!AttachmentKind::File.is_link());
    }

    #[test]
    fn a_session_is_a_reference_in_the_field_but_no_link() {
        let kind = AttachmentKind::Session;
        assert!(kind.is_reference() && !kind.is_link() && !kind.in_tray());
        assert_eq!(serde_json::to_string(&kind).unwrap(), "\"session\"");
        assert!(AttachmentKind::PullRequest.is_reference());
        assert!(!AttachmentKind::File.is_reference());
    }

    #[test]
    fn a_name_is_one_path_component() {
        assert_eq!(
            safe_name(" Run · dev-server.txt "),
            Some("Run · dev-server.txt".to_owned())
        );
        for bad in ["", " ", ".", "..", "a/b", "a\\b", "nul\0"] {
            assert_eq!(safe_name(bad), None, "{bad:?}");
        }
        assert_eq!(
            stored_path("ab12", "shot.png"),
            std::path::Path::new(".context/attachments/ab12/shot.png")
        );
    }

    #[test]
    fn a_preview_is_the_first_two_lines_with_words() {
        assert_eq!(
            preview("\n  \nfn main() {  \n    run();\n}\n"),
            "fn main() {\n    run();"
        );
        assert_eq!(preview(&"x".repeat(500)).chars().count(), 160);
    }
}
