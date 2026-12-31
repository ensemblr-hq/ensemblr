# Contributing

Read [`AGENTS.md`](AGENTS.md) before you change anything. In short:

- Behaviour lives in each app's daemon; the windows only present what it reports.
- A new decision, or a change to an old one, gets the next ADR number in `docs/adr/`.
- `just check` must pass before work is done. CI compiles nothing: it runs `just ci`, and `just signoff` posts the result of `just check` on a clean, pushed commit to GitHub.
- Commits follow Conventional Commits (`feat:`, `fix:`, `docs:` and so on).
- Ensemblr is a clean-room build. Don't copy code from the Electron-based Ensemblr 0.2, and don't bring GPL code into Ensemblr or the shared crates.

The glossaries define each term the apps and their docs use: [Concierge and shared terms](GLOSSARY.md), [Ensemblr](apps/ensemblr/GLOSSARY.md). Ensemblr's [control tools reference](apps/ensemblr/docs/control-tools.md) lists every tool an agent can call to drive the app.

Both apps are written in Rust with GPUI, the UI framework from the Zed editor. Each one is a background daemon that owns all the work, plus a thin app window and a command-line client that talk to it.

## Build from source

Everything builds inside the Nix dev shell, which pins the Rust toolchain and every native library. On macOS the shell needs Apple silicon and uses Xcode's linker and SDK, so install Xcode 26 or later first.

```sh
git clone https://github.com/ensemblr-hq/ensemblr.git
cd ensemblr
nix develop          # or `direnv allow` once
just setup           # fetches crates and prepares the checkout
```

Then, inside the shell:

| Command | What it does |
| --- | --- |
| `cargo build -p ensemblr-daemon --bins` | Builds Ensemblr's daemon. The app and the CLI start the daemon they find beside themselves when none is running. |
| `just ensemblr-app` | Builds and opens Ensemblr with checkout-specific scratch directories and the `ensemblr-local` keyring service. |
| `just ensemblr project list` | Runs the `ensemblr` CLI. |
| `just daemon-start` | Builds Concierge's daemon and starts it as a user service: a systemd unit on Linux, a launchd agent on macOS. `just daemon-stop` stops it. |
| `just app` | Builds and opens Concierge. |
| `just concierge chat "hello"` | Runs the `concierge` CLI against Concierge's running daemon. |
| `just check` | Runs every gate: formatting, the flake's evaluation, the workflow lint, the crate boundaries, the packaging and release script tests, Clippy, rust-doctor, cargo-deny and the tests. |
| `just` | Lists every recipe available on this platform. |

## Repository layout

| Path | Holds |
| --- | --- |
| `apps/ensemblr/` | Ensemblr's own crates: its domain model, daemon, protocol, client, CLI and GPUI app, plus its terminals, policy gate, control layer, Fleet, Linear, Kaneo and Infisical clients. |
| `apps/concierge/` | Concierge's own crates: its domain model, daemon, store, protocol, client, CLI and GPUI app, plus Computer use, Published copies and the macOS Share extension. |
| `crates/` | What both apps share: the Harness drivers for Claude Code, Codex, Pi and Muse Code, the sandbox, the event log, the UI's look and dictation. Concierge's Sync server, its wire types and its encryption live here too, though only Concierge uses them. |
| `docs/guide/` | The user guides for both apps. |
| `docs/adr/` | Architecture decision records for both apps, numbered in one sequence. |
| `docs/plan/` | The implementation plans, one file per phase: Concierge's at the top, Ensemblr's in `docs/plan/ensemblr/`. |
| `nix/`, `packaging/` | The dev shell, the Nix packages and modules, and the AppImage, macOS bundle and server image builds. |
| `integrations/` | KDE's Share menu plugin and the browser extension for Concierge. |
