# Phase 2: Shared crates: ensemblr-base and the renames

- Linear: [TSC-314](https://linear.app/theswisscheese/issue/TSC-314)
- Milestone: M1 Shared core
- Depends on: [phase 1](phase-01-monorepo-layout.md)
- ADRs: 0102, 0103, 0104
- Crates: new `ensemblr-base`, `ensemblr-ui`; `ensemblr-harness`, `ensemblr-claude`, `ensemblr-codex`, `ensemblr-pi`, `ensemblr-sandbox`, `ensemblr-dictation` (moved); `concierge-core`, `concierge-app` and every Concierge crate that imports them

## Goal

The crates both apps need sit under `crates/` with `ensemblr-` names and the Apache-2.0 license. Concierge builds against them and behaves exactly as it did, down to the pixel.

## Work

1. Snapshot first. Run `nix develop -c just ui-snapshots` and keep `target/ui-snapshots/` in a temp directory outside the repo, for step 8.
2. Find what the moving crates take from `concierge-core`:

   ```
   grep -rhoE 'concierge_core::[A-Za-z_:{}, ]+' apps/concierge/crates/concierge-{harness,claude,codex,pi,sandbox,dictation}/src
   ```

   Today that's `SessionId`, `Model`, `ThinkingLevel`, `ConnectorSetting`, `Harness`, `AccessLevel`, `Grant`, `Grants`, `HostPattern` and `InvalidHostPattern`, `Instructions::FILE_NAME` and `CODEX_APP_PREFIX`. Add `MachineId`, `AccountId` and `EmailAddress` as well, because phase 3's log and sync need them.
3. Create `crates/ensemblr-base`, license `Apache-2.0`. Move exactly those types, their tests and the error types they return. In `concierge-core`, re-export them (`pub use ensemblr_base::{…}`), so the rest of Concierge doesn't change. Leave out Tasks, Projects, Automations, Folders, Outputs and the rest of Concierge's domain.
4. Move six crates with `git mv`:

   | From `apps/concierge/crates/` | To `crates/` |
   | --- | --- |
   | `concierge-harness` | `ensemblr-harness` |
   | `concierge-claude` | `ensemblr-claude` |
   | `concierge-codex` | `ensemblr-codex` |
   | `concierge-pi` | `ensemblr-pi` |
   | `concierge-sandbox` | `ensemblr-sandbox` |
   | `concierge-dictation` | `ensemblr-dictation` |

   Then:
   - Rename each package and its library (`concierge_harness` becomes `ensemblr_harness`).
   - Make each one depend on `ensemblr-base` instead of `concierge-core`.
   - Update every `use` in Concierge's crates and the `[workspace.dependencies]` entries.
   - Set `license = "Apache-2.0"` on each.
   - Do the move and the rename in separate commits, so `git log --follow` keeps working.
5. Change crate and module names only. Every binary name (`[[bin]] name`), `CONCIERGE_*` environment variable, log target (such as `concierge::latency`), socket path, on-disk path and `sandbox.json` key stays exactly as it is. The Nix package, the AppImage and the daemon find the sandbox's init and proxy binaries by name, so they keep working untouched.
6. Create `crates/ensemblr-ui` from the generic parts of `apps/concierge/crates/concierge-app/src/ui/`:
   - the theme (`theme.rs` and `theme.json`), the generic pieces in `parts.rs`, `window_frame`, `markdown`, and the assets that aren't Concierge's own (fonts and generic icons);
   - the offscreen snapshot helper from `ui/snapshots.rs`, so both apps render snapshots the same way.

   Views that know about Tasks, Projects, Grants or the Quick panel stay in `concierge-app`. Concierge imports the moved pieces from `ensemblr-ui`. Keep the visual output byte-for-byte the same: no restyling in this phase. The theme stays a value type that the app hands to its views, so Ensemblr can choose its own tokens later (ADR 0116).
7. Update `AGENTS.md`'s crate tables, `scripts/check-crate-boundaries.sh` fixtures if a path changed, and `nix/devshell.nix` or packaging only where a crate path appears.
8. Compare snapshots. Render `just ui-snapshots` again and compare it with step 1's copy, pixel by pixel. Any difference means something visual changed: fix it, don't accept it.
9. Run the sandbox escape tests with `CONCIERGE_REQUIRE_SANDBOX=1` (as `just signoff` does), so a move that broke the sandbox can't hide behind a skip.
10. Run `nix develop -c just mac-check`. The sandbox (Seatbelt) and dictation crates have macOS code, so their move has to be checked there.

## Done when

- `nix develop -c just check` is green, the boundary check included. `cargo metadata` shows no crate under `crates/` depending on a `concierge-*` crate.
- The sandbox escape tests pass with `CONCIERGE_REQUIRE_SANDBOX=1`.
- `just ui-snapshots` before and after are identical pixel for pixel, light and dark.
- `nix develop -c just package` builds, and the packaged binaries keep the names they had.
- `nix develop -c just mac-check` is green, or the Mac being unreachable is logged in `docs/plan/ensemblr/ASSUMPTIONS.md` and the Linear comment.
- `concierge-core` exports the same public names as before (checked with a small compile test that imports each one through `concierge_core`).
- Tests used temp dirs only. Nothing touched `~/Ensemblr`, `~/.config/ensemblr` or Concierge's state (ADR 0106).
- TSC-314 is In Review, with a comment listing what moved into `ensemblr-base` and `ensemblr-ui`, and any assumption logged.
