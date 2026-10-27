# Bench: phase 17

Phase 17 records two release-build runs after the Nix package, cutover and UI
work are integrated. One run exercises the normal development build. The
other uses the compiled Release channel with Nix ownership and redirects every
place to a temporary directory.

## Results

Pending the integrated Phase 17 benchmark. Both reports must pass every ADR
0108 budget and record the exact commit with `dirty: false`.

## Package smoke

The packaging baseline passed on `x86_64-linux` on 2026-10-27, from staged
index tree `f1dc49d5caa9b2663a00232740a5ad7c4a6fad1f`:

- `nix flake check --no-build --all-systems` evaluated the package and Home
  Manager check on `x86_64-linux` and `aarch64-linux`, and the development
  shell on `aarch64-darwin`.
- `nix build .#ensemblr -L` passed its install check. The daemon and CLI
  reported `Release, ManagedExternally(Nix)`, the package was licensed
  `Apache-2.0`, and its closure contained no Rust or C compiler.
- `nix build .#checks.x86_64-linux.ensemblr-home-manager-module -L` passed,
  including the priority-5 Ensemblr 0.2 collision fixture against this
  package's priority 6.
- The packaged daemon, CLI and hidden app ran together with `HOME`, every XDG
  directory and `ENSEMBLR_DIRS` redirected below one temporary directory.
  The release places in the real home were unchanged, and the development
  channel's `ENSEMBLR_NEXT_DIRS` remained unused.

Run the package build and smoke again after the daemon, CLI and cutover UI are
integrated. Record that final tree here before Phase 17 closes.
