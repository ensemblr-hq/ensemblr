//! What an event is about.

use std::fmt;

use uuid::Uuid;

/// What kind of thing an event is about, named by the app that defines it
/// as `<app>/<thing>`, such as `ensemblr/workspace`. Each app declares its
/// own as constants; this crate knows none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubjectKind(&'static str);

impl SubjectKind {
    /// The kind spelled `kind`.
    ///
    /// # Panics
    ///
    /// Unless `kind` is `<app>/<thing>`, both parts non-empty and of
    /// lowercase ASCII letters, digits, `-` and `_`. In a `const`, that is a
    /// compile error.
    #[must_use]
    pub const fn new(kind: &'static str) -> Self {
        let bytes = kind.as_bytes();
        let mut slash = None;
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' => {}
                b'/' if slash.is_none() => slash = Some(i),
                _ => panic!("a subject kind is <app>/<thing> in lowercase ASCII"),
            }
            i += 1;
        }
        match slash {
            Some(at) if at > 0 && at + 1 < bytes.len() => Self(kind),
            _ => panic!("a subject kind is <app>/<thing> in lowercase ASCII"),
        }
    }

    /// The kind's name, `<app>/<thing>`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// The kind among `known` spelled `text`, if any: how a log that keeps
    /// kinds as text reads one back.
    #[must_use]
    pub fn find(text: &str, known: &[Self]) -> Option<Self> {
        known.iter().copied().find(|kind| kind.0 == text)
    }
}

impl fmt::Display for SubjectKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// The one thing an event is about: its kind and its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Subject {
    /// What kind of thing it is.
    pub kind: SubjectKind,
    /// Which one.
    pub id: Uuid,
}

#[cfg(test)]
mod tests {
    use super::SubjectKind;

    const NOTE: SubjectKind = SubjectKind::new("test/note");
    const BOOK: SubjectKind = SubjectKind::new("test-app/book_2");

    #[test]
    fn a_kind_is_spelled_as_the_app_named_it() {
        assert_eq!(NOTE.as_str(), "test/note");
        assert_eq!(BOOK.to_string(), "test-app/book_2");
    }

    #[test]
    fn a_kind_is_found_among_the_known_by_its_spelling() {
        assert_eq!(SubjectKind::find("test/note", &[BOOK, NOTE]), Some(NOTE));
        assert_eq!(SubjectKind::find("test/other", &[BOOK, NOTE]), None);
    }

    #[test]
    fn a_kind_without_an_app_and_a_thing_is_refused() {
        for kind in [
            "note",
            "/note",
            "test/",
            "test/a/b",
            "Test/note",
            "test/no te",
            "",
        ] {
            assert!(
                std::panic::catch_unwind(|| SubjectKind::new(kind)).is_err(),
                "{kind:?} was taken"
            );
        }
    }
}
