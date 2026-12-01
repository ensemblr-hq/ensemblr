# Phase 4: Ensemblr daemon: Projects, Workspaces and settings.toml

- Linear: [TSC-316](https://linear.app/theswisscheese/issue/TSC-316)
- Milestone: M2 Daemon core
- Depends on: [phase 3](phase-03-shared-event-log.md)
- ADRs: 0105, 0106, 0107, 0108, 0113, 0115; Concierge 0003, 0012
- Crates: new `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-cli` under `apps/ensemblr/crates/`

## Goal

A headless Ensemblr daemon that owns Projects and Workspaces (ADR 0105), and an `ensemblr` CLI to drive it. It reads today's `config.json` and `.ensemblr/settings.toml` as they are (ADR 0107), and it keeps all its state in its own places (ADR 0106).

## Work

1. Read for behaviour only, never the old source (ADR 0103), in `/home/psoldunov/Ensemblr/repos/ensemblr/apps/desktop/docs/`:
   - `guide/04-concepts.md`, `guide/05-workspaces.md` and `guide/12-repository-settings.md`;
   - ADRs 0010, 0015, 0027, 0030, 0034, 0041, 0043, 0050 and 0070.

   Copy `apps/desktop/schemas/config.schema.json` and `settings.schema.json` into `apps/ensemblr/schemas/`. They're contracts, and copying them is allowed.
2. `ensemblr-core`, the domain:
   - `Project`, `Workspace`, `BaseBranch`, the branch a workspace owns and whether it cut or adopted it, `BoardColumn` (Backlog, In progress, In review, Done, Canceled), pin.
   - The rules of Ensemblr 0.2 ADR 0043. `baseBranch` is only the merge target. A branch checked out in another worktree is refused. A workspace never deletes or renames a branch it didn't cut.
   - Unit tests for each rule.
   - Use the terms in `apps/ensemblr/GLOSSARY.md`.
3. `ensemblr-protocol` and `ensemblr-client`: length-prefixed JSON over a Unix socket, the way Concierge does it (Concierge ADR 0012). Requests, responses and subscriptions. A subscription is either one workspace's detail or the summaries of all of them, because ADR 0108 needs a client to pay only for what it shows. Errors carry codes, never English sentences (ADR 0115).
4. `ensemblr-daemon`, on tokio, one instance per user. It starts when the CLI or the app finds no socket, the way Concierge's does.
5. Paths, per ADR 0106, all from one function:
   - root `~/Ensemblr-next/{repos,workspaces,archived-contexts}`;
   - config `$XDG_CONFIG_HOME/ensemblr-next/config.json`;
   - data and store under `$XDG_DATA_HOME/ensemblr-next/`;
   - socket under `$XDG_RUNTIME_DIR/ensemblr-next/`.

   One variable, `ENSEMBLR_NEXT_DIRS`, moves all of them under a single directory for tests and `just bench`. A unit test asserts that no default resolves under `~/Ensemblr` or `~/.config/ensemblr`.
6. `config.json`:
   - Read it against the copied schema. A bad value falls back to its default one field at a time, and an unknown key is kept.
   - A file that doesn't parse is never overwritten.
   - Writes are atomic, and an edit from outside is picked up.
   - Model only the fields this phase uses; the rest pass through untouched.
7. `.ensemblr/settings.toml`, read from the active worktree:
   - per-key diagnostics as codes;
   - personal overrides kept local;
   - a writer for `[scripts]` and `[infisical]` only, which keeps the `#:schema` line and the other keys, and refuses to write over a file that doesn't parse.

   Fixtures: `/home/psoldunov/Ensemblr/repos/ensemblr/.ensemblr/settings.toml`, this repo's own `.ensemblr/settings.toml`, plus files with unknown keys, bad values and a missing `[scripts]`.
8. Projects:
   - open a local clone in place, or clone with `gh repo clone` into `repos/`;
   - list them;
   - remove one from Ensemblr without deleting files.
9. Workspaces, built from the guide's behaviour:
   - **Create** from a branch, a pull request (`gh pr view --json headRefName,baseRefName`) or an issue (title and link stored). Adopt or cut. Refresh the base first with a fetch and a fast-forward, best effort so creating works offline. The worktree goes under `workspaces/<project>/<name>`.
   - **Copy files** in this order: `.worktreeinclude`, `file_include_globs`, personal patterns, `.env*`.
   - **Setup script:** run it, and skip it while the fingerprint of its command and lockfiles is unchanged (0.2 ADR 0034). Output goes to a log for now; phase 9 shows it in a terminal.
   - **Naming:** the first prompt gives the Workspace its provisional name (ADR 0152). Under ADR 0226, the formatter uses full pull request titles (W11), the last segment of branches, new placeholders, and trimmed slug-style creation names. A typed rename stays as entered. On startup the daemon repairs eligible legacy names and preserves user-named records and existing placeholders. A rename can move only a branch the Workspace cut.
   - **Archive:** keep `.context/` in `archived-contexts/`, write `refs/ensemblr/archived/<id>`, remove the worktree, and report the bytes reclaimed. Then restore, and delete (destructive, so the CLI needs `--yes`).
10. Git: reads (status, branches, ahead and behind, change stats) through `gix`; writes (`worktree add` and `remove`, `branch`, `fetch`, `update-ref`) through the `git` CLI. Change stats are computed incrementally, after a watcher event, never by polling.
11. File watching, per ADR 0108:
    - directories only, debounced;
    - nothing from `.git/` except `HEAD` and `refs/`;
    - gitignored trees such as `node_modules/` and `target/` skipped;
    - one watcher per open workspace, dropped when it closes.
12. Events, per ADR 0113's rule:
    - Project and Workspace records, the board column, pins and names go into the shared log, as `ensemblr/project` and `ensemblr/workspace` subjects;
    - paths on this Machine, fingerprints and watcher state stay in local tables.
13. `ensemblr-cli`, styled like `concierge`'s CLI: `ensemblr project add|list|remove`, `ensemblr workspace create|list|archive|restore|delete|rename`, `ensemblr daemon start|stop|logs`, with `--json` on every listing. Add `just ensemblr *args`, `just ensemblr-daemon-start` and `just ensemblr-daemon-stop`.
14. Integration tests in temp git repos with a fake `gh` on `PATH`:
    - create, adopt, and the refused double checkout;
    - archive and restore keeping `.context/` and the ref;
    - the fingerprint skip;
    - every settings fixture.

## Done when

- `nix develop -c just check` is green for both apps, the boundary check included, and Concierge behaves as before.
- The CLI can open this repo as a Project in a temp root, create, rename, archive, restore and delete a Workspace, and the git state matches each step.
- Both real `settings.toml` files load with no error diagnostics. A rewrite of `[scripts]` keeps every other byte.
- The path test proves nothing defaults to `~/Ensemblr` or `~/.config/ensemblr`, and no test touched them.
- `nix develop -c just mac-check` is green, or the Mac being unreachable is logged in `docs/plan/ensemblr/ASSUMPTIONS.md`.
- TSC-316 is In Review, with a comment listing the CLI commands and any assumption logged.
