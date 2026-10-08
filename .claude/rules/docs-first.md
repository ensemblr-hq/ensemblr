# Check docs, never rely on training memory

Training data lags, and this project sits on fast-moving tools: the Claude
Code CLI, GPUI from a pinned Zed commit, UniFFI, Swift 6 with macOS 26/27
APIs, Nix. Treat anything you remember about an API, CLI flag, config key or
message shape as a guess until a current source confirms it.

Before writing code or config that depends on an external library, tool or
protocol, check a source. Most authoritative first:

1. The pinned version. `Cargo.lock`, `flake.lock`, `rust-toolchain.toml` and
   the git `rev` in `Cargo.toml` say which version applies. Read docs for
   that version, not the latest.
2. The source itself. `cargo metadata --format-version 1` gives each
   package's `manifest_path`, so read the crate cargo actually fetched. Git
   dependencies (GPUI, `gpui-component`) are read at the pinned rev.
3. Context7 (`resolve-library-id`, then `query-docs`), docs.rs for the pinned
   version, or the vendor's docs site.
4. The tool's own help: `claude --help`, `just --list`, `nix <cmd> --help`.

- Claude Code behaviour (flags, stream-json events, control protocol,
  settings) is checked against code.claude.com, the TypeScript Agent SDK
  source or `claude-agent-sdk-rs`. Note the CLI version you checked against
  next to the code or fixture that depends on it.
- No source reachable? Say so in your reply and mark the unverified code.
  Never present a remembered API shape as checked.
- Project decisions come from the repo, not from memory either:
  `GLOSSARY.md`, `docs/adr/`, `docs/plan/`.
