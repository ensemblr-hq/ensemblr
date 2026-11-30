//! [`Msg`]: a handle on one message of a catalogue, which reads itself in
//! the language on screen whenever it is shown.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

use gpui::{IntoElement, SharedString};

use crate::Catalogue;

/// A message without arguments, named by its id. It can be a `const`, and
/// it stands in wherever text goes: drawn, shown, compared or turned into
/// a `SharedString`, it reads in the language on screen at that moment, so
/// a view drawn again after the language changes shows the new one.
#[derive(Clone, Copy)]
pub struct Msg {
    /// The catalogue the message is in.
    catalogue: fn() -> &'static Catalogue,
    /// The message's id.
    id: &'static str,
}

impl Msg {
    /// The message `id` of the catalogue `catalogue` returns. Crates make
    /// one through the `msg` function [`catalogue!`](crate::catalogue)
    /// writes.
    #[must_use]
    pub const fn new(catalogue: fn() -> &'static Catalogue, id: &'static str) -> Self {
        Self { catalogue, id }
    }

    /// The message's id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        self.id
    }

    /// The message in the language on screen.
    #[must_use]
    pub fn get(self) -> &'static str {
        (self.catalogue)().text(self.id)
    }
}

impl fmt::Debug for Msg {
    /// Writes the id and the text on screen.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Msg({} = {:?})", self.id, self.get())
    }
}

impl PartialEq for Msg {
    /// Whether both name the same message.
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Msg {}

impl Hash for Msg {
    /// Hashes the id.
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl Deref for Msg {
    type Target = str;

    /// The message in the language on screen.
    fn deref(&self) -> &str {
        self.get()
    }
}

impl AsRef<str> for Msg {
    /// The message in the language on screen.
    fn as_ref(&self) -> &str {
        self.get()
    }
}

impl fmt::Display for Msg {
    /// Writes the message in the language on screen.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.get())
    }
}

impl From<Msg> for &'static str {
    /// The message in the language on screen.
    fn from(message: Msg) -> Self {
        message.get()
    }
}

impl From<Msg> for String {
    /// The message in the language on screen, owned.
    fn from(message: Msg) -> Self {
        message.get().to_owned()
    }
}

impl From<Msg> for SharedString {
    /// The message in the language on screen, as GPUI keeps text.
    fn from(message: Msg) -> Self {
        Self::new_static(message.get())
    }
}

impl IntoElement for Msg {
    type Element = &'static str;

    /// The message in the language on screen, drawn as text.
    fn into_element(self) -> Self::Element {
        self.get()
    }
}

impl PartialEq<str> for Msg {
    /// Whether the message reads `other` in the language on screen.
    fn eq(&self, other: &str) -> bool {
        self.get() == other
    }
}

impl PartialEq<&str> for Msg {
    /// Whether the message reads `other` in the language on screen.
    fn eq(&self, other: &&str) -> bool {
        self.get() == *other
    }
}

impl PartialEq<String> for Msg {
    /// Whether the message reads `other` in the language on screen.
    fn eq(&self, other: &String) -> bool {
        self.get() == other
    }
}

impl PartialEq<Msg> for &str {
    /// Whether `other` reads this in the language on screen.
    fn eq(&self, other: &Msg) -> bool {
        *self == other.get()
    }
}

impl PartialEq<Msg> for str {
    /// Whether `other` reads this in the language on screen.
    fn eq(&self, other: &Msg) -> bool {
        self == other.get()
    }
}

impl PartialEq<Msg> for String {
    /// Whether `other` reads this in the language on screen.
    fn eq(&self, other: &Msg) -> bool {
        self == other.get()
    }
}

#[cfg(test)]
mod tests {
    use gpui::SharedString;

    use super::Msg;
    use crate::{Catalogue, Language, set};

    /// A catalogue of one message in two languages.
    static WORDS: Catalogue =
        Catalogue::new(&[("en", &["done = Done\n"]), ("el", &["done = Έγινε\n"])]);

    /// [`WORDS`], as a [`Msg`] names its catalogue.
    fn words() -> &'static Catalogue {
        &WORDS
    }

    /// The one message, as a constant.
    const DONE: Msg = Msg::new(words, "done");

    #[test]
    fn a_message_reads_in_the_language_on_screen_each_time_it_is_shown() {
        let _language = crate::language::isolate_for_test();
        assert_eq!(DONE, "Done");
        set(Language::Greek);
        assert_eq!(DONE.to_string(), "Έγινε");
        assert_eq!(SharedString::from(DONE), "Έγινε");
        assert_eq!(DONE.len(), "Έγινε".len());
        set(Language::English);
        assert_eq!("Done", DONE);
    }
}
