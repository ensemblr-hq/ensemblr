# GPUI desktop app pack

A Rust desktop app on GPUI Kit, with a Nix dev shell (`flake.nix`) and the toolchain pinned in `rust-toolchain.toml`.

## Before you edit

Read the pinned `gpui-kit` crate's source and its docs folder (`~/.cargo/git/checkouts/`), the Coding Guides before you decide where state lives, and the Design Guides before you lay out a screen. Skills for GPUI, where the user has them, are leads: check them against the pinned crate.

## Commands

| Task | Command |
| --- | --- |
| Any cargo command | `sh scripts/dev.sh cargo …`: enters the dev shell when Nix is present |
| Run the app | run script `app` |
| Capture the window | `sh scripts/dev.sh sh scripts/capture.sh <out-dir> [state] [commands-file]` |
| Gates | the `## Gates` table in `AGENTS.md` |
| One test | `sh scripts/dev.sh cargo test <name>` |

## Layout

- `src/main.rs` only calls `app::run()`. `src/lib.rs` declares the modules and opens the window. The library is named `app`, so tests import views from it.
- One module per view or model under `src/`. UI integration tests in `tests/ui/`.
- Every environment variable the app reads is listed in `.env.example`, without a value.

## Rules this stack adds

- `gpui-kit` is pinned to a Git commit because the `driver` feature is not in a crates.io release. Move both entries (dependency and dev-dependency) together, as a change of its own, then run the gates and the capture script.
- Repeated elements get an `ElementId` from domain data, and elements a test or the driver must find call `.test_support()`.
- On Linux the driver's `screenshot` command fails (`render_to_image not implemented`). `scripts/capture.sh` takes the pixels instead. Use the driver for input, `find`, theme and size.
- `scripts/capture.sh` needs Linux (Xvfb, ImageMagick). On macOS take the pictures with the driver's `screenshot` command. When that gives no picture, record `visual: unverified`: the pull request stays a draft.

## Foundation notes

- On a host without `cargo` on `PATH` (NixOS), run each scaffold step as `nix shell nixpkgs#cargo nixpkgs#rustc nixpkgs#gcc -c sh -c '<step>'`. `<app-slug>` is the crate name: lowercase, digits and hyphens.
- The gates work before anything is staged: `scripts/dev.sh` builds the shell from copies in `target/dev-shell/`.
- Add `.context/` to `.gitignore`.
- The first compile completes `Cargo.lock` with the `driver` feature's crates. Commit it after the first gate run.
- The first gate builds several hundred crates. Expect minutes, and queue it.
- The flake pins `nixpkgs` and `rust-overlay` by commit. Move them together with `rust-toolchain.toml`.

## CI

The pack's CI setup installs what the gates compile against, and the Rust toolchain. The UI tests run in GPUI's headless test window. Captures are the verifier's, on the user's machine: CI has no display.
