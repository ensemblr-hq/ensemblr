# AGENTS.md

Concierge is a desktop app for macOS and Linux that gives Claude work outside
code repositories. A headless Rust daemon owns all behaviour; a SwiftUI app on
macOS and a GPUI app on Linux are thin clients of it.

Read before designing anything:

- `GLOSSARY.md`: the domain language. Use its terms exactly, in prose and in
  identifiers (`AccessLevel::FolderAccess`, not `ProjectAccess`), and never the
  words it lists under _Avoid_.
- `docs/adr/`: the decisions already made and why. Don't reopen one silently.
  A new decision, or a change to an old one, gets a new numbered ADR.
- `docs/plan/`: the implementation phases, one file per phase, each mirrored
  by an issue in the Linear project Concierge. Linux ships first; macOS work
  waits for phase 12. Work inside the phase you were given, and update its
  file and its Linear issue together when the scope changes.

## Environment

Everything runs inside the Nix dev shell: `nix develop`, or `direnv allow`
once. Don't install tools with Homebrew, rustup or cargo install; add them to
`nix/devshell.nix` so every machine gets the same version. The AppImage is the
one exception: it builds on Ubuntu 24.04 with rustup (ADR 0024), so a new
native dependency also goes in `packaging/appimage/build-deps.sh`.

- The Rust toolchain is pinned in `rust-toolchain.toml`; the shell reads it.
  Bump `rust-version` in `Cargo.toml` with it.
- rust-doctor isn't in nixpkgs. `nix/rust-doctor.nix` builds it from
  crates.io; the file says how to bump it.
- Linux: the shell provides a C toolchain, the native libraries GPUI links
  or dlopens (Wayland, xkbcommon, Vulkan, X11, fontconfig), and bubblewrap,
  which the sandbox's escape tests run. They need unprivileged user
  namespaces; without them they skip, unless `CONCIERGE_REQUIRE_SANDBOX=1`,
  which `just signoff` sets.
- macOS: Swift, `xcodebuild` and the C linker come from Xcode (26 or later;
  tested with 27), never from Nix. The shell sets `DEVELOPER_DIR` to a full
  Xcode and keeps Nix's clang, SDK and `NIX_LDFLAGS` out, so Rust binaries
  link only system libraries. `nix/devshell.nix` explains how. The escape
  tests run under Seatbelt, the system's `/usr/bin/sandbox-exec`, which
  every Mac has.

## Commands

Run `just` to list recipes. It lists only what the current platform has:
Swift recipes exist only on macOS, `mac-check` only on Linux. The ones that
matter:

| Recipe | What it does |
| --- | --- |
| `just setup` | Prepares a fresh checkout: allows `.envrc`, fetches crates, generates the Xcode project on macOS. |
| `just check` | Every gate. Must pass before work is done. Runs the Swift half only on macOS. |
| `just signoff` | Runs `just check` on a clean, pushed HEAD and posts it to GitHub as the commit status `just check (Linux)` (or `(macOS)`). Run it before asking for review. |
| `just ci` | The gates that compile nothing: Nix and Rust formatting, the flake's evaluation, cargo-deny. The only recipe CI runs. |
| `just flake-check` | `nix flake check --no-build`: evaluates every flake output and checks the home-manager module. Part of `check` and `ci`. |
| `just package` | Linux: `nix build .#concierge`, the release build Nix users get, into `./result`. |
| `just appimage` | Linux, Ubuntu 24.04 only, outside the dev shell: builds `target/appimage/Concierge-<version>-x86_64.AppImage`. The release workflow runs it. |
| `just appimage-docker` | Linux: runs the AppImage build in an `ubuntu:24.04` container, as the release does. |
| `just fmt` | Formats Nix, Rust and (on macOS) Swift. |
| `just app` | Builds and runs this platform's UI in the foreground. |
| `just ui-snapshots` | Linux: renders the Main window's states offscreen to `target/ui-snapshots/*.png`, light and dark. Needs a GPU; CI never runs it. |
| `just test` | `cargo nextest` plus doctests. |
| `just test-live-claude` | `concierge-claude`'s smoke test against the installed, logged-in `claude`. Uses the real API on your account; CI never runs it. |
| `just test-live-dictation` | Linux: `concierge-dictation`'s smoke test. Downloads the speech model, records five seconds from the microphone and prints the transcript; CI never runs it. |
| `just test-live-clipboard` | Linux: prints the files on the desktop's clipboard, read from the compositor and from the X server, as the composer's Ctrl+V reads them. Copy files in a file manager first; CI never runs it. |
| `just clippy` | Clippy on all targets, warnings are errors. |
| `just doctor` | rust-doctor scan; any warning fails it. |
| `just deny` | cargo-deny: advisories, licenses, bans, sources. |
| `just swift-check` | swift-format lint, SwiftLint, app build, Periphery. |
| `just xcodeproj` | Regenerates `macos/Concierge.xcodeproj` from `macos/project.yml`. |
| `just xcode` | Regenerates the project and opens it in Xcode. |
| `just mac-check` | From Linux: rsyncs the checkout to a Mac and runs `just check` there. |
| `just daemon-start` | Builds the daemon and `concierge-sandbox-init` and (re)starts this checkout's debug build as a systemd user unit on Linux, or a launchd agent on macOS. `daemon-stop` and `daemon-logs` go with it; on macOS `daemon-stop` also removes the agent, so it doesn't start at the next login. |
| `just concierge …` | Runs the `concierge` CLI against the running daemon, e.g. `just concierge chat "hello"`. |

`.ensemblr/settings.toml` wires these into Ensemblr: `just setup` runs in
every new workspace, and the run scripts are `check` (the default), `test`,
`signoff`, `app`, `xcode` and `mac-check`. Each is
`nix develop -c just <recipe>`, so the same line works on Linux and macOS
under any login shell. Keep platform logic in the justfile, never in
`settings.toml`.

CI (`.github/workflows/ci.yml`) compiles nothing (ADR 0019). It runs
`nix develop -c just ci` on Linux for every pull request and every push to
`master`. The gates that build run on your machine in `just check`;
`just signoff` runs it and marks the commit on GitHub. A new gate goes in
`just check`, and in `just ci` too if it compiles nothing; never give CI its
own list of steps.

Releases are the one exception (ADR 0024). Pushing a `v<version>` tag runs
`.github/workflows/release.yml`, which builds the AppImage with
`just appimage` on Ubuntu 24.04 and publishes it to GitHub Releases with
`SHA256SUMS`. Run `just signoff` on the commit before tagging it. Nothing
else compiles on GitHub.

Nix flakes only see files git knows about. After creating a file, `git add`
it (staging is enough) or `nix develop` won't see it.

Working on Linux? Verify Swift changes with `just mac-check`. It targets the
Mac at `10.24.24.6` (override with `CONCIERGE_MAC_HOST`), which has Nix and
Xcode installed.

## Layout

```
Cargo.toml                 virtual workspace: shared package fields, deps, lints
crates/
  concierge-core/          domain model from GLOSSARY.md; no I/O, no platform code
  concierge-claude/        drives the user's `claude` CLI over stream-json (ADR 0001)
  concierge-sandbox/       OS sandbox per Access level, its proxy and init (ADR 0004, 0016-0018, 0055)
  concierge-computer-use/  Computer use's tools, MCP server and backends (ADR 0008, 0022)
  concierge-dictation/    the Linux UI's dictation: PipeWire capture, whisper.cpp (ADR 0027)
  concierge-store/         SQLite history + full-text search (ADR 0007)
  concierge-protocol/      daemon <-> client wire types, internal (ADR 0003, 0012)
  concierge-client/        the client both UIs use (ADR 0003)
  concierge-ffi/           UniFFI bindings over the client for Swift (ADR 0003)
  concierge-daemon/        the headless daemon, its dev systemd unit and launchd agent (ADR 0003)
  concierge-cli/           `concierge`, the terminal client (ADR 0003)
  concierge-linux/         the GPUI Linux UI binary (ADR 0005)
macos/
  project.yml              XcodeGen spec; the .xcodeproj is generated, not committed
  Concierge/               app target: the App and its scenes, nothing else
  Packages/ConciergeKit/   local Swift package; all other Swift code lives here
nix/                       dev shell, rust-doctor, the Concierge package and its home-manager module
packaging/linux/           desktop entries, icon and file manager menus the Linux packages install
packaging/appimage/        the AppImage's AppRun and build scripts (ADR 0024)
integrations/              KDE's Share menu plugin and the browser extension (ADR 0039)
docs/adr/                  architecture decision records
docs/plan/                 implementation phases, mirrored in Linear
```

Most crates are still empty stubs whose doc comment states what they own. Put
code in the crate whose doc comment covers it. If none does, add a crate
instead of stretching one.

## Architecture rules

These come from the ADRs and are easy to break by accident:

- Behaviour belongs in the daemon. The UIs only present what it tells them.
  If both UIs would need the same logic, it goes in Rust (ADR 0002, 0003).
- UIs reach the daemon only through `concierge-client`; the Mac app through
  `concierge-ffi`. Only `concierge-daemon` and `concierge-client` depend on
  `concierge-protocol`.
- Only `concierge-claude` parses `claude` stream-json. Never pass `--bare` or
  anything else that narrows where Claude Code reads settings (ADR 0001).
- Never read, store or proxy Claude credentials (ADR 0001).
- The UIs read Task history from the daemon's store, never from Claude Code's
  JSONL transcripts (ADR 0007).
- `concierge-core` stays pure: no I/O, no async runtime, no platform `cfg`.
- Below Full access, `claude` starts only inside the Task's sandbox, and the
  MCP servers and hooks it starts share it. The one exception is a Program
  on this computer the user set to Allowed as a Connector: the daemon runs
  it on the host through `HostedPrograms` (ADR 0056). Never add another path
  that runs anything unsandboxed below Full access (ADR 0004, 0016-0018).
- Which MCP servers a Task gets is decided once, by its Connectors
  (`concierge-daemon`'s `connectors` module, ADR 0056). Off and Ask first
  come from them; don't add a second list of servers to allow or deny.
- What a level reaches is described once, in `concierge-sandbox`'s `Reach`.
  Both the OS sandbox and Claude Code's deny rules come from it; don't build
  either from a list of its own.

## Rust conventions

- Edition 2024, resolver 3. Every crate inherits `version`, `edition`,
  `rust-version`, `authors` and `publish` from the workspace and sets
  `[lints] workspace = true`.
- New crates go in `crates/concierge-<name>/`. Declare every dependency,
  internal or third-party, once in `[workspace.dependencies]`; crates use
  `name.workspace = true`.
- Lints: Clippy `pedantic`, `unsafe_code` denied, `unwrap`/`expect` warned
  outside tests. Fix the code first. If a lint is wrong for one site, use
  `#[expect(lint, reason = "...")]`, never a bare `#[allow]`. rust-doctor
  has no comment that silences one finding: fix the code, or turn a rule off
  in `rust-doctor.toml` with the reason. The rust-doctor skill
  (`.agents/skills/rust-doctor/`) explains its findings and how to fix them.
- Errors: libraries return typed errors; never panic on bad input or I/O.
- Platform code lives in `#[cfg(target_os = "linux")]` and
  `#[cfg(target_os = "macos")]` modules behind one shared API, with
  platform-only dependencies under `[target.'cfg(...)'.dependencies]`. The
  workspace must build on both. `concierge-linux` is a stub `main` on macOS.
- GPUI comes from crates.io: `gpui-kit` (named `gpui` in the workspace) and
  `gpui-component`, both pinned with `=` to releases built on the same
  `gpui-pre` snapshot of a Zed commit (ADR 0005, 0015). Bump them together,
  never with a plain `cargo update`.
- `docs/gpui.md` lists the GPUI and gpui-component quirks found so far
  (window frame, shadows, blur on KWin, theme keys, sizes). Read it before
  changing how the Linux UI looks, and add to it when you find another.
- The Linux UI keeps behaviour out of its views: `model` holds plain data
  folded from the daemon's answers, `state` holds the GPUI entities that keep
  it current, `ui` renders them. View-model tests use `#[gpui::test]`.
- Tests: unit tests in a `#[cfg(test)] mod tests` beside the code, integration
  tests in `crates/<crate>/tests/`. Name tests after the behaviour they check.
- `Cargo.lock` is committed. Release builds keep `overflow-checks` on.

## Swift conventions

- `macos/project.yml` is the source of truth for the Xcode project. Never edit
  or commit `Concierge.xcodeproj`; change the YAML and run `just xcodeproj`.
- The app target stays thin. Views, models and the daemon bridge are modules
  (targets) in `macos/Packages/ConciergeKit`, one directory per module under
  `Sources/`. Only a module the app imports directly needs a product.
- Swift 6 language mode with complete concurrency checking. UI modules default
  to `MainActor` isolation (`uiSettings` in `Package.swift`); a module that
  isn't UI, such as the bridge to `concierge-ffi`, should not.
- The minimum is macOS 15. Liquid Glass APIs go behind
  `if #available(macOS 26, *)` with a vibrancy fallback, and APIs new in 27
  behind `#available(macOS 27, *)` (ADR 0002). Shared glass styling lives in
  the `DesignSystem` module.
- swift-format owns layout (`macos/.swift-format`, 4 spaces, 120 columns).
  SwiftLint (`macos/.swiftlint.yml`) runs `--strict`, so its warnings fail.
  Periphery (`macos/.periphery.yml`) fails on any unused declaration: delete
  dead code rather than silencing it.
- Tests use Swift Testing (`import Testing`) in
  `Packages/ConciergeKit/Tests/<Module>Tests/`. There is no test target yet;
  the first one also needs a test action in `project.yml` and a `just` recipe.
- The app ships with a Developer ID, the hardened runtime and no App Sandbox
  (ADR 0010). Local builds sign ad hoc.
- The bundle ID is `dev.soldunov.concierge`, the app id the Linux app uses
  too (ADR 0037).

## Git

- Conventional Commits: `feat:`, `fix:`, `refactor:`, `docs:`, `test:`,
  `chore:`, `perf:`, `ci:`.
- Never commit generated files: `target/`, the `.xcodeproj`, `.build/`.
