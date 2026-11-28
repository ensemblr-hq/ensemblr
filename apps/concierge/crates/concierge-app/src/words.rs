//! Every word Concierge's UI shows comes from its catalogue,
//! `locales/<language>/`, in every language the UI ships (ADR 0212). Code
//! names a message by a literal id, `<file>-<name>`, through [`msg`], [`tr`]
//! or [`tr_with`].

ensemblr_lang::catalogue!(
    languages: ["en", "de", "es", "fr", "it", "ru", "el", "ja", "ko", "zh-Hans", "zh-Hant"],
    files: [
        "access",
        "account",
        "app",
        "automations",
        "composer",
        "connectors",
        "diagnostics",
        "main-window",
        "menus",
        "projects",
        "question",
        "settings",
        "setup",
        "sharing",
        "timeline",
        "tools",
    ],
);

#[cfg(test)]
mod catalogue_tests {
    #[test]
    fn every_language_has_every_message_the_code_names() {
        let problems = ensemblr_lang::check::catalogue(
            env!("CARGO_MANIFEST_DIR"),
            super::CATALOGUE_LANGUAGES,
            super::CATALOGUE_FILES,
        );
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
