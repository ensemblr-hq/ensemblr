//! [`Catalogue`]: one crate's messages in every language it ships, read in
//! the language on screen.

use std::collections::HashMap;
use std::sync::OnceLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use fluent_syntax::ast;
use unic_langid::LanguageIdentifier;

use crate::Msg;
use crate::language::{Language, current};

/// A crate's messages: for each language, the text of its Fluent files.
/// Each language is parsed the first time it is read, and its messages
/// without arguments are written out then, so reading one costs a lookup.
pub struct Catalogue {
    /// Each language's code and its files' text.
    sources: &'static [(&'static str, &'static [&'static str])],
    /// Each language of [`Language::ALL`], once read: `None` where the
    /// catalogue doesn't ship it.
    loaded: [OnceLock<Option<Loaded>>; Language::ALL.len()],
}

impl std::fmt::Debug for Catalogue {
    /// Writes the languages the catalogue ships.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let languages: Vec<&str> = self.sources.iter().map(|(code, _)| *code).collect();
        f.debug_struct("Catalogue")
            .field("languages", &languages)
            .finish_non_exhaustive()
    }
}

/// One language of a catalogue, parsed.
struct Loaded {
    /// Its messages, to format those with arguments.
    bundle: FluentBundle<FluentResource>,
    /// Its messages without arguments, written out, by id.
    plain: HashMap<String, String>,
}

/// A message's argument: a number, which also picks a plural form, or text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    /// A whole number.
    Number(i64),
    /// Text, written in as it is.
    Text(String),
}

impl Catalogue {
    /// A catalogue of `sources`: each language's code and its files' text,
    /// as [`catalogue!`](crate::catalogue) lists them.
    #[must_use]
    pub const fn new(sources: &'static [(&'static str, &'static [&'static str])]) -> Self {
        Self {
            sources,
            loaded: [const { OnceLock::new() }; Language::ALL.len()],
        }
    }

    /// The message `id`, which takes no arguments, in the language on
    /// screen; in English where that language lacks it, and `id` itself
    /// where English does too, which the catalogues' test rules out.
    #[must_use]
    pub fn text(&'static self, id: &'static str) -> &'static str {
        self.text_in(current(), id)
            .or_else(|| self.text_in(Language::English, id))
            .unwrap_or(id)
    }

    /// The message `id` in `language`, if the catalogue has it there and it
    /// takes no arguments.
    #[must_use]
    pub fn text_in(&'static self, language: Language, id: &str) -> Option<&'static str> {
        let loaded = self.loaded(language)?;
        loaded.plain.get(id).map(String::as_str)
    }

    /// The message `id` with `args`, in the language on screen; in English
    /// where that language lacks it, and `id` itself where English does too.
    #[must_use]
    pub fn text_with(&self, id: &str, args: &[(&str, Arg)]) -> String {
        self.text_with_in(current(), id, args)
            .or_else(|| self.text_with_in(Language::English, id, args))
            .unwrap_or_else(|| id.to_owned())
    }

    /// The message `id` with `args` in `language`, if the catalogue has it
    /// there.
    #[must_use]
    pub fn text_with_in(
        &self,
        language: Language,
        id: &str,
        args: &[(&str, Arg)],
    ) -> Option<String> {
        let loaded = self.loaded(language)?;
        let pattern = loaded.bundle.get_message(id)?.value()?;
        let mut fluent = FluentArgs::new();
        for (name, arg) in args {
            fluent.set(*name, FluentValue::from(arg.clone()));
        }
        let mut errors = Vec::new();
        let text = loaded
            .bundle
            .format_pattern(pattern, Some(&fluent), &mut errors);
        if !errors.is_empty() {
            tracing::warn!(
                id,
                language = language.code(),
                ?errors,
                "a message's arguments don't match"
            );
        }
        Some(text.into_owned())
    }

    /// `language`, parsed the first time it is asked for; `None` where the
    /// catalogue doesn't ship it.
    fn loaded(&self, language: Language) -> Option<&Loaded> {
        self.loaded
            .get(language.index())?
            .get_or_init(|| self.load(language))
            .as_ref()
    }

    /// Parses `language`'s files into a bundle and writes out its messages
    /// without arguments. A file that doesn't parse whole keeps what does,
    /// and says what didn't in the log; the catalogues' test fails on it.
    fn load(&self, language: Language) -> Option<Loaded> {
        let (_, files) = self
            .sources
            .iter()
            .find(|(code, _)| *code == language.code())?;
        let locale: LanguageIdentifier = language.code().parse().ok()?;
        let mut bundle = FluentBundle::new_concurrent(vec![locale]);
        bundle.set_use_isolating(false);
        let mut ids = Vec::new();
        for source in *files {
            let resource = FluentResource::try_new((*source).to_owned()).unwrap_or_else(
                |(resource, errors)| {
                    tracing::warn!(
                        language = language.code(),
                        ?errors,
                        "a catalogue file doesn't parse"
                    );
                    resource
                },
            );
            ids.extend(resource.entries().filter_map(|entry| match entry {
                ast::Entry::Message(message) => Some(message.id.name.to_owned()),
                _ => None,
            }));
            if let Err(errors) = bundle.add_resource(resource) {
                tracing::warn!(
                    language = language.code(),
                    ?errors,
                    "a catalogue repeats a message"
                );
            }
        }
        let plain = ids
            .into_iter()
            .filter_map(|id| {
                let pattern = bundle.get_message(&id)?.value()?;
                let mut errors = Vec::new();
                let text = bundle
                    .format_pattern(pattern, None, &mut errors)
                    .into_owned();
                errors.is_empty().then_some((id, text))
            })
            .collect();
        Some(Loaded { bundle, plain })
    }
}

impl From<Arg> for FluentValue<'static> {
    /// The argument as Fluent takes it.
    fn from(arg: Arg) -> Self {
        match arg {
            Arg::Number(number) => Self::from(number),
            Arg::Text(text) => Self::from(text),
        }
    }
}

/// Implements `From` for [`Arg`] for integers that widen to `i64`.
macro_rules! whole {
    ($($ty:ty),*) => {$(
        impl From<$ty> for Arg {
            /// The number.
            fn from(number: $ty) -> Self {
                Self::Number(i64::from(number))
            }
        }
    )*};
}

/// Implements `From` for [`Arg`] for integers that may not fit an `i64`,
/// which saturate.
macro_rules! wide {
    ($($ty:ty),*) => {$(
        impl From<$ty> for Arg {
            /// The number, `i64::MAX` past it.
            fn from(number: $ty) -> Self {
                Self::Number(i64::try_from(number).unwrap_or(i64::MAX))
            }
        }
    )*};
}

whole!(u8, u16, u32, i8, i16, i32, i64);
wide!(u64, usize, isize);

impl From<&str> for Arg {
    /// The text.
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Arg {
    /// The text.
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&String> for Arg {
    /// The text.
    fn from(text: &String) -> Self {
        Self::Text(text.clone())
    }
}

impl From<Msg> for Arg {
    /// The message's text in the language on screen.
    fn from(message: Msg) -> Self {
        Self::Text(message.get().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::{Arg, Catalogue};
    use crate::{Language, set};

    /// A catalogue in English and Russian, with a plural.
    static WORDS: Catalogue = Catalogue::new(&[
        (
            "en",
            &[
                "done = Done\nfiles = { $n ->\n    [one] { $n } file\n   *[other] { $n } files\n}\nonly-en = Only English\n",
            ],
        ),
        (
            "ru",
            &[
                "done = Готово\nfiles = { $n ->\n    [one] { $n } файл\n    [few] { $n } файла\n   *[many] { $n } файлов\n}\n",
            ],
        ),
    ]);

    /// The plural message for `n`.
    fn files(n: usize) -> String {
        WORDS.text_with("files", &[("n", Arg::from(n))])
    }

    #[test]
    fn a_message_reads_in_the_language_on_screen() {
        let _language = crate::language::isolate_for_test();
        assert_eq!(WORDS.text("done"), "Done");
        set(Language::Russian);
        assert_eq!(WORDS.text("done"), "Готово");
        set(Language::English);
    }

    #[test]
    fn each_language_counts_by_its_own_rules() {
        let _language = crate::language::isolate_for_test();
        assert_eq!(files(1), "1 file");
        assert_eq!(files(2), "2 files");
        set(Language::Russian);
        assert_eq!(files(1), "1 файл");
        assert_eq!(files(3), "3 файла");
        assert_eq!(files(11), "11 файлов");
        assert_eq!(files(21), "21 файл");
        set(Language::English);
    }

    #[test]
    fn a_missing_message_falls_back_to_english_then_to_its_id() {
        let _language = crate::language::isolate_for_test();
        set(Language::Russian);
        assert_eq!(WORDS.text("only-en"), "Only English");
        assert_eq!(WORDS.text("nowhere"), "nowhere");
        set(Language::Greek);
        assert_eq!(WORDS.text("done"), "Done");
        set(Language::English);
    }
}
