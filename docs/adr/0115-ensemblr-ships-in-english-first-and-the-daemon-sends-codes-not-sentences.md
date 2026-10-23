# Ensemblr ships in English first, and the daemon sends codes, not sentences

Ensemblr 0.2 ships in English, Russian and Greek, with every plural category filled and a glossary of fixed terms. Concierge's app has no localization. On 2026-10-23 the user deferred localization for the rebuild. Adding languages later is cheap only if no user-facing English is scattered across the daemon and the app in the meantime.

## Decision

**v1 is in English.** Russian and Greek come back in a later phase, with their own ADR for the catalogue format and the plural rules.

**The daemon sends codes, never sentences.** Anything the daemon reports that a person reads becomes a typed code in `ensemblr-protocol`, with its arguments. That covers failures, setup checks, refusals, notices and notification bodies. Each code carries an English fallback for logs and the diagnostics bundle. That fallback is never shown in the app.

**The app turns codes into text in one place.** One module in `ensemblr-app` maps every code to its English string, with one match arm per code so a new code fails to compile until it has text. Labels drawn in the app itself (buttons, menus, empty states) are written the same way: through that module, never as a literal at the call site. When languages arrive, only that module changes.

**Agents keep the language directive.** The preamble tells each agent which language to answer the user in, from the user's setting. Today that is English, or the system language when the user picks System. Code, paths and branch names stay as written.

**Text the system draws follows the same rule.** The macOS menu bar, desktop notifications and native dialogs get their strings from the same module, so a later language reaches them too.

## Considered options

- **Ship all three languages in v1.** It would hold up every UI phase on translation review while the UI is still changing.
- **English literals now, extract them later.** That extraction is what 0.2 paid for in a dedicated audit, and the daemon would keep sending English the app can't translate.
- **A translation framework from day one, with only English filled in.** Picking the catalogue format before the second language needs it is a decision made without the facts it depends on.

## Consequences

- Strings take one indirection more than a literal would. The compile-time check is worth it.
- Support bundles and logs are in English whatever the user's language, as in 0.2.
- The i18n glossary of 0.2 (`apps/desktop/docs/i18n-glossary.md`) is the starting point for the later phase. It is read for terms only (ADR 0103).
