# Ensemblr keeps its own root and config until cutover

Amended by [ADR 0295](0295-ensemblr-0-2-support-ends.md): nothing adopts Ensemblr 0.2's workspaces any more.

Amended by ADR 0218.

The new Ensemblr is built inside Ensemblr 0.2, which uses `~/Ensemblr` for clones and workspaces, `~/.config/ensemblr/config.json` for its settings, and its own database. The agents building the new app run in one of those workspaces. A bug in the new daemon that adopted, archived or rewrote something under `~/Ensemblr` could break the very session building it, or a workspace the user cares about. Concierge, which runs on the same machine, has its own state too.

## Decision

**Until cutover, the new Ensemblr uses places of its own.**

| What | Where |
| --- | --- |
| Root (`repos/`, `workspaces/`, `archived-contexts/`) | `~/Ensemblr-next` |
| Config (`config.json`) | `~/.config/ensemblr-next` |
| Data (log, store, sessions' working files) | `~/.local/share/ensemblr-next` |
| Daemon socket | `$XDG_RUNTIME_DIR/ensemblr-next/daemon.sock` |

On macOS the config and data go under `~/Library/Application Support/Ensemblr Next`.

**It never reads or writes `~/Ensemblr`, `~/.config/ensemblr`, Ensemblr 0.2's database, or any of Concierge's state.** A Project the user opens may be a clone that lives anywhere, including under `~/Ensemblr/repos/`, but the new app only registers it. It never adopts or archives workspaces it didn't create.

**Every place can be overridden by environment for tests, under an `ENSEMBLR_NEXT_` prefix.** `ENSEMBLR_NEXT_DIRS` moves every place under one directory. `ENSEMBLR_NEXT_ROOT`, `ENSEMBLR_NEXT_CONFIG_DIR`, `ENSEMBLR_NEXT_DATA_DIR` and `ENSEMBLR_NEXT_SOCKET` replace one place each. Every test sets them to temporary directories, and a test that would touch a default place fails instead. `just bench` does the same. The prefix becomes `ENSEMBLR_` at cutover.

**Nothing trusts an inherited `ENSEMBLR_*` variable.** Ensemblr 0.2 puts its own variables into every terminal and agent it starts: `ENSEMBLR_ROOT_PATH`, `ENSEMBLR_WORKSPACE_PATH`, `ENSEMBLR_PORT`, and `ENSEMBLR_CONTROL_URL` and `ENSEMBLR_CONTROL_TOKEN` for its live control server. The build runs inside those terminals. The new daemon, its tests and `just bench` clear every inherited `ENSEMBLR_*` variable before they start anything. The new code reads `ENSEMBLR_CONTROL_*` only in the processes it started itself and gave its own values. A test that reached Ensemblr 0.2's control server would be driving the app that runs the build.

On Linux, release builds keep their data in `$XDG_DATA_HOME/dev.ensemblr.app` (default `~/.local/share/dev.ensemblr.app`). The 0.2 AppImage installer owns the sibling `ensemblr` folder and its uninstaller removes that folder.

**Cutover happens in phase 17.** The release build switches to `~/Ensemblr` and `~/.config/ensemblr`, and adopts the workspaces Ensemblr 0.2 created there. It follows Ensemblr 0.2 ADR 0011: the two apps share files and git state, never each other's database. The new app builds its own records from the worktrees, branches and `.context/` folders it finds. Development builds keep the `-next` places after cutover, so a dev build never touches the user's real workspaces.

## Considered options

- **Share `~/Ensemblr` from the start.** The new app would see real data from day one. One wrong archive or adoption would destroy work, possibly the work that is building it.
- **Only a different root, with the same config file.** Two apps writing `config.json`, with different schemas in mind, would each break the other's settings.
- **Containers or a separate user account for development.** Safer still, but the agents would lose the user's toolchain, credentials and Harness logins they need to work.

## Consequences

- Testing with real repositories means opening them in the new app. Their clones under `~/Ensemblr/repos/` are fine to open; only Ensemblr 0.2's own workspaces stay off limits.
- The two apps can run at the same time, against the same repositories, without stepping on each other's workspaces or branches. A branch checked out in one app's worktree is refused by the other, as git refuses it.
- Phase 17 owns the migration. It has to be tested against a copy of a real `~/Ensemblr` before it ships.
- Anything that reads a place by its default path, a script or a test, is a bug. The paths come from one module in `ensemblr-core`.
