# Phase 1: Monorepo layout and the crate guardrail

- Linear: [TSC-313](https://linear.app/theswisscheese/issue/TSC-313)
- Milestone: M1 Shared core
- Depends on: nothing
- ADRs: 0102, 0103
- Crates: every `concierge-*` crate (moved, not changed)

## Goal

The concierge repo becomes the one Cargo workspace for both apps, as ADR 0102 lays out. Concierge's crates move under `apps/concierge/crates/`, the shared and Ensemblr crates get their places, and a check keeps the public crates from ever depending on a private one. Nothing Concierge does changes.

## Work

1. Record the starting point before moving anything: run `nix develop -c just check` and `nix develop -c just ui-snapshots`, and copy `target/ui-snapshots/` to a temp directory outside the repo. Both are compared again at the end.
2. Move every crate with `git mv crates/concierge-<name> apps/concierge/crates/concierge-<name>`, all 17 of them, so history follows each file. Don't edit code in the same commit as the move.
3. Root `Cargo.toml`: set `members = ["crates/*", "apps/ensemblr/crates/*", "apps/concierge/crates/*"]` and point every `[workspace.dependencies]` path at the new place. If Cargo refuses a member glob that matches no directory yet, leave that glob out until phase 2 or 4 adds its first crate. Don't add placeholder crates.
4. Update every live file that names a crate directory. Find them with `grep -rlE 'crates/concierge' --exclude-dir=target --exclude-dir=.git .`. Today that's:
   - `.cargo/config.toml`, `justfile`, `Cargo.toml`;
   - `nix/concierge.nix`, `nix/concierge-server.nix`, `nix/home-manager.nix`, `nix/nixos-module.nix`, `nix/nixos-test.nix`;
   - `packaging/macos/bundle.sh`, `packaging/server/version.sh`, `packaging/server/README.md`, and whatever under `packaging/linux/` matched;
   - `.github/workflows/server-release.yml`, `docs/gpui.md`, `AGENTS.md`.

   Check `rust-doctor.toml`, `deny.toml`, `clippy.toml` and `packaging/appimage/` by hand too. ADRs 0001 to 0096 and the phase files in `docs/plan/` stay as written: they record the paths of their day.
5. Licenses, per ADR 0102:
   - every crate under `apps/concierge/crates/` gets `license = "LicenseRef-Proprietary"`;
   - every crate under `crates/` and `apps/ensemblr/crates/` will get `license = "Apache-2.0"`;
   - add `LICENSE-APACHE` (the Apache-2.0 text) at the root for those.

   `cargo deny check` must still pass. Workspace crates are `publish = false`, so set `[licenses.private] ignore = true` in `deny.toml` if it isn't set already.
6. The guardrail, `scripts/check-crate-boundaries.sh`, reads `cargo metadata --format-version 1 --no-deps` (or the file named by `CRATE_BOUNDARIES_METADATA`, for tests). It fails when:
   - a package under `crates/` or `apps/ensemblr/` depends on any `concierge-*` package, normal, dev or build;
   - a package under `crates/` depends on any `ensemblr-*` package from `apps/ensemblr/`;
   - a package's `license` doesn't match its side.

   It prints each offending edge. Add jq to `nix/devshell.nix` if the shell lacks it. Wire it into `just check` as a `boundaries` recipe.
7. Test the guardrail with `scripts/tests/check-crate-boundaries.sh`, which feeds three fixture metadata files from `scripts/tests/fixtures/`: a clean one, one with a shared crate depending on `concierge-core`, and one with a wrong license. The last two must fail, with the edge named. `just check` runs this test.
8. Rewrite the top of `AGENTS.md` for two apps:
   - what Concierge and Ensemblr are;
   - the layout table from ADR 0102 and the boundary rule;
   - the clean-room rule (ADR 0103);
   - where each app's plan lives (`docs/plan/` for Concierge, `docs/plan/ensemblr/` for Ensemblr) and the one shared ADR sequence in `docs/adr/`;
   - the glossaries (`GLOSSARY.md` for Concierge and the shared terms, `apps/ensemblr/GLOSSARY.md` for Ensemblr);
   - both Linear projects (Concierge, Ensemblr Next).

   Keep every Concierge rule that's already there. `CLAUDE.md` stays `@AGENTS.md`.
9. The repo's own `.ensemblr/settings.toml` only calls `just` recipes, so it should need no change. Confirm that every recipe it names still exists.
10. Keep the Mac reachable. `just mac-check` rsyncs the tree to the Mac at `CONCIERGE_MAC_HOST` (10.24.24.6, with Nix and Xcode) and runs `just check` there. After the move, run it and fix whatever names an old path on the macOS side, such as `packaging/macos/bundle.sh` and the `[macos]` recipes in the `justfile`. Later phases rely on it working.

## Done when

- `nix develop -c just check` is green, the boundary check and its test included.
- `nix develop -c just flake-check` and `nix develop -c just package` succeed, and the Nix package still contains every binary it had.
- `nix develop -c just mac-check` is green on the Mac. If the Mac can't be reached, the phase says so in its Linear comment and in `ASSUMPTIONS.md`, and the next phase that changes platform code runs it first.
- `just ui-snapshots` produces the same set of files as the copy from step 1, pixel for pixel. Compare with a short script that checks dimensions and pixels, not file bytes.
- `git log --follow` on a moved file shows its history from before the move.
- No Rust source changed beyond paths: `git diff --stat` for the phase shows renames and manifest, script, Nix and doc edits only.
- Nothing ran against `~/Ensemblr`, `~/.config/ensemblr` or Concierge's live state (ADR 0106).
- TSC-313 is In Review, with a comment listing the moved crates, the files edited and any assumption logged in `docs/plan/ensemblr/ASSUMPTIONS.md`.
