# Ensemblr keeps credentials in the OS keyring, and a Machine's accounts never sync

Phase 14 adds the first credentials Ensemblr holds: Linear's OAuth tokens, the client secrets of Infisical Machine Identities, and the Secret rows a user sets for terminals and scripts. Ensemblr 0.2 kept its credentials with Electron's `safeStorage`, which on a Linux desktop with no keyring falls back to obfuscation without saying so.

## Decision

**One store, in a shared crate.** `ensemblr-secrets` (Apache-2.0, in `crates/`) stores and fetches secrets by key, and does nothing else. On Linux it talks to the Secret Service over D-Bus through `oo7`, which GPUI already pulls in, so no crate and no native library is added. macOS gets the Keychain in phase 18; until then opening the store there reports that no keyring answers. The daemon opens the store once and decides which secrets exist.

**No keyring means no storing, until the user accepts less.** When no keyring answers, the daemon refuses every write with `keyring_unavailable`. The user can accept a weaker file store: oo7's encrypted file format, with its random key in a file beside it, both readable only by the user. The Integrations pane says plainly that anyone who can read the user's files can read these secrets. The choice is remembered on that Machine.

**Secrets stay out of everything else.** No local table has a column for a token or a value. Config files, events, logs, errors and `Debug` output never carry one. A value goes from the app to the daemon once and is never sent back.

**Accounts belong to a Machine.** A Linear account (one per organization) and an Infisical account (one Machine Identity) live in the Machine's local tables and keyring, and never sync (ADR 0113). What does sync names the service's own entity. A Workspace's linked Linear issue records the organization's id, and each Machine finds its own account for it. A committed `[infisical]` block names the project and its instance; each Machine chooses which of its Machine Identities reads it, and the block's `site_url` is only compared with theirs, never sent a request.

## Considered options

- **The `keyring` crate.** Its Linux backend needs libdbus, a new native dependency for the AppImage.
- **Hand-written D-Bus calls.** They would reimplement the Secret Service's session encryption, which oo7 already has.
- **0.2's silent fallback.** It makes a Linux desktop with no keyring look safe when it isn't.
- **Account ids in synced records, as 0.2 had them.** A local account's id means nothing on another Machine.

## Consequences

- oo7's features are pinned in the workspace to GPUI's (`async-std`, `native_crypto`). Its default `tokio` feature can't be on with `async-std`, and features unify, so turning it on anywhere breaks every build.
- A Machine that sees a merge but has no account for the issue's organization can't move the issue. It says so with a notice, and the user moves it.
- A daemon under a systemd user unit with no session bus finds no Secret Service. Tests and the bench use the in-memory store, and only the live recipe touches a real keyring.

Update (ADR 0175): a Workspace's `[infisical]` link, and its detected `.infisical.json`, are read from its Project's checkout, never from its worktree.

Update (ADR 0191): accounts still never sync, but the user can copy a Linear, Infisical or `gh` sign-in from one Environment to another. Harness credentials never move.

Update (ADR 0259): inside a Fleet, Linear, Kaneo and Infisical accounts and the Secret rows of the app and of Projects are now shared with every member. The rest of this ADR stands: values stay in each Machine's keyring, and no table holds one.
