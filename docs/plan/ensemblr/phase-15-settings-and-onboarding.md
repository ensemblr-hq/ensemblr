# Phase 15: Settings, onboarding and the command palette

- Linear: [TSC-327](https://linear.app/theswisscheese/issue/TSC-327)
- Milestone: M5 Integrations and settings
- Depends on: [phase 7](phase-07-app-shell-and-board.md)
- ADRs: 0106, 0107, 0108, 0110, 0115, 0116
- Ensemblr 0.2 ADRs, read for behaviour only: 0009, 0010, 0014, 0017, 0028, 0029, 0030, 0041, 0070
- Crates: `ensemblr-core` (the config model), `ensemblr-daemon`, `ensemblr-protocol`, `ensemblr-app`, `ensemblr-ui`

Read for behaviour, in `~/Ensemblr/repos/ensemblr/apps/desktop/docs/`:

- `guide/02-requirements.md`, `03-first-run.md`, `11-app-settings.md`, `12-repository-settings.md` and `13-keyboard-shortcuts.md`
- the settings section of `ux-conventions.md`
- the schemas in `apps/desktop/schemas/`

Design the screens fresh (ADR 0116).

## Goal

Every setting is reachable and honest about where its value comes from. A new user goes from first launch to a running agent without reading docs. Every command can be reached from the keyboard, from the command palette, and from the macOS menu bar.

## Work

- **Settings, as a full-window view** (⌘,).
  - Layout: one narrow centered column of rows you edit in place. User panes come above Repo panes.
  - User panes: General, Models, Providers, Environment, Git, Appearance, Integrations, Diagnostics, Shortcuts, Experimental, About.
  - Repo panes: Environment, Secrets, Git, Scripts, Settings file, Actions, Security.
  - Repo → Misc is unclear in 0.2's docs, so leave it out and note it in ASSUMPTIONS.md.
- **Config semantics** (Ensemblr 0.2 ADRs 0009, 0029; ADR 0107).
  - `config.json` with its JSON Schema is the source of truth. The managed layer is locked, and every value carries a source badge.
  - The daemon watches the file, debounced, and reloads it live. A field with a bad value falls back to its default on its own, with a diagnostic for that field.
  - A file that doesn't parse is never overwritten. Every write is atomic.
- **Repo settings writes** (Ensemblr 0.2 ADRs 0041, 0070).
  - The app writes only `[scripts]` and `[infisical]`.
  - It writes them onto a live workspace branch the user names, never the root checkout, with a three-way merge for edits that got stranded.
  - The `#:schema` line is kept, and every key gets its own diagnostic.
- **Setup checks** (Ensemblr 0.2 ADR 0014, changed by ADR 0110).
  - The checks cover git, `gh auth`, each Harness's readiness (Claude Code, Codex, Pi), the root directory, the store and the keyring.
  - Each check offers a fix to copy or to open. The app never runs a fix itself.
  - Every check can be retried, and a warning counts as passing.
  - "Ready" means at least one Harness is ready.
- **First-run wizard.**
  - Steps: Welcome, Harness, GitHub, Linear, Ready. Each step can be done later, and the whole wizard can be skipped and run again.
  - The Welcome step offers **Open GitHub project**, **Open project** (a local checkout, used where it is) and **Quick start** (a new private repo, with an owner picker that covers organizations).
  - Completing the wizard is stored in the config.
- **Root directory** (ADR 0106; Ensemblr 0.2 ADRs 0010, 0017).
  - The root is `~/Ensemblr-next` until cutover.
  - The user can change it, after confirming. Changing it reindexes and never deletes anything on its own.
- **Commands and shortcuts.**
  - One command table drives the macOS menu bar, the command palette (⌘K), the shortcut reference (⌘/) and the key bindings.
  - The starting set is the one in guide 13, with Ctrl and Alt shown on Linux.
  - Inside pickers, bare digits choose an item, and ⎋ closes the nearest layer first.
  - Shortcuts aren't rebindable in v1.
  - The palette also searches Projects, Workspaces, chats and files, all through the daemon's index.
- **Open in…** (Ensemblr 0.2 ADR 0028).
  - On Linux, find installed editors, terminals and file managers from their `.desktop` files and show their real icons.
  - ⌘O opens the primary target, keys 1 to 9 pick one, and **Copy path** is in the same menu.
  - macOS detection comes in phase 18.
- **About (QA follow-up, ADR 0166).** The About command opens Settings → About in place of the dialog. The pane uses Concierge’s composition with Ensemblr’s version/build/install facts, creator, app id, Apache-2.0 license, software credits and Copy version info. It works offline and without valid config. Every screen’s shared title band shows the e.
- **Diagnostics.**
  - The sidebar footer shows the daemon's health, Harness readiness and sync status.
  - The diagnostics bundle goes through phase 14's redactor before it's written.
- **Appearance.** Light, dark or follow the system, plus the accessible colour options for protanopia, deuteranopia and tritanopia, and the terminal font and size.
- **Strings.** Everything user-facing the daemon sends is a code with arguments (ADR 0115). The app turns those codes into English text in one place.
- **Benchmark.**
  - Opening Settings takes under 100 ms.
  - With 10,000 files indexed, palette results update within 16 ms per keystroke at p99.

## Done when

- **Config behaviour.** Tests cover field-level fallback, the managed layer, live reload, refusing to overwrite a file that doesn't parse, and the three-way merge for repo settings. The fixtures are real `.ensemblr/settings.toml` files from the ensemblr and concierge repos.
- **Setup checks.** On a machine with only Codex installed, the checks report the app as ready.
- **Wizard.** It completes against fakes in a test.
- **Command table.** Every command in the table shows up in the palette and in the menu bar model. A test fails if a command lacks a menu item, or if an item has no handler.
- **Shared gates.**
  - `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
  - `just bench` is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-15.md`.
- **UI checks.**
  - Every pane, every wizard step, the palette and the shortcut reference went through the `design-taste-frontend` skill, and its findings are fixed.
  - `just ui-snapshots` covers all of them at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with Linux and macOS chrome.
- **Isolation.** Tests run in temp dirs. Nothing touches `~/Ensemblr`, `~/.config/ensemblr` or Concierge's state.
- **Linear issue.** TSC-327 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
