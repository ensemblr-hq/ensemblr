//! Which of the code surface's notices a file or a diff earns. The daemon
//! of an older Environment still marks a binary file over 1 MiB as
//! truncated, though it has no lines to cut, so the line limit's notice is
//! chosen here, from what a side holds, and never from the mark alone.

use ensemblr_client::{TextAnswer, TextMeta};

/// What a file tab shows under its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileNotice {
    /// Nothing.
    None,
    /// Text cut at the display limit; carries the lines it has in all.
    Truncated(u32),
    /// A file with no text.
    Binary,
}

/// The notice a file's answer earns: the line limit's only for text, the
/// binary file's for anything with none, large or small alike.
///
/// # Parameters
/// - `answer`: what the daemon read.
///
/// # Returns
/// The notice to show.
pub(crate) fn file_notice(answer: &TextAnswer) -> FileNotice {
    match (&answer.text, answer.truncated) {
        (None, _) => FileNotice::Binary,
        (Some(_), true) => FileNotice::Truncated(answer.lines),
        (Some(_), false) => FileNotice::None,
    }
}

/// The lines of the first diff side the line limit cut, a binary side
/// never counting: it has no lines to cut.
///
/// # Parameters
/// - `old`: the old side's facts.
/// - `new`: the new side's facts.
///
/// # Returns
/// The cut side's line count, or `None` when no text side was cut.
pub(crate) fn diff_truncated_lines(old: &TextMeta, new: &TextMeta) -> Option<u32> {
    [old, new]
        .into_iter()
        .find(|meta| meta.truncated && !meta.binary)
        .map(|meta| meta.lines)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::ContentHash;

    use super::*;

    /// A file's answer with `text`, `truncated` and `lines` as given.
    ///
    /// # Parameters
    /// - `text`: the file's text, or `None` for a file with none.
    /// - `truncated`: whether the daemon marked it cut.
    /// - `lines`: how many lines it has in all.
    ///
    /// # Returns
    /// The answer, 2 MiB big with a fixed hash.
    fn answer(text: Option<&str>, truncated: bool, lines: u32) -> TextAnswer {
        TextAnswer {
            hash: ContentHash::from_bytes([0x42; 20]),
            text: text.map(str::to_owned),
            bytes: 2 * 1024 * 1024,
            lines,
            truncated,
            outside: false,
            resolved: None,
        }
    }

    /// A diff side's facts, 2 MiB big with a fixed hash.
    ///
    /// # Parameters
    /// - `binary`: whether the side is binary.
    /// - `truncated`: whether the line limit cut the side.
    /// - `lines`: how many lines the side has.
    ///
    /// # Returns
    /// The side's [`TextMeta`].
    fn meta(binary: bool, truncated: bool, lines: u32) -> TextMeta {
        TextMeta {
            hash: Some(ContentHash::from_bytes([0x42; 20])),
            lines,
            bytes: 2 * 1024 * 1024,
            binary,
            truncated,
        }
    }

    #[test]
    fn a_binary_file_marked_truncated_shows_the_binary_notice_a_small_one_shows() {
        assert_eq!(file_notice(&answer(None, true, 0)), FileNotice::Binary);
        assert_eq!(file_notice(&answer(None, false, 0)), FileNotice::Binary);
    }

    #[test]
    fn truncated_text_shows_the_line_limit_and_whole_text_nothing() {
        assert_eq!(
            file_notice(&answer(Some("a\nb"), true, 30_000)),
            FileNotice::Truncated(30_000)
        );
        assert_eq!(file_notice(&answer(Some("a"), false, 1)), FileNotice::None);
    }

    #[test]
    fn a_binary_diff_side_marked_truncated_earns_no_line_limit() {
        assert_eq!(
            diff_truncated_lines(&meta(true, true, 0), &meta(true, true, 0)),
            None
        );
    }

    #[test]
    fn a_truncated_text_side_beside_a_binary_one_keeps_its_notice() {
        assert_eq!(
            diff_truncated_lines(&meta(true, true, 0), &meta(false, true, 25_000)),
            Some(25_000)
        );
        assert_eq!(
            diff_truncated_lines(&meta(false, false, 3), &meta(false, true, 25_000)),
            Some(25_000)
        );
    }
}
