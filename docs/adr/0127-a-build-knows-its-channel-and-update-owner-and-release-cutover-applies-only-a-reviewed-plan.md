# A build knows its channel and update owner, and Release cutover applies only a reviewed plan

Amended by [ADR 0295](0295-ensemblr-0-2-support-ends.md): the Release cutover is gone.

Amended by ADR 0218.

> Amended by ADR 0181: Canary is gone, so Ensemblr ships only Release and Dev stays local, and both apps release under one `v<version>` tag instead of `ensemblr-v` and `concierge-v`.

Ensemblr needs stable, canary and developer builds on the same Machine without sharing state, sockets, desktop identity or services. Packaged builds also need to leave updates to the package manager that installed them. Release must adopt Ensemblr 0.2 projects and workspaces without trusting its private database or applying a plan that changed after review.

## Decision

**Product identity is fixed at compile time.** A `Product` is a `Channel` and an `UpdatePolicy`. `ENSEMBLR_BUILD_CHANNEL` accepts `release`, `canary` or `dev`; `ENSEMBLR_BUILD_PACKAGE_MANAGER` accepts `nix` or `homebrew`. Unknown values fail compilation. When both variables are absent, the build is Dev and developer-owned. Runtime variables, the executable's location and AppImage paths never decide identity or update ownership.

**Each channel owns a complete namespace.** Release uses `dev.soldunov.ensemblr`, `~/Ensemblr`, the XDG name `ensemblr`, the `ENSEMBLR_` prefix and the service/keyring name `ensemblr`. Canary adds `-canary`, `-canary`, `_CANARY_` and `-canary` respectively. Dev keeps today's `dev.soldunov.ensemblr-next`, `~/Ensemblr-next`, `ensemblr-next`, `ENSEMBLR_NEXT_` and `ensemblr-next` names. A channel reads only its exact variables and refuses paths owned by either other channel or Concierge. The daemon still removes every inherited `ENSEMBLR_*` variable from child processes before adding the Workspace variables they need.

**Package managers own packaged updates.** Nix and Homebrew builds report `ManagedExternally` with their package manager and do not offer a self-update path. Developer builds report `Developer`. There is no runtime environment override for this policy.

On Linux, Release stores its database and cutover records in `$XDG_DATA_HOME/dev.ensemblr.app` (default `~/.local/share/dev.ensemblr.app`).

**Only Release can cut over Ensemblr 0.2.** A dry run derives a serializable plan from `config.json`, the filesystem, Git's branch, HEAD and common-directory facts, and the Harnesses' own Session records. It never reads the legacy SQLite database. Paths that cannot be represented safely, including non-UTF-8 paths, become typed skips rather than lossy names. Board position, pins, chat-tab layout and UI preferences are listed as not migrated.

**Apply is bound to the reviewed facts.** The plan is sorted into a canonical order and hashed with SHA-256 under a cutover-specific domain separator. Apply rescans the source and compares the fresh fingerprint with the one the user reviewed. A mismatch returns `stale_plan` and writes nothing. Repeating an applied plan is safe and reports no new adoptions.

**Both apps share one local release shape while their artifacts stay separate.** Ensemblr tags use `ensemblr-v<version>` and Concierge tags use `concierge-v<version>`. Builds and publication continue to run on the developer's Linux and Mac machines rather than GitHub. Phase 17 proves Ensemblr's Nix package. AppImage packaging and its writable-file updater remain deferred to TSC-333 until Nix QA is complete.

## Considered options

- **Infer the channel from the executable path or runtime environment.** Moving a binary or inheriting a variable could silently redirect state or change who owns updates.
- **Share Release paths with Dev until cutover.** Side-by-side QA could write into the user's legacy installation.
- **Read Ensemblr 0.2's SQLite database.** Its undocumented schema is not a stable migration contract; the config, filesystem, Git and Harness records are sufficient and inspectable.
- **Apply the last dry-run output without rescanning.** Repositories and worktrees can change between review and confirmation.
- **Ship AppImage in the first Nix QA build.** That would add another ownership and update path before the packaged Release has been exercised.

## Consequences

- Nix and Homebrew must set both supported build variables when compiling a packaged channel.
- Release, Canary and Dev can run side by side without sharing state or sockets.
- The protocol carries `Product` in daemon status and uses version 8 for the cutover wire types.
- Cutover can leave a source item behind, but it must name a stable reason and never invent a lossy path.
- A release process must keep each app's namespaced tag, artifacts and signoffs together.
