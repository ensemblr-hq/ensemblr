//! What the extension hands to the app: the files as they are, and the text,
//! links and title as one `concierge://share` link.
//!
//! The app checks and limits everything itself, as it does for any Share, and
//! tells the user what it left out. So nothing it would take is dropped here.

use std::path::{Path, PathBuf};

use concierge_core::{MAX_SHARED_TEXT, MAX_TITLE_LENGTH, Share, share_link};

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
    /// Sorts `items` into files and one link. An address the app takes for no
    /// link, such as a `mailto:` one, goes as text. A title alone shares
    /// nothing, and neither does text the app would find empty.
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
                    Piece::Link(link) if is_link(&link) => links.push(link),
                    Piece::Link(address) => texts.push(address),
                    Piece::Text(text) => texts.push(text),
                }
            }
        }
        let text = cut(texts.join("\n\n"));
        let title = titles.first().map(String::as_str);
        let link = share_link(&text, &links, title);
        let has_something = Share::from_link(&link).is_ok_and(|share| !share.is_empty());
        let link = has_something.then_some(link);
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
    /// no other: Safari sends it that way. Content is left out when a text
    /// piece says the same.
    fn title_and_text(&self) -> (Option<String>, Option<String>) {
        let filled = |text: &Option<String>| text.clone().filter(|text| !text.trim().is_empty());
        let title = filled(&self.title);
        let Some(content) = filled(&self.content) else {
            return (title, None);
        };
        let says_the_same = |text: &str| text.trim() == content.trim();
        let mut pieces = self.pieces.iter();
        if pieces.any(|piece| matches!(piece, Piece::Text(text) if says_the_same(text))) {
            return (title, None);
        }
        let has_link = self
            .pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Link(_)));
        let reads_as_title = content.len() <= MAX_TITLE_LENGTH && !content.trim().contains('\n');
        let is_title = title.as_deref().is_none_or(says_the_same);
        if has_link && reads_as_title && is_title {
            (title.or(Some(content)), None)
        } else {
            (title, Some(content))
        }
    }
}

/// Whether the app takes `address` for a link.
fn is_link(address: &str) -> bool {
    !Share::new().with_link(address).links().is_empty()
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
    fn text_is_left_out_only_when_a_piece_says_the_same() {
        let no = item(Some("no"), vec![Piece::Text("not approved".to_owned())]);
        let titled = Item {
            title: Some("Tea".to_owned()),
            ..item(Some("Tea"), Vec::new())
        };

        assert_eq!(read(&Handover::of(vec![no])).text(), "no\n\nnot approved");
        assert_eq!(read(&Handover::of(vec![titled])).text(), "Tea");
    }

    #[test]
    fn an_address_that_isnt_a_link_to_the_app_goes_as_text() {
        let address = "mailto:me@example.com";

        let share = read(&Handover::of(vec![item(
            None,
            vec![Piece::Link(address.to_owned())],
        )]));

        assert_eq!(share.text(), address);
        assert_eq!(share.links(), Vec::<String>::new());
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
        for unseen in [" \n", "\u{200B}\u{7}"] {
            assert!(Handover::of(vec![item(Some(unseen), Vec::new())]).is_empty());
        }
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
