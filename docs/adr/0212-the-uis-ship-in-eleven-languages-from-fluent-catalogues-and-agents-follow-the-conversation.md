# The UIs ship in eleven languages from Fluent catalogues, and agents follow the conversation

ADR 0115 shipped Ensemblr in English and kept Russian and Greek for a later phase. Concierge had no localization at all. On 2026-11-28 the user asked for both apps in Russian and Greek beside English, then for German, Spanish, French, Italian, Japanese, Korean and Chinese in simplified and traditional characters as well. The default follows the system, and Settings can pin a language. The user also asked that no agent be told to answer in the app's language: the conversation's language is whatever the user writes in.

## Decision

**Eleven languages, in both apps.** English, German, Spanish, French, Italian, Russian, Greek, Japanese, Korean, Chinese (simplified) and Chinese (traditional), with the codes `en`, `de`, `es`, `fr`, `it`, `ru`, `el`, `ja`, `ko`, `zh-Hans` and `zh-Hant`.

**The default is the system's first language.** The choice is System or one language. System shows the system's first preferred language when the UI ships in it, and English otherwise; a later language in the system's list doesn't count. Chinese goes by its script subtag, then by its region: `zh-TW`, `zh-HK` and `zh-MO` are traditional, any other Chinese simplified. Tests, snapshots and offline views never read the system and stay in English unless a runner says otherwise.

**Where the choice lives.** Ensemblr keeps it in `config.json` as `app.general.language`, an app-only setting that "Copy settings to…" still carries, since it is the user's preference and not the Machine's. The schema's enum grows from 0.2's four values to twelve. Concierge keeps it in a file of the UI's own, beside its layout and shortcuts, since no daemon behaviour depends on it. Either app shows a change at once: every window draws again, and the menu bar and the tray are set again.

**Fluent catalogues, one per crate.** Every word a UI draws is a message in `locales/<code>/<file>.ftl` under the crate that draws it: `ensemblr-app`, `concierge-app` and the shared `ensemblr-ui`. The new crate `ensemblr-lang` holds the languages, the one on screen, the catalogue type and the `catalogue!` macro that builds each crate's files in. Code names a message by a literal id through `msg("id")` (a `Msg` that can be a `const` and reads itself whenever it is shown), `tr("id")` or `tr_with("id", args)`. Plurals live in the files as Fluent selectors, so each language counts by CLDR's rules for it. Ensemblr's `strings` module keeps its shape from ADR 0115, one function per thing named and one match arm per code, and each arm now names a message instead of holding English.

**A test holds every catalogue whole.** Each crate's `catalogue_tests` fails when a language is missing, a file is missing or doesn't parse, a language lacks an English message or adds one, a message takes other variables than its English, a translation reads as its English without a `# Same as English.` comment, the code names an id English doesn't have or names one that takes arguments without them, or an English message isn't named anywhere. At run time a missing message falls back to English, then to its id.

**Agents get no language directive.** This replaces ADR 0115's "Agents keep the language directive". Nothing in a preamble or a prompt names a language, so an agent answers in the language the user writes in. Text the app writes for the user to send (a button that asks an agent to fix the checks, say) stays in English, as do commit messages, branch names, pull request bodies, what the app posts to Linear, logs, the diagnostics bundle and both CLIs.

**GPUI's components keep their own words** in the languages gpui-component ships (Russian, Italian, simplified and traditional Chinese) and in English for the rest; `ensemblr_lang::set` switches them with the app.

**The UI font on Linux is the desktop's.** macOS keeps the system font. On Linux the UI text is set in the desktop's own UI font (KDE's `kdeglobals` on KDE, GNOME's `font-name` on GNOME and its relatives, fontconfig's `sans-serif` behind either and alone elsewhere, chosen by `XDG_CURRENT_DESKTOP` and passed on when a family isn't installed), with Inter bundled behind it for glyphs that font lacks and for desktops that name none. Inter replaces Geist, which has no Greek; Geist came in with the Linux restyle (#13) rather than through an ADR, and ADR 0119's note that Geist and SF Pro share their metrics now holds for Inter. Japanese, Korean and Chinese on Linux use the desktop's CJK fonts, such as Noto Sans CJK, which the app doesn't bundle.

## Considered options

- **Inline strings in Rust, `Tr { en, ru, el }`.** The first build did this: the compiler held every string complete, and call sites barely changed. At eleven languages each string grows to eleven lines of Rust, and every translator edits Rust that the other agents compile at the same time.
- **rust-i18n**, which gpui-component already brings in. It has no CLDR plural rules, and a missing key shows up only at run time, as the key.
- **gettext catalogues.** Mature tooling, but plural forms come from a formula in each file's header, and the Rust bindings would need a C library on both platforms.
- **Keep the agent directive and point it at the conversation's language.** A line telling the agent to answer in the user's language is still a directive, and the user asked for none.

## Consequences

- A new word in either UI needs its message in all eleven languages before `just check` passes.
- Only Russian has a native speaker on hand (the user). The other nine are machine translations, reviewed by a second model; a user report is how a wrong word gets found.
- German and Russian run 20 to 35 percent longer than English, and Japanese, Korean and Chinese need their own line breaking and fonts. Every scene is checked in each language before a release, not only in English.
- Adding a twelfth language is a folder of `.ftl` files, one variant in `ensemblr_lang::Language`, and its code in each crate's `catalogue!` list.
- Each app's binary carries its catalogues' text in every language, a few megabytes, and parses only the language on screen and English.
