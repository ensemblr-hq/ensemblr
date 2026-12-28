# Ensemblr 0.2's files on disk keep working

Amended by [ADR 0292](0292-ensemblr-0-2-support-ends.md): the files still work, the cutover and the `electron-config.json` copy are gone.

Partly superseded by ADR 0142. `config.json` no longer has `app.dictation.baseUrl`, `app.dictation.model` or `app.dictation.language`: a file with them loads without a diagnostic and keeps them, and nothing reads them. `app.dictation.enabled` now defaults to on. The text below is kept as the record of the earlier decision.

Ensemblr 0.2 users have files the app reads and writes, some of them committed to their repositories, where teammates read them too. `.ensemblr/settings.toml` holds run scripts, Linear teams and the Infisical link. Agent skills call the control layer's tools by name. A clean-room rebuild (ADR 0103) can redesign everything else, but if these files stop working, users lose their setup the day they switch.

## Decision

**The new Ensemblr reads and honours these as Ensemblr 0.2 defines them.** They are compatibility, not design. The app reads them; its UI and code are new.

| Contract | What holds |
| --- | --- |
| `config.json` | Same keys and meaning, validated against `config.schema.json`. A bad field falls back to its default on its own. A file that doesn't parse is never overwritten. |
| `.ensemblr/settings.toml` | Same keys and meaning, validated against `settings.schema.json`. The `#:schema` line and keys the app doesn't model survive a rewrite. A file that doesn't parse is never overwritten. |
| Writing `settings.toml` | The app writes only `[scripts]` and `[infisical]`, and only onto a workspace branch the user names, never the root clone (Ensemblr 0.2 ADR 0041, 0070) |
| `.worktreeinclude`, `.infisical.json` | Read as today |
| Root layout | `repos/`, `workspaces/<project>/`, `archived-contexts/` under the root (ADR 0106 for where the root is until cutover) |
| `.context/` | `plans/`, `attachments/`, `terminals/` and `compute-queue/` inside each worktree |
| Git refs | `refs/ensemblr/checkpoints/*` and `refs/ensemblr/archived/*` |
| Environment | The `ENSEMBLR_*` variables run scripts and terminals get, and the per-workspace port in 41000 to 41999 |
| `[prompts]` | The same keys, with the same overrides |
| Names committed in repos | The 57 run-script icon names and the code theme names |
| Control layer | Tool names `ensemblr_<op>`, their arguments and results, and the `ENSEMBLR_CONTROL_*` variables (ADR 0111) |

On Linux, both versions use the same `config.json`. Before its first change to the shared file, the release build saves a copy as `electron-config.json` in `$XDG_DATA_HOME/dev.ensemblr.app` (default `~/.local/share/dev.ensemblr.app`).

**The schemas and two real files are the tests' fixtures.** `config.schema.json` and `settings.schema.json` are copied from Ensemblr 0.2's `apps/desktop/schemas/` into Ensemblr's test fixtures, along with the `.ensemblr/settings.toml` files of the ensemblr and concierge repositories. Reading each file, and rewriting `[scripts]` without losing anything else, are tests.

**A contract changes only with a new ADR.** Adding a key is fine. Removing one, or changing what one means, needs an ADR that says how existing files are read.

## Considered options

- **New file formats for the new app.** It's a cleaner start, and every repository with a committed `settings.toml` would need a migration, and teammates on 0.2 would be left with a file their app no longer understands.
- **Import once, then switch to a new format.** That's the same migration cost, plus a second format to read for as long as anyone runs 0.2.
- **Keep the internal database too.** The database isn't a contract: nothing outside the app reads it, and ADR 0106 forbids sharing it anyway.

## Consequences

- A repository works with both apps at once during the transition, because both read the same files.
- `settings.toml` parsing needs to keep comments and unknown keys intact through a rewrite. A TOML library that keeps document structure, such as `toml_edit`, is the obvious choice.
- The icon names need icons in the new app's set. A name with no icon still has to render something sensible.
- Fields that do nothing in 0.2.5, such as `enterprise_data_privacy` and `spotlight_testing`, are read and kept and still do nothing until a phase gives them a meaning.
