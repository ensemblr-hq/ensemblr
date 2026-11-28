# Phase 24: the UI in eleven languages

- Linear: [TSC-414](https://linear.app/theswisscheese/issue/TSC-414)
- Milestone: M5 Integrations and settings
- Depends on: [phase 15](phase-15-settings-and-onboarding.md) and [phase 18](phase-18-macos.md)
- ADRs: 0212, with 0103, 0107, 0115 and 0119
- Crates: `ensemblr-lang` (new), `ensemblr-ui`, `ensemblr-core`, `ensemblr-app`, `concierge-app`

## Goal

Both apps ship their UI in English, German, Spanish, French, Italian, Russian, Greek, Japanese, Korean and Chinese (simplified and traditional). The language follows the system's first language when the UI ships in it, and English otherwise, and Settings can pin one. Agents answer in whatever language the user writes in; the UI's language never reaches them.

## Decisions

Taken with the user on 2026-11-28; ADR 0212 records them.

1. The default is System: the system's first preferred language when it is one of the eleven, else English. Only the first language counts.
2. A change shows at once, in every window, the menu bar and the tray.
3. No language directive reaches an agent. Prompts the app writes for the user (a button that asks an agent to fix the checks) stay in English.
4. Fluent catalogues, one set per crate, with each language's plural rules. Inline Rust strings were built first and dropped once the list grew past three languages.
5. On Linux the UI font is the desktop's own, with Inter bundled behind it; Geist goes, since it has no Greek. macOS keeps the system font.
6. Russian and Greek first, then the other eight, all in this phase.

## Scope

- `ensemblr-lang`: `Language`, `Choice`, `system()`, `current()` and `set()`, `Catalogue`, `Msg`, `Arg`, the `catalogue!` macro, `check::catalogue` and the `check_catalogue` example that runs it without building an app.
- Ensemblr: `app.general.language` leaves `INERT`, becomes app-only, offers System and the eleven languages by their own names, and applies live through `state::language`. Every module of `strings` names messages of `locales/<code>/<module>.ftl`.
- Concierge: a Language picker in Settings > General, kept in a file of the UI's own; every word the UI draws moves to `locales/`.
- `ensemblr-ui`: its words move to `locales/<code>/ui.ftl`; the Linux UI font is the desktop's, with Inter behind it.
- Snapshots: `UI_SNAPSHOTS_LANGUAGE=<code>` renders either app's scenes in that language, into `target/ui-snapshots/ensemblr-<code>/` or `target/ui-snapshots/concierge-<code>/`; `ENSEMBLR_PACK=language` renders the minimum size and 1440x900 on the Mac, light.

Out of scope: both CLIs, logs and the diagnostics bundle (English), and right-to-left languages.

## Tests

- `ensemblr-lang`: locale tags to languages (Chinese by script, then region), choices, the language on screen, plurals in English and Russian, the fallback to English, the source scan for ids.
- Each crate's `catalogue_tests`: every language present and whole, with English's variables, no untranslated message without `# Same as English.`, and every id the code names present and used.
- The existing view, casing and source-scan tests, which run in English.

## Done when

- `just check` passes on macOS, and the catalogue tests pass for all eleven languages in all three crates.
- Every scene of both apps renders in German, Russian and Japanese without clipped or overlapping text at the minimum size and 1440x900, and the other languages' renders have been looked at.
- Each translation has had a review by a second model, and Russian's terms follow Ensemblr 0.2's glossary.
