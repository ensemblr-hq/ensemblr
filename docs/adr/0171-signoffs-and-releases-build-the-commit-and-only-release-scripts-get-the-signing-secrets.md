# Signoffs and releases build the commit, and only the release scripts get the signing secrets

Amended by ADR 0221: the signing secrets also live in the GitHub environment `release`, copied from Infisical, and the `release` and `release-check` run scripts no longer run under `infisical run`.

The rule that `.ensemblr/settings.toml` has no `[infisical]` block is superseded by ADR 0217. The rest of this decision stands.

ADR 0068 had `.ensemblr/settings.toml` link the "Apple Developer Secrets" Infisical project, and meant only `release` and `release-check` to use it. Ensemblr's `[infisical]` block can't be scoped to one script, though: it puts `APPLE_CERT_P12`, `APPLE_CERT_PASSWORD` and `APPLE_API_KEY` in the environment of every run script and terminal in the Workspace. `just check` runs the build scripts and proc macros of about 1,100 third-party crates, so one compromised crate could read the Developer ID certificate and its password.

The same audit found that a release or a signoff could vouch for code it never built. `just mac-check`, `just mac-signoff` and `just release` all rsynced into one folder on the Mac, `/tmp/concierge`, shared by every worktree, so a `mac-check` from another worktree could swap the sources under a DMG being built. On Linux, `just signoff` and the AppImage built from the live worktree, which an agent could edit after the clean-tree check passed.

## Decision

The Apple secrets reach only the two commands that need them. `.ensemblr/settings.toml` has no `[infisical]` block. Its `release` and `release-check` run scripts are `infisical run --projectId a79a0de4-2054-4c44-8814-742f5ae80894 --env dev --domain https://infisical.theswisscheese.com -- nix develop -c just <recipe>`, which needs the `infisical` CLI logged in on the Linux machine. Outside Ensemblr, run the recipes under that same command.

Signoffs and releases build the commit, not a checkout:

- `just signoff` runs `just check` in a detached `git worktree` of HEAD (`scripts/at-commit.sh`), sharing the checkout's target directory so only changed crates compile.
- `just mac-check` copies to a Mac folder per worktree, `/tmp/concierge-<worktree name>`. `just mac-signoff` copies a detached worktree of HEAD to `/tmp/concierge-signoff-<sha>`.
- `packaging/release.sh` checks the commit out into a detached worktree with its own target directory, builds the AppImage there, and copies it to `/tmp/concierge-release-<sha>` on the Mac. A shared target directory could hand `bundle.sh` another build's binaries. Git can't read the worktree inside the AppImage container, so the release passes the commit and date to the build by name.

The Sync server's image workflow also refuses a commit without a passing `just check (Linux)` status, as the app's release does.

## Considered options

- Keep the `[infisical]` block and trust the crates. One dependency compromise away from someone signing malware as the developer.
- Have `packaging/release.sh` fetch the secrets itself. It would need its own Infisical credentials and config, where `infisical run` already uses the logged-in CLI.
- Lock the shared Mac folder instead of splitting it. A lock still lets a worktree's edits reach a build made after the clean-tree check.

## Consequences

- Terminals and the other run scripts have no Apple secrets. `just notarize` or a hand-run `just bundle` with a Developer ID needs `infisical run` too.
- Each release builds the AppImage and the DMG from scratch, since their worktree and Mac folder are new. Signoffs reuse the checkout's target directory.
- A release or `mac-signoff` removes its per-commit Mac folder when it ends, pass or fail, since each holds a full checkout and target directory. The per-worktree `mac-check` folders stay, so the next check builds incrementally.
