//! The languages the UI ships in, the one on screen, the user's choice
//! among them and the system's own.

use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering};

/// A language the UI ships in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Language {
    /// English, the language every message is written in first.
    #[default]
    English,
    /// German.
    German,
    /// Spanish.
    Spanish,
    /// French.
    French,
    /// Italian.
    Italian,
    /// Russian.
    Russian,
    /// Greek.
    Greek,
    /// Japanese.
    Japanese,
    /// Korean.
    Korean,
    /// Chinese in simplified characters.
    ChineseSimplified,
    /// Chinese in traditional characters.
    ChineseTraditional,
}

/// The language on screen, as its place in [`Language::ALL`]. English until
/// an app calls [`set`], so tests and offline views read English.
static CURRENT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// The language used on this thread inside an isolated test.
    static TEST_LANGUAGE: Cell<Option<Language>> = const { Cell::new(None) };
}

impl Language {
    /// Every language, in the order a language picker lists them.
    pub const ALL: [Self; 11] = [
        Self::English,
        Self::German,
        Self::Spanish,
        Self::French,
        Self::Italian,
        Self::Russian,
        Self::Greek,
        Self::Japanese,
        Self::Korean,
        Self::ChineseSimplified,
        Self::ChineseTraditional,
    ];

    /// The language's code: its settings value and its catalogue folder,
    /// as BCP 47 writes it (`en`, `zh-Hans`).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::Italian => "it",
            Self::Russian => "ru",
            Self::Greek => "el",
            Self::Japanese => "ja",
            Self::Korean => "ko",
            Self::ChineseSimplified => "zh-Hans",
            Self::ChineseTraditional => "zh-Hant",
        }
    }

    /// The language whose [`code`](Self::code) is `code`, or `None`.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }

    /// The language's name in itself, as a language picker shows it in
    /// every UI language.
    #[must_use]
    pub const fn endonym(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Spanish => "Español",
            Self::French => "Français",
            Self::Italian => "Italiano",
            Self::Russian => "Русский",
            Self::Greek => "Ελληνικά",
            Self::Japanese => "日本語",
            Self::Korean => "한국어",
            Self::ChineseSimplified => "简体中文",
            Self::ChineseTraditional => "繁體中文",
        }
    }

    /// The locale GPUI's components know the language by, or `None` where
    /// they don't ship it and keep their English.
    #[must_use]
    pub const fn component_locale(self) -> Option<&'static str> {
        match self {
            Self::English => Some("en"),
            Self::Russian => Some("ru"),
            Self::Italian => Some("it"),
            Self::ChineseSimplified => Some("zh-CN"),
            Self::ChineseTraditional => Some("zh-TW"),
            Self::German
            | Self::Spanish
            | Self::French
            | Self::Greek
            | Self::Japanese
            | Self::Korean => None,
        }
    }

    /// The language a locale tag names, if the UI ships in it: `ru-RU`,
    /// `ru_RU.UTF-8`, `el` and `en-GB` each name one. Chinese goes by its
    /// script, else its region: `zh-Hant-HK`, `zh_TW` and `zh-MO` are
    /// traditional, `zh-Hans`, `zh_CN` and a bare `zh` simplified. `C`,
    /// `POSIX` and any other language are `None`.
    #[must_use]
    pub fn from_locale(tag: &str) -> Option<Self> {
        let tag = tag.split(['.', '@']).next().unwrap_or_default();
        let mut subtags = tag.split(['-', '_']).map(str::to_ascii_lowercase);
        let primary = subtags.next().unwrap_or_default();
        if primary != "zh" {
            return Self::from_code(&primary).filter(|language| !language.is_chinese());
        }
        let rest: Vec<String> = subtags.collect();
        let traditional = rest.iter().any(|subtag| subtag == "hant")
            || (!rest.iter().any(|subtag| subtag == "hans")
                && rest
                    .iter()
                    .any(|subtag| matches!(subtag.as_str(), "tw" | "hk" | "mo")));
        Some(if traditional {
            Self::ChineseTraditional
        } else {
            Self::ChineseSimplified
        })
    }

    /// Whether the language is one of the two Chinese ones.
    const fn is_chinese(self) -> bool {
        matches!(self, Self::ChineseSimplified | Self::ChineseTraditional)
    }

    /// The language's place in [`Language::ALL`].
    pub(crate) fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|language| *language == self)
            .unwrap_or_default()
    }

    /// The language's place in [`Language::ALL`], as [`CURRENT`] keeps it.
    fn stored(self) -> u8 {
        u8::try_from(self.index()).unwrap_or_default()
    }

    /// The language at `index` in [`Language::ALL`]; English for any other.
    fn from_index(index: u8) -> Self {
        Self::ALL
            .get(usize::from(index))
            .copied()
            .unwrap_or_default()
    }
}

/// The language the user picked in Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Choice {
    /// The system's language when the UI ships in it, else English.
    #[default]
    System,
    /// One language, whatever the system's is.
    Fixed(Language),
}

impl Choice {
    /// Every choice, in the order a picker lists them: System, then every
    /// language.
    #[must_use]
    pub fn all() -> Vec<Self> {
        std::iter::once(Self::System)
            .chain(Language::ALL.into_iter().map(Self::Fixed))
            .collect()
    }

    /// The choice a settings value names: `system`, or a language's code.
    /// Anything else is `System`, the default.
    #[must_use]
    pub fn from_setting(value: &str) -> Self {
        Language::from_code(value).map_or(Self::System, Self::Fixed)
    }

    /// The value a settings file keeps for the choice.
    #[must_use]
    pub const fn setting(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Fixed(language) => language.code(),
        }
    }

    /// The language the choice shows, with `System` as `system`.
    #[must_use]
    pub const fn resolve(self, system: Language) -> Language {
        match self {
            Self::System => system,
            Self::Fixed(language) => language,
        }
    }
}

/// The system's language when the UI ships in it, else English.
///
/// Only the system's first language counts: a Mac set to Portuguese, then
/// Russian, shows English, as one set to Portuguese alone would.
#[must_use]
pub fn system() -> Language {
    sys_locale::get_locale()
        .and_then(|tag| Language::from_locale(&tag))
        .unwrap_or_default()
}

/// The language on screen.
#[must_use]
pub fn current() -> Language {
    TEST_LANGUAGE
        .get()
        .unwrap_or_else(|| Language::from_index(CURRENT.load(Ordering::Relaxed)))
}

/// Puts `language` on screen, GPUI's components' own words included.
///
/// Returns whether it changed anything, so the caller redraws only then.
/// Where the components don't ship `language`, theirs stay in English.
/// Inside an isolated test, updates only the language on the calling thread.
pub fn set(language: Language) -> bool {
    if let Some(previous) = TEST_LANGUAGE.get() {
        TEST_LANGUAGE.set(Some(language));
        return previous != language;
    }

    let changed = CURRENT.swap(language.stored(), Ordering::Relaxed) != language.stored();
    if changed {
        gpui_component::set_locale(language.component_locale().unwrap_or("en"));
    }
    changed
}

/// Restores this thread's previous language override when dropped.
#[must_use = "the test language is isolated only while the guard lives"]
#[derive(Debug)]
pub struct TestLanguage {
    previous: Option<Language>,
    thread: PhantomData<Rc<()>>,
}

impl Drop for TestLanguage {
    /// Restores the override on the thread that created the guard.
    fn drop(&mut self) {
        TEST_LANGUAGE.set(self.previous);
    }
}

/// Starts an English language scope for one test and returns its guard.
/// Within the scope, language changes affect only the calling thread.
pub fn isolate_for_test() -> TestLanguage {
    TestLanguage {
        previous: TEST_LANGUAGE.replace(Some(Language::English)),
        thread: PhantomData,
    }
}

#[cfg(test)]
mod tests {
    use super::{Choice, Language, current, set};

    #[test]
    fn a_locale_tag_names_its_language_in_any_spelling() {
        let cases = [
            ("ru-RU", Language::Russian),
            ("ru_RU.UTF-8", Language::Russian),
            ("el", Language::Greek),
            ("EL_gr", Language::Greek),
            ("en-GB", Language::English),
            ("de_CH.UTF-8@euro", Language::German),
            ("fr-CA", Language::French),
            ("es-419", Language::Spanish),
            ("it", Language::Italian),
            ("ja-JP", Language::Japanese),
            ("ko_KR", Language::Korean),
        ];
        for (tag, language) in cases {
            assert_eq!(Language::from_locale(tag), Some(language), "{tag}");
        }
    }

    #[test]
    fn chinese_goes_by_its_script_then_its_region() {
        let cases = [
            ("zh", Language::ChineseSimplified),
            ("zh-CN", Language::ChineseSimplified),
            ("zh_SG.UTF-8", Language::ChineseSimplified),
            ("zh-Hans-HK", Language::ChineseSimplified),
            ("zh-Hant", Language::ChineseTraditional),
            ("zh-Hant-CN", Language::ChineseTraditional),
            ("zh_TW.UTF-8", Language::ChineseTraditional),
            ("zh-HK", Language::ChineseTraditional),
            ("zh-MO", Language::ChineseTraditional),
        ];
        for (tag, language) in cases {
            assert_eq!(Language::from_locale(tag), Some(language), "{tag}");
        }
    }

    #[test]
    fn a_language_the_ui_does_not_ship_in_names_none() {
        for tag in ["pt-BR", "C", "POSIX", "", "uk_UA.UTF-8"] {
            assert_eq!(Language::from_locale(tag), None, "{tag}");
        }
    }

    #[test]
    fn every_language_round_trips_through_its_code() {
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(language));
            assert_eq!(Language::from_index(language.stored()), language);
        }
    }

    #[test]
    fn system_follows_the_system_and_a_fixed_choice_does_not() {
        assert_eq!(Choice::System.resolve(Language::Greek), Language::Greek);
        assert_eq!(
            Choice::Fixed(Language::Korean).resolve(Language::Greek),
            Language::Korean
        );
    }

    #[test]
    fn a_settings_value_round_trips_and_an_unknown_one_is_system() {
        for choice in Choice::all() {
            assert_eq!(Choice::from_setting(choice.setting()), choice);
        }
        assert_eq!(Choice::from_setting("pt"), Choice::System);
    }

    /// Verifies that language changes stay on the calling test thread.
    #[test]
    fn isolated_language_does_not_reach_another_thread() {
        let _language = super::isolate_for_test();
        assert!(set(Language::German));
        assert_eq!(
            std::thread::spawn(current).join().unwrap(),
            Language::English
        );
        assert_eq!(current(), Language::German);
    }

    /// Checks the change flag and current language for successive settings.
    #[test]
    fn setting_the_language_says_whether_it_changed() {
        let _language = crate::language::isolate_for_test();
        assert_eq!(current(), Language::English);
        assert!(set(Language::Japanese));
        assert!(!set(Language::Japanese));
        assert_eq!(current(), Language::Japanese);
        assert!(set(Language::English));
    }
}
