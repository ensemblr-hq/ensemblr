//! What the extension hands to the app: the files as they are, and the text,
//! links and title as one `concierge://share` link.
//!
//! The app checks and limits everything itself, as it does for any Share, and
//! tells the user what it left out. So nothing is dropped here.

use std::path::{Path, PathBuf};

use concierge_core::{MAX_SHARED_TEXT, MAX_TITLE_LENGTH, share_link};

/// The most text handed over, in bytes. Twice what the app keeps, so the app
/// still sees that text was cut, and a link never grows without a limit.
const MAX_HANDED_TEXT: usize = 2 * MAX_SHARED_TEXT;

/// One thing an app shared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// A file on disk.
    File(PathBuf),
    /// A link, such as a web page's address.
    Link(String),
    /// Text.
    Text(String),
}

/// One item of a Share request: its pieces, and what the app wrote about them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    /// The item's title.
    pub title: Option<String>,
    /// The item's own text: the text that was shared when there are no text
    /// pieces, or a page's title beside its link.
    pub content: Option<String>,
    /// What is attached.
    pub pieces: Vec<Piece>,
}

/// What the app gets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Handover {
    /// Files to open in the app, in the order they were shared.
    pub files: Vec<PathBuf>,
    /// The `concierge://share` link to open in it.
    pub link: Option<String>,
}

impl Handover {
    /// Sorts `items` into files and one link. A title alone shares nothing.
    #[must_use]
    pub fn of(items: Vec<Item>) -> Self {
        let mut files = Vec::new();
        let mut links = Vec::new();
        let mut texts = Vec::new();
        let mut titles = Vec::new();
        for item in items {
            let (title, content) = item.title_and_text();
            titles.extend(title);
            texts.extend(content);
            for piece in item.pieces {
                match piece {
                    Piece::File(file) => files.push(file),
                    Piece::Link(link) => links.push(link),
                    Piece::Text(text) => texts.push(text),
                }
            }
        }
        let text = cut(texts.join("\n\n"));
        let title = titles.first().map(String::as_str);
        let link =
            (!text.is_empty() || !links.is_empty()).then(|| share_link(&text, &links, title));
        Self { files, link }
    }

    /// Whether there is nothing to hand over.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.files.is_empty() && self.link.is_none()
    }
}

impl Item {
    /// The item's title, and its content when that is text to share. Beside a
    /// link, content as short as a title is the page's title when the item has
    /// no other: Safari sends it that way. Content that repeats the title or
    /// stands in a text piece is left out.
    fn title_and_text(&self) -> (Option<String>, Option<String>) {
        let filled = |text: &Option<String>| text.clone().filter(|text| !text.trim().is_empty());
        let title = filled(&self.title);
        let Some(content) = filled(&self.content) else {
            return (title, None);
        };
        let has_link = self
            .pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Link(_)));
        let repeats = |text: &str| text.contains(content.trim());
        let is_repeated = title
            .as_deref()
            .is_some_and(|title| title.trim() == content.trim())
            || self
                .pieces
                .iter()
                .any(|piece| matches!(piece, Piece::Text(text) if repeats(text)));
        let reads_as_title = content.len() <= MAX_TITLE_LENGTH && !content.trim().contains('\n');
        if is_repeated {
            (title, None)
        } else if has_link && reads_as_title && title.is_none() {
            (Some(content), None)
        } else {
            (title, Some(content))
        }
    }
}

/// `text` cut to [`MAX_HANDED_TEXT`] on a character boundary.
fn cut(mut text: String) -> String {
    text.truncate(text.floor_char_boundary(MAX_HANDED_TEXT));
    text
}

/// The app that holds the extension's bundle at `extension`:
/// `<app>.app/Contents/PlugIns/<name>.appex`. `None` anywhere else.
#[must_use]
pub fn enclosing_app(extension: &Path) -> Option<&Path> {
    let plug_ins = extension.parent()?;
    let contents = plug_ins.parent()?;
    let app = contents.parent()?;
    (plug_ins.ends_with("Contents/PlugIns") && app.extension()? == "app").then_some(app)
}

#[cfg(test)]
mod tests {
    use concierge_core::Share;

    use super::*;

    /// The Share the app reads from `handover`'s link.
    fn read(handover: &Handover) -> Share {
        Share::from_link(handover.link.as_deref().expect("a link is handed over")).unwrap()
    }

    /// An item with `content` and `pieces`, and no title.
    fn item(content: Option<&str>, pieces: Vec<Piece>) -> Item {
        Item {
            title: None,
            content: content.map(str::to_owned),
            pieces,
        }
    }

    #[test]
    fn files_go_as_files_in_the_order_they_were_shared() {
        let files = ["/tmp/b.pdf", "/tmp/a é.png"].map(PathBuf::from);

        let handover = Handover::of(vec![item(None, files.clone().map(Piece::File).to_vec())]);

        assert_eq!(handover.files, files);
        assert_eq!(handover.link, None);
    }

    #[test]
    fn a_page_goes_as_its_link_with_its_title() {
        let page = "https://example.com/a?b=c&d=e+f";

        let handover = Handover::of(vec![item(
            Some("Tea & cake"),
            vec![Piece::Link(page.to_owned())],
        )]);

        let share = read(&handover);
        assert_eq!(share.links(), [page]);
        assert_eq!(share.title(), Some("Tea & cake"));
        assert_eq!(share.text(), "");
    }

    #[test]
    fn selected_text_goes_as_text_whether_the_item_or_a_piece_holds_it() {
        let text = "one\ntwo";

        for shared in [
            item(Some(text), Vec::new()),
            item(None, vec![Piece::Text(text.to_owned())]),
            item(Some(text), vec![Piece::Text(text.to_owned())]),
        ] {
            let share = read(&Handover::of(vec![shared]));
            assert_eq!(share.text(), text);
            assert_eq!(share.title(), None);
        }
    }

    #[test]
    fn a_long_text_beside_a_link_is_text_and_not_its_title() {
        let quote = "word ".repeat(MAX_TITLE_LENGTH);

        let share = read(&Handover::of(vec![item(
            Some(&quote),
            vec![Piece::Link("https://example.com".to_owned())],
        )]));

        assert_eq!(share.text(), quote.trim());
        assert_eq!(share.links(), ["https://example.com"]);
        assert_eq!(share.title(), None);
    }

    #[test]
    fn a_note_beside_a_titled_page_or_a_quote_isnt_lost() {
        let page = Piece::Link("https://example.com".to_owned());
        let titled = Item {
            title: Some("Tea".to_owned()),
            ..item(Some("my note"), vec![page.clone()])
        };
        let quoted = item(Some("my note"), vec![Piece::Text("quote".to_owned())]);
        let repeated = Item {
            title: Some("Tea".to_owned()),
            ..item(Some("Tea"), vec![page])
        };

        let share = read(&Handover::of(vec![titled]));
        assert_eq!((share.title(), share.text()), (Some("Tea"), "my note"));
        let share = read(&Handover::of(vec![quoted]));
        assert_eq!(share.text(), "my note\n\nquote");
        let share = read(&Handover::of(vec![repeated]));
        assert_eq!((share.title(), share.text()), (Some("Tea"), ""));
    }

    #[test]
    fn a_files_caption_goes_along_as_text() {
        let handover = Handover::of(vec![item(
            Some("Look at this"),
            vec![Piece::File(PathBuf::from("/tmp/a.png"))],
        )]);

        assert_eq!(handover.files, [PathBuf::from("/tmp/a.png")]);
        assert_eq!(read(&handover).text(), "Look at this");
    }

    #[test]
    fn a_title_or_blank_text_alone_is_nothing_to_hand_over() {
        let titled = Item {
            title: Some("Untitled".to_owned()),
            ..Item::default()
        };

        assert!(Handover::of(Vec::new()).is_empty());
        assert!(Handover::of(vec![titled]).is_empty());
        assert!(Handover::of(vec![item(Some(" \n"), Vec::new())]).is_empty());
    }

    #[test]
    fn text_past_the_limit_is_handed_over_so_the_app_can_say_it_was_cut() {
        let share = read(&Handover::of(vec![item(
            Some(&"é".repeat(3 * MAX_SHARED_TEXT)),
            Vec::new(),
        )]));

        assert_eq!(share.text().len(), MAX_SHARED_TEXT);
        assert!(share.left_out().text_cut);
    }

    #[test]
    fn the_app_is_the_bundle_around_the_extension() {
        assert_eq!(
            enclosing_app(Path::new(
                "/Volumes/x/Concierge.app/Contents/PlugIns/ConciergeShare.appex"
            )),
            Some(Path::new("/Volumes/x/Concierge.app"))
        );
        for elsewhere in [
            "/tmp/ConciergeShare.appex",
            "/tmp/Concierge/Contents/PlugIns/ConciergeShare.appex",
            "/tmp/Concierge.app/Contents/Library/ConciergeShare.appex",
        ] {
            assert_eq!(enclosing_app(Path::new(elsewhere)), None, "{elsewhere}");
        }
    }
}
