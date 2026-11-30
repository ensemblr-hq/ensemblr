//! The languages both apps' UIs speak (ADR 0212). One language is on screen
//! at a time, process-wide: [`current`] reads it and [`set`] changes it.
//!
//! Every word a view draws comes from its crate's [`Catalogue`]: Fluent
//! files under `locales/<language>/`, one set per crate, which the
//! [`catalogue!`] macro builds in. A crate names a message by its id, as a
//! literal, through the three functions the macro writes: `msg("id")` for a
//! [`Msg`] that reads itself whenever it is shown, `tr("id")` for the text
//! now, and `tr_with("id", &[("n", n.into())])` for one with arguments.
//! Plurals live in the files, as Fluent selectors, so each language counts
//! by its own rules. [`check::catalogue`] is each crate's test that every
//! language has every message the code names.
//!
//! Only presentation changes with the language. What an app sends an agent,
//! writes to disk or hands another program stays as it is, and nothing here
//! tells an agent which language to answer in: the conversation decides.

mod catalogue;
pub mod check;
mod format;
mod language;
mod msg;

pub use catalogue::{Arg, Catalogue};
pub use format::{
    TARGET_MARKER, decimal, decimal_in, join_sentences, join_sentences_in, split_at_target,
};
pub use language::{Choice, Language, TestLanguage, current, isolate_for_test, set, system};
pub use msg::Msg;

/// Builds the calling crate's catalogue in from `locales/<language>/<file>.ftl`
/// under its manifest directory, for each language listed and each file.
///
/// It writes, in the calling module:
/// - `CATALOGUE`, the [`Catalogue`], and `CATALOGUE_LANGUAGES` and
///   `CATALOGUE_FILES`, what it was built from, for the catalogues' test;
/// - `catalogue()`, the catalogue;
/// - `msg(id)`, a [`Msg`] of it, which can be a `const`;
/// - `tr(id)`, the message's text in the language on screen;
/// - `tr_with(id, args)`, the message with arguments.
///
/// ```ignore
/// ensemblr_lang::catalogue!(languages: ["en", "ru"], files: ["board", "chat"]);
/// ```
#[macro_export]
macro_rules! catalogue {
    (languages: [$($language:literal),+ $(,)?], files: $files:tt $(,)?) => {
        /// This crate's catalogue: every file of `locales/`, in every
        /// language it ships (ADR 0212).
        static CATALOGUE: $crate::Catalogue =
            $crate::Catalogue::new(&[$($crate::__catalogue_language!($language, $files)),+]);

        /// The languages [`CATALOGUE`] holds, for the catalogues' test.
        #[cfg(test)]
        pub(crate) const CATALOGUE_LANGUAGES: &[&str] = &[$($language),+];

        /// The files [`CATALOGUE`] holds in each language, for the
        /// catalogues' test.
        #[cfg(test)]
        pub(crate) const CATALOGUE_FILES: &[&str] = &$files;

        /// This crate's catalogue.
        pub(crate) fn catalogue() -> &'static $crate::Catalogue {
            &CATALOGUE
        }

        /// The message `id` of this crate's catalogue, read in the language
        /// on screen whenever it is shown.
        pub(crate) const fn msg(id: &'static str) -> $crate::Msg {
            $crate::Msg::new(catalogue, id)
        }

        /// The message `id`, which takes no arguments, in the language on
        /// screen.
        pub(crate) fn tr(id: &'static str) -> &'static str {
            CATALOGUE.text(id)
        }

        /// The message `id` with `args`, in the language on screen.
        pub(crate) fn tr_with(id: &'static str, args: &[(&str, $crate::Arg)]) -> String {
            CATALOGUE.text_with(id, args)
        }
    };
}

/// One language's entry of [`catalogue!`]: its code and its files' text.
#[doc(hidden)]
#[macro_export]
macro_rules! __catalogue_language {
    ($language:literal, [$($file:literal),+ $(,)?]) => {
        (
            $language,
            &[$(include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/locales/",
                $language,
                "/",
                $file,
                ".ftl"
            ))),+],
        )
    };
}
