# Packs

A pack is a stack definition in `packs/<id>/`. `build` uses it to scaffold a new app and `adopt` uses it to adopt an existing repository. After that, the repository's own `AGENTS.md`, `verify.md` and settings decide its gates, visual matrix and scripts. Agents still get the pack's `PACK.md` and job files by path. Agents read `pack.toml` as data; no program validates it.

## Files

| Path | What it is |
| --- | --- |
| `pack.toml` | the keys below |
| `PACK.md` | the stack guide agents get by path: at most 150 lines |
| `files/` | copied onto a fresh scaffold. An existing file is overwritten only when `scaffold.replace` lists it |
| `jobs/<job>.md` | optional stack rules added to that job's brief (`skills/build/jobs/`). It changes no step or completion criterion |
| `verify.md` | seed for the target's `.ensemblr-factory/verify.md` |
| `ci/github-setup.yml`, `ci/gitlab-setup.yml` | optional setup for the app's own CI: GitHub steps that follow `actions/checkout`, and the GitLab `default:` keys |

## `pack.toml`

| Key | Meaning |
| --- | --- |
| `id` | the folder name: lowercase, digits and hyphens |
| `name`, `description` | what a user picks the pack by |
| `item_kinds` | the kinds a plan item may have. Every pack also accepts `contract`, for an item that may change `AGENTS.md` or `CLAUDE.md` |
| `ui_kinds` | the item kinds that are UI. Each one is also in `item_kinds` |
| `audit` | what the auditor checks. A job file or `PACK.md` says how to run each check |
| `[scaffold]` | `empty_repo_only`, `steps` (commands run in order, with `<app-slug>` filled in and every version pinned) and `replace`. Leave the table out when the pack scaffolds nothing |
| `[[gates]]` | `name`, `kind` (`format`, `lint`, `typecheck`, `test`, `build` or `e2e`), `command` and `where`: `["local"]`, `["ci"]` or both. The command checks and changes no file |
| `[verify]` | `method` (`browser`, `desktop-app`, `tests` or `auto`), `run_script` and `url` |
| `[visual]` | `paths` (a change under one is a UI change), `widths`, `states` and `themes` |
| `[ensemblr]` | `setup`, `file_include_globs` and `[ensemblr.run.<name>]`, merged into `.ensemblr/settings.toml`. A run command binds `${ENSEMBLR_PORT:-<framework default>}` |

## Add a pack

1. Copy the closest pack to `packs/<id>/` and set `id` to the folder name.
2. Fill in the keys. Only a pack that reads its gates from the repository, as `generic` does, may leave `gates` empty.
3. Write `PACK.md` and `verify.md`. Checklist ids in `verify.md` start at `V10`; `V1` to `V9` belong to the core.
4. Name no skill the pack cannot work without.
5. List the new files in `ensemblr-control/src/factory.rs`, and add the pack to the pack rules of `skills/build/references/preflight.md` and `skills/adopt/SKILL.md`.
