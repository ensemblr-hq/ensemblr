# AGENTS.md

This repository holds two desktop apps for macOS and Linux, siblings in one
Cargo workspace (ADR 0102):

- **Concierge** gives Claude work outside code repositories. A headless Rust
  daemon owns all behaviour; one GPUI app, on macOS and on Linux, is a thin
  client of it (ADR 0005, 0063).
- **Ensemblr** runs coding agents in isolated git worktrees, many at once, and
  lets the user review and ship their work. It is being rebuilt here in Rust
  and GPUI (TSC-312), shaped the same way: its daemon owns all behaviour and
  its GPUI app is a thin client (ADR 0105).

Both apps and the shared crates are Apache-2.0, and the whole repository goes
public at launch.

Read before designing anything:

- The glossaries: `GLOSSARY.md` for Concierge and the terms both apps share,
  `apps/ensemblr/GLOSSARY.md` for Ensemblr's own. Use their terms exactly, in
  prose and in identifiers (`AccessLevel::FolderAccess`, not
  `ProjectAccess`), and never the words they list under _Avoid_. Where a
  word means something else in each app (Project, say), the entry says so.
- `docs/adr/`: the decisions already made and why, one numbered sequence for
  both apps and the shared crates. Don't reopen one silently. A new
  decision, or a change to an old one, gets the next number.
- The plans, one file per phase, each file mirrored by a Linear issue. Work
  inside the phase you were given, and update its file and its issue
  together when the scope changes.
  - Concierge: `docs/plan/`, in the Linear project Concierge. Linux ships
    first; macOS work waits for phase 12.
  - Ensemblr: `docs/plan/ensemblr/`, in the Linear project Ensemblr Next, a
    sub-issue of TSC-312 per phase. Its `README.md` holds the rules every
    phase follows; `PROGRESS.md` says where the work stands and
    `ASSUMPTIONS.md` logs what was decided without the user.
- `.ensemblr-factory/verify.md`: the checks a change passes before it is done.

## Two apps, one workspace

Each crate's place says which side it is on (ADR 0102):

| Place | Holds | Names | `license` |
| --- | --- | --- | --- |
| `crates/` | what both apps share: Harness drivers, sandbox, event log, Concierge's sync, the UI's look, the updater | `ensemblr-*` | `Apache-2.0` |
| `apps/ensemblr/crates/` | Ensemblr's own | `ensemblr-*` | `Apache-2.0` |
| `apps/concierge/crates/` | Concierge's own | `concierge-*` | `Apache-2.0` |

Each app has the same set of its own: `<app>-core` for the domain model, then
`-protocol`, `-client`, `-daemon`, `-app` and `-cli`. Which of Concierge's
crates become shared ones, and how, is in ADR 0102. The domain types both
apps use, the Harness drivers, the sandbox, dictation and, since phase 16,
the Sync server, its wire types and client, and the encryption already sit
in `crates/`. The Sync server, its wire and the encryption are Concierge's
alone since ADR 0189: Ensemblr left them. The rest of Concierge's crates live
in `apps/concierge/crates/`.
There is one `Cargo.lock` and one GPUI Kit pin for both apps.

The boundary rule: nothing in `crates/` or `apps/ensemblr/` depends on a
`concierge-*` crate, not even as a dev or build dependency, nothing in
`crates/` depends on one of Ensemblr's own, and nothing in
`apps/concierge/` depends on one of Ensemblr's own. Concierge must install
and run without Ensemblr, so the two apps meet only through the Ensemblr
Bridge (ADR 0112). `just boundaries`, part of `check` and `ci`, fails on a
crossing edge or a crate whose `license` isn't `Apache-2.0`
(`scripts/check-crate-boundaries.sh`). Concierge's crates may use the shared
ones.

**A request about Ensemblr covers Concierge too.** When the user asks for a
change in Ensemblr's context and Concierge has the same fault, screen or
behaviour, make the change there as well, in the same piece of work. Don't
ask first, and don't leave it as out of scope or a follow-up. Look for it in
Concierge while you investigate, before you plan. Where one implementation
can serve both, put it in `crates/`; otherwise change each app's own crates,
within the boundary rule above. Report what Concierge got, or in one line why
the change doesn't apply there. Only the user narrows it, by saying the
change is for Ensemblr alone.

Ensemblr is a clean-room build (ADR 0103):

- Ensemblr 0.2, the Electron app in `ensemblr-hq/ensemblr-electron`, describes what
  to build, never how. Read only its `apps/desktop/docs/**` and
  `apps/desktop/schemas/*.json`, never
  `apps/desktop/src/**` or `apps/desktop/resources/**`, and don't port,
  translate or paraphrase its code. A behaviour its docs leave unclear is
  decided again, written into the phase file and logged as an assumption.
- No GPL code enters Ensemblr or the shared crates in any form. Zed's GPL
  crates (`git`, `git_ui`, `terminal`, `terminal_view`, `buffer_diff`,
  `editor`, `multi_buffer`, `project`, `fs`, `worktree`, `ui`, `theme`) may be
  read for ideas, never copied, vendored, ported or depended on. Its
  Apache-2.0 crates (`gpui`, `sum_tree`, `util`, `collections`) may be
  dependencies.
- Check a new dependency's license before adding it: `deny.toml` lists the
  accepted ones, and one outside that list needs an ADR.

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
- macOS: the C linker and the SDK come from Xcode (26 or later; tested with
  27), never from Nix. Nothing is written in Swift. The shell sets
  `DEVELOPER_DIR` to a full Xcode and keeps Nix's clang, SDK and
  `NIX_LDFLAGS` out, so Rust binaries
  link only system libraries. `nix/devshell.nix` explains how. The escape
  tests run under Seatbelt, the system's `/usr/bin/sandbox-exec`, which
  every Mac has.

## Commands

Run `just` to list recipes. It lists only what the current platform has,
for example `mac-check` only on Linux. The ones that
matter:

| Recipe | What it does |
| --- | --- |
| `just setup` | Prepares a fresh checkout: allows `.envrc`, fetches crates. |
| `just check` | Every gate. Must pass before work is done. |
| `just signoff` | Runs `just check` on a detached worktree of a clean, pushed HEAD and posts it to GitHub as the commit status `just check (Linux)` (or `(macOS)`). Run it before asking for review. |
| `just ci` | The gates that compile nothing: Nix and Rust formatting, the flake's evaluation, the workflows' lint (`actionlint`), the crate boundaries, cargo-deny. The only recipe CI runs. |
| `just boundaries` | The boundary rule and each crate's license, from `cargo metadata`; its test on fixtures runs first. Part of `check` and `ci`. |
| `just flake-check` | `nix flake check --no-build --all-systems`: evaluates every flake output of every system the flake has, the macOS dev shell included on Linux, and checks the home-manager module. Part of `check` and `ci`. |
| `just package` | Linux: `nix build .#concierge`, the release build Nix users get, into `./result`. |
| `just appimage` | Linux, Ubuntu 24.04 only, outside the dev shell: builds `target/appimage/EnsemblrConcierge-<version>-x86_64.AppImage`. `just appimage-docker` runs it. |
| `just appimage-docker` | Linux: builds Concierge's AppImage in an `ubuntu:24.04` container. The workflow runs `just appimage` directly on Ubuntu 24.04. |
| `just ensemblr-appimage` | Linux, Ubuntu 24.04 only, outside the dev shell: builds `target/appimage/Ensemblr-<version>-x86_64.AppImage` (daemon, CLI and app, `ENSEMBLR_BUILD_CHANNEL=release`). `just ensemblr-appimage-docker` runs it in a container on x86-64 Linux. |
| `just appimage-smoke`, `just ensemblr-appimage-smoke` | Linux x86-64, needs Docker and a built AppImage: starts a renamed copy in a clean `ubuntu:24.04` container under Xvfb, mounted (FUSE) and unpacked (`APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1`; for Ensemblr also `--appimage-extract-and-run`). The app must stay up 20 s and the CLI print its version. Ensemblr's app must start one daemon with a clean environment (no `ARGV0`, `OWD`, `APPIMAGE_EXTRACT_AND_RUN` or `NO_CLEANUP`), which keeps its PID, its files and its socket when the app is killed, checked with a connect-only `cli --socket`. In extract mode the probe must also leave the running app and its sibling binaries readable. Concierge's daemon must start by hand. |
| `just linux-check` | macOS: copies this checkout to `ENSEMBLR_LINUX_HOST` (default `bigtasty`), into a folder of its own, `~/ensemblr-ci/run-XXXXXXXX/`, and runs `just check` there, one heavy run at a time (`flock`, taken around the copy and the build). The host runs other services on the same disk, so a run builds without debug info, needs 120 GB free before transfer and again before building. It stops when less than 60 GB is left. The limits also apply to `/nix/store` when it is on a separate file system. Ctrl-C or a dropped connection stops the remote build. Removes `target/` afterwards always, and the folder unless `KEEP=1`. |
| `just linux-signoff` | macOS: `just signoff` for Linux. Checks a detached worktree of a clean, pushed HEAD on that host, with the sandbox tests required, and posts `just check (Linux)` to GitHub only when the remote check ran to its own end. Ctrl-C, TERM, HUP and an unreachable host or a lost connection post nothing. |
| `just linux-clean` | macOS: waits up to 3 hours for the host lock, then removes idle `~/ensemblr-ci/run-*` folders, including those retained with `KEEP=1`. Keeps folders with mounts or whose owner, scope or transfer cannot be verified and returns failure. Also fails if SSH fails. |
| `just bundle` | macOS: builds `target/macos/Concierge.app` from release binaries and signs it, ad hoc unless `APPLE_SIGNING_IDENTITY` names a Developer ID certificate (ADR 0067). |
| `just dmg` | macOS: packs that app into `target/macos/EnsemblrConcierge-<version>-<arch>.dmg`. |
| `just notarize FILE` | macOS: notarizes the app or the DMG and staples the ticket. Needs Apple credentials; `packaging/macos/notarize.sh` says which. |
| `just fmt` | Formats Nix and Rust. |
| `just app` | Builds and runs this platform's UI in the foreground. |
| `just ui-snapshots` | Renders Concierge's scenes to `target/ui-snapshots/*.png`, and every Ensemblr scene at five sizes, light and dark, Linux and Mac chrome, to `target/ui-snapshots/ensemblr/`, each twice and byte-compared. On macOS each app runs its main-thread runner (`--ui-snapshots`, feature `ui-snapshots`). `CONCIERGE_SCENES=composer,timeline` renders only the Concierge renderers it names (`ensemblr-connector` for that Connector's scenes at every size); `ENSEMBLR_SCENES=settings-,palette-` renders only the Ensemblr scenes whose names start so. A shot that fails is logged and the run goes on; it ends listing them with a `UI_SNAPSHOTS_ONLY=…` line that renders only those again. Needs a GPU; CI never runs it. |
| `just ui-snapshots-fast [app]` | `ui-snapshots` for `concierge`, `ensemblr` or `all` (the default), each shot rendered once instead of twice, split across `UI_SNAPSHOTS_JOBS` processes of one build (default: half the cores). Takes the same filters and `ENSEMBLR_PACK`; merges the shards into one `manifest.json` and one "changed since the last run" line. Skips the determinism check, so run `ui-snapshots` before trusting a new scene. The knobs, which `ui-snapshots` takes too, are in `ensemblr_ui::snapshots::runner`. Needs a GPU; CI never runs it. |
| `just readme-image` | Linux: renders the scene `guide-readme-main-window` and compresses it with `oxipng`, losing no pixel, into `docs/guide/ensemblr/images/readme-main-window.png`, the README's first screenshot. A Mac would draw it in SF Pro instead of Inter. Needs a GPU; CI never runs it. |
| `just test` | `cargo nextest` plus doctests. |
| `just coverage` | Line coverage of `concierge-core`, `ensemblr-base`, `ensemblr-harness`, `ensemblr-claude`, `concierge-store`, `ensemblr-sandbox`, `ensemblr-event` and `ensemblr-log`, each from its own tests; under 80% fails (phase 12). `check` and CI never run it. |
| `just test-live-claude` | `ensemblr-claude`'s smoke test against the installed, logged-in `claude`. Uses the real API on your account; CI never runs it. |
| `just test-live-codex` | `ensemblr-codex`'s smoke test against the installed, signed-in `codex`. Uses your ChatGPT account; CI never runs it. |
| `just test-live-pi` | `ensemblr-pi`'s smoke test against the installed `pi` with a provider set up, a real `pi` inside a Pi Task's sandbox, and a Sandboxed Pi Task through the daemon. Uses that provider's account; CI never runs it. |
| `just test-live-muse` | `ensemblr-muse`'s smoke test against the installed, signed-in `muse`: the version, the sign-in, the models and one gated start; the real-CLI gate and sandbox tests with a local fake model, then a Sandboxed Muse Code Task through Concierge's daemon, with Contributor mode off. Sends one prompt on your Meta plan; CI never runs it. |
| `just test-live-dictation` | Linux: `ensemblr-dictation`'s smoke test. Downloads the speech model, records five seconds from the microphone and prints the transcript; CI never runs it. |
| `just test-live-clipboard` | Linux: prints the files on the desktop's clipboard, read from the compositor and from the X server, as the composer's Ctrl+V reads them. Copy files in a file manager first; CI never runs it. |
| `just clippy` | Clippy on all targets, warnings are errors; again for `ensemblr-app` with its `bench` feature. |
| `just doctor` | rust-doctor scan; any warning fails it. |
| `just deny` | cargo-deny: advisories, licenses, bans, sources. |
| `just mac-check` | From Linux: rsyncs the checkout to a Mac, into a folder of this worktree's own, and runs `just check` there. |
| `just mac-signoff` | From Linux: `just mac-check` on a detached worktree of a clean, pushed HEAD, in a Mac folder of that commit's own, posted to GitHub as `just check (macOS)`. |
| `just mac-ui-capture` | From Linux: builds Ensemblr on the Mac, opens it on an empty root and captures the menu bar and the screen into `docs/plan/ensemblr/design/mac/`. Needs a logged-in GUI session on the Mac that allows screen capture over SSH. |
| `just release` | Checks that HEAD could be released, then creates and pushes the `v<version>` tag, which runs `.github/workflows/release.yml` (ADR 0221). The checks: a clean tree, a pushed HEAD on `master`, both signoffs, release notes in `docs/releases/v<version>.md`, no `v<version>` tag or release yet, and every secret name in the GitHub environment `release` (`gh secret list --env release`). The workflow builds both AppImages and leaves a draft. |
| `just release-check` | The same checks as `just release`, and no tag. |
| `just release-publish` | Downloads and verifies all 23 release assets, publishes the draft as Latest, moves the flake's `release` branch to the tag by fast-forward and runs `packaging/tap.sh`. Run it again to resume channel updates for the published Latest release. |
| `just workflow-lint` | `actionlint` over `.github/workflows`, shellcheck on the steps included. Part of `check` and `ci`. |
| `just daemon-start` | Builds the daemon and `concierge-sandbox-init` and (re)starts this checkout's debug build as a systemd user unit on Linux, or a launchd agent on macOS. `daemon-stop` and `daemon-logs` go with it; on macOS `daemon-stop` also removes the agent, so it doesn't start at the next login. |
| `just concierge …` | Runs the `concierge` CLI against the running daemon, e.g. `just concierge chat "hello"`. |
| `just ensemblr …` | Runs the `ensemblr` CLI, which starts Ensemblr's daemon when no socket answers, e.g. `just ensemblr project list`. Local builds use scratch places outside `~/Ensemblr` and the `ensemblr-local` keyring service (ADR 0218). |
| `just ensemblr-daemon-start` | Linux: builds Ensemblr's daemon and (re)starts this checkout's debug build as the systemd user unit `ensemblr-local-daemon.service`; `ensemblr-daemon-stop` stops it. There is no local launchd agent: on macOS an unbundled build starts its daemon itself. |
| `just ensemblr-app` | Builds and runs Ensemblr's GPUI app and its daemon with the checkout's scratch places. `just app` runs Concierge's. |
| `just ensemblr-test-live-claude` | Ensemblr's daemon against the installed, logged-in `claude`: a Session answers, resumes after a restart, asks in Approval required, is refused in Read only, and branches. Uses the real API on your account; CI never runs it. |
| `just ensemblr-test-live-codex` | The same against the installed, signed-in `codex`. Uses your ChatGPT account; CI never runs it. |
| `just ensemblr-test-live-pi` | The same against the installed `pi`, without the branch; `ENSEMBLR_LIVE_PI_MODEL` names the `<provider>/<id>`. Uses that provider's account; CI never runs it. |
| `just ensemblr-test-live-muse` | Ensemblr's daemon against the installed, signed-in `muse`: answers, resumes, asks, refuses, branches, submits a plan and stops, with Contributor mode off. Sends six prompts, plus a title for each Session when only Muse is ready, on your Meta plan, on `muse-ember-1.1` unless `ENSEMBLR_LIVE_MUSE_MODEL` names another; CI never runs it. |
| `just ensemblr-test-live-gh` | Ensemblr's daemon against the real, signed-in `gh`: pushes a branch to `ENSEMBLR_LIVE_GH_REPO` (a scratch `owner/name` you own), opens a pull request, reads it and its checks, squash-merges it, fast-forwards the local base and deletes the branch. CI never runs it. |
| `just ensemblr-test-live-glab` | GitLab review against signed-in glab and ENSEMBLR_LIVE_GLAB_REPO (host/path, default gitlab.com): clone, push, create, preview, squash-merge, fast-forward and remove the test branch. Uses the real account; CI never runs it. |
| `just bench` | ADR 0108's 50-agent scenario against a release build of Ensemblr's daemon, on the fake Harness, in a temporary root under `/var/tmp`, and `ensemblr-app` built with `--features bench` in a real window here: cold start, frame time, input latency, Workspace switch, and the app's CPU and RSS. Writes `target/bench/report.json` and `report.md`; exits 1 naming every missed budget. The runs that count are made on MacFlurry (`ssh macflurry`), at a pushed commit, and each is kept in `docs/plan/ensemblr/bench/` (ADR 0322). Needs a quiet machine and a window nothing covers; CI never runs it. |
| `just bench-soak` | `just bench` with a 30-minute load, then the app plays a minute of use (streaming, the dock, the composer, the long transcript, the big diffs, switches, the Board) over and over for about 36 minutes; also fails if the daemon's or the app's RSS grows more than 5% after warm-up. Needs a quiet machine; CI never runs it. |
| `just bench-profile` | Linux: `just bench` on a release build with line tables, with a flamegraph of the daemon under load in `target/bench/flamegraph.svg`. Needs a quiet machine; CI never runs it. |
| `just bench-app-headless` | Linux: the CPU cost of `Window::draw` for each Ensemblr scene, offscreen. A regression guard, not frame time, so it has no budget. Needs a GPU; CI never runs it. |
| `just server` | Builds and runs the Sync server from this checkout on `127.0.0.1:8470`, with its config and database in `target/server/`. It logs sign-in codes instead of mailing them. |
| `just server-image` | Builds the Sync server's Docker image, `concierge-server:dev`, the way the `server-v<version>` workflow does. |
| `just server-test` | Linux: the NixOS module's VM test. Needs KVM; signs up over SMTP, signs a second Machine in, runs the admin commands. `check` and CI never run it. |

A local build of Ensemblr uses checkout-specific scratch places outside
`~/Ensemblr` and the `ensemblr-local` keyring service (ADR 0218).
Developer builds protect the installed app's places and keyring service.
Ensemblr has one id, `dev.ensemblr.app`.

`.ensemblr/settings.toml` wires these into Ensemblr: `just setup` runs in
every new workspace, and the run scripts are `check` (the default), `test`,
`signoff`, `app`, `mac-check`, `mac-signoff`, `linux-check`, `linux-signoff`,
`release-check`, `release` and `release-publish`. Each is
`nix develop -c just <recipe>`, so the same line works on Linux and macOS
under any login shell. The file's `[infisical]` block links the "Apple
Developer Secrets" project, so Ensemblr hands the Apple secrets to every
run script, terminal and compute-queue job of a Workspace whose link the
user approved, though never to an agent Session's own shell (ADR 0217); the
release recipes need none (ADR 0221). Keep platform logic in the justfile, never in `settings.toml`.

CI (`.github/workflows/ci.yml`) compiles nothing (ADR 0019). It runs
`nix develop -c just ci` on Linux for every pull request and every push to
`master`. The gates that build run on your machine in `just check`;
`just signoff` runs it and marks the commit on GitHub. A new gate goes in
`just check`, and in `just ci` too if it compiles nothing; never give CI its
own list of steps.

Releases build on GitHub from a tag (ADR 0221). `just release` checks HEAD and
pushes `v<version>`, which runs `.github/workflows/release.yml`. It checks the
version, ancestry on `master` and both signoffs, builds both Mac architectures and both AppImages,
and signs and notarizes the Mac bundles on fresh runners. It checks the
macOS 14 minimum from the binaries, smoke-tests the DMGs, update zips and
AppImages, signs the updates with minisign, writes and verifies the feed
documents and `SHA256SUMS`, and leaves a draft with 23 assets and the notes from
`docs/releases/v<version>.md`. The user approves `just release-publish` after
the draft has been checked. Re-run failed jobs to replace an incomplete draft.
ADR 0221 covers re-tagging a fixed commit.

The GitHub environment `release` admits only `v*` tags and holds the signing
secrets copied from Infisical. Cargo builds run on separate VMs from signing.
Admin-only GitHub rulesets protect the release tags and the `release` branch.
A branch named `ci/release-dry-run/**` runs with read-only tokens and no secrets,
signs ad hoc, skips notarization and skips creating the release. Every
third-party action is pinned to a commit SHA. Bump `version` in `Cargo.toml`
for each release. Both apps ask each user once for a star on GitHub; to have a
release ask everybody again, raise `ROUND` in
`crates/ensemblr-ui/src/star_invite.rs` by one (ADR 0286), and only when the
user asks for it.

The Sync server is the exception (ADR 0070). Pushing a `server-v<version>`
tag runs `.github/workflows/server-release.yml`, which builds
`packaging/server/Dockerfile` and pushes the image to the GitHub Container
Registry. The tagged commit needs a passing `just check (Linux)` status
(`just signoff`), and the tag has to match `version` in
`crates/ensemblr-server/Cargo.toml`, which the server keeps apart from the
app's. The crate is `ensemblr-server`; its binary, image, NixOS module and
paths are still `concierge-server` until the cutover.

Nix flakes only see files git knows about. After creating a file, `git add`
it (staging is enough) or `nix develop` won't see it.

Working on a Mac? Verify Linux changes with `just linux-check`. It runs on
BigTasty (`ssh bigtasty`, override with `ENSEMBLR_LINUX_HOST`), the always-on
home server; Whopper is often asleep, so don't use it. Work there only in
`~/ensemblr-ci/run-XXXXXXXX/`, never in `~/Ensemblr`, and delete the folder
when you are done (`just linux-clean`; the recipes do it unless `KEEP=1`). Never
restart a service or install anything system-wide on BigTasty, and keep to one
heavy build at a time. Docker and Nix are there for your use.

Working on Linux? Verify macOS changes with `just mac-check`. It targets the
Mac at `10.24.24.6` (override with `CONCIERGE_MAC_HOST`), which has Nix and
Xcode installed.

## Gates

Each command checks and changes no file. Rows with `local` run on this
machine, through Ensemblr's compute queue; rows with `CI` run in the repo's
own CI. The three together are `just check`.

| Gate | Command | Where |
| --- | --- | --- |
| ci | `nix develop -c just ci` | local, CI |
| lint | `nix develop -c just clippy doctor` | local |
| test | `nix develop -c just test` | local |

## Layout

```
Cargo.toml                 virtual workspace for both apps: shared package fields, deps, lints
crates/                    shared ensemblr-* crates, Apache-2.0:
  ensemblr-base/           the domain types both apps share: ids, Harness, Model, Thinking level, Access level, Grants, host patterns, the build's identity and update policy (`UpdatePolicy`, `PackageManager`), and small pure rules both apps need: lowercase hex, by-text path cleanup, how an app was installed, the `@` popup's scorer, error chains, sizes, code fences, where a link in a sentence ends and the serde adapters for values written as text (ADR 0102, 0127, 0218)
  ensemblr-event/          a replicated log's mechanics: event ids, the HLC, Subjects, blob hashes, the envelope, the codec framework (ADR 0011, 0073, 0074, 0117)
  ensemblr-log/            the log in SQLite: migrations, own and other Machines' events, Subject reads, late-event rebuilds (ADR 0073, 0117)
  ensemblr-harness/        what every Harness shares: the event model, the backend and session traits, the process plumbing (ADR 0087)
  ensemblr-claude/         drives the user's `claude` CLI over stream-json (ADR 0001)
  ensemblr-codex/          drives the user's `codex app-server`, as a Claude Code-shaped session (ADR 0087)
  ensemblr-pi/             drives the user's `pi --mode rpc`, as a Claude Code-shaped session (ADR 0089)
  ensemblr-muse/           drives the user's `muse serve` over MSP and holds its two-hook gate (ADR 0324)
  ensemblr-sandbox/        OS sandbox per Access level, its proxy and init (ADR 0004, 0016-0018, 0055)
  ensemblr-dictation/      dictation: PipeWire or Core Audio capture, the models' download, transcribe.cpp (ADR 0027, 0142, 0289)
  ensemblr-ui/             the look both apps share: theme and fonts, icons, window frame and blur, Claude's Markdown, small parts (ADR 0102, 0104)
  ensemblr-update/         what each daemon runs to update its app: the feed (Ensemblr 0.2's shape, written by the `ensemblr-feed` bin), the release pick, minisign and designated-requirement checks, the swap and its rollback, and the gate new work enters by (ADR 0220, 0269)
  ensemblr-update-client/  both desktop apps' local update subscriptions, restart approval, and Quit deferral (ADR 0220)
  ensemblr-lang/           the languages both UIs speak: the one on screen, the system's, each crate's Fluent catalogue and its test (ADR 0212)
  ensemblr-fake-harness/   a Harness that plays scripts, for the bench and tests: no tokens spent (ADR 0108)
  ensemblr-host/           what any of our processes does with the machine it runs on: private files and folders, staged files and their sweep, replacing a file in one durable step, the log set-up and log file, noticing that it slept, and on Linux the notification transport and a private bus for its tests
  ensemblr-desktop/        what keeps an app in reach with no window open: the tray, open at login, the single instance, and replacing a file whole (ADR 0105)
  ensemblr-runtime/        the UIs' handle on the tokio runtime their client runs on, which GPUI awaits
  ensemblr-socket/         what both daemon sockets share: instance locks, private listeners, the server pump, the frame, a client's connection and both clients' update operations, and the tasks a stopping daemon drops (ADR 0012, 0204, 0267, 0273)
  ensemblr-bridge/         the Ensemblr Bridge's wire: Ensemblr's control file and the operations only its Bridge token calls (ADR 0112, 0124)
  ensemblr-secrets/        where an app keeps its users' secrets: the OS keyring, a weaker file store, memory for tests (ADR 0125)
  ensemblr-crypto/         end-to-end encryption of events, blobs and Published copies (ADR 0098)
  ensemblr-media/          the pictures answers show, as a daemon reaches them: local reach, public-only fetch, the cache (ADR 0132)
  ensemblr-chart/          the chart a fenced `chart` block draws: a small Vega-Lite subset parsed, laid out and written down, no GPUI, no I/O (ADR 0132)
  ensemblr-sync/           daemon <-> Sync server wire types, and a daemon's client (ADR 0065, 0070)
  ensemblr-server/         Concierge's Sync server (Ensemblr left it, ADR 0189): Accounts, Machines, the log, blobs, turn leases, its CLI `concierge-server` (ADR 0065, 0070, 0073-0078)
apps/ensemblr/
  GLOSSARY.md              Ensemblr's domain language
  bench/scripts/           the fake Harness's scripts, written by hand (ADR 0108)
  schemas/                 config.json's and settings.toml's JSON schemas, copied from Ensemblr 0.2 (ADR 0107)
  crates/                  Ensemblr's own ensemblr-* crates, Apache-2.0:
    ensemblr-core/         the domain from its GLOSSARY.md, settings.toml, config.json and the places; no I/O (ADR 0106, 0107)
    ensemblr-protocol/     daemon <-> client wire types, internal (ADR 0105, 0115)
    ensemblr-client/       the client the app and the CLI use (ADR 0105)
    ensemblr-daemon/       the headless daemon: Projects, Workspaces, git, the watcher (ADR 0105, 0108, 0189)
    ensemblr-terminal/     the daemon's terminals: a PTY and an alacritty_terminal grid each, and frames of the rows that changed (ADR 0114)
    ensemblr-linear/       Linear's client: OAuth with PKCE, GraphQL and uploads (ADR 0103)
    ensemblr-infisical/    Infisical's client: Universal Auth, projects and secrets over its REST API (ADR 0103)
    ensemblr-policy/       the one gate on agent tool calls, the shell classifiers and the per-turn preamble, pure (ADR 0121)
    ensemblr-control/      the control layer: the MCP tools and `/invoke` ops as one table, and who may call which (ADR 0111, 0122, 0270), and both bundled plugins, the factory's in `assets/factory/` (ADR 0284)
    ensemblr-fleet/        the Fleet's connection: preamble, Noise handshake, the adapter carrying the protocol through it, the merge of a Fleet's list (ADR 0192)
    ensemblr-cli/          `ensemblr`, the terminal client
    ensemblr-app/          the GPUI app for Linux and macOS, a thin client of the daemon (ADR 0105, 0116, 0119)
    ensemblr-bench/        `just bench`: ADR 0108's scenario against the daemon, measured against its budgets
apps/concierge/crates/     Concierge's crates, Apache-2.0:
  concierge-core/          domain model from GLOSSARY.md, re-exporting ensemblr-base's types; no I/O, no platform code
  concierge-event/         Concierge's events and their JSON form, on ensemblr-event (ADR 0011, 0070)
  concierge-computer-use/  Computer use's tools, MCP server and backends (ADR 0008, 0022, 0069)
  concierge-store/         SQLite history + full-text search, its log on ensemblr-log (ADR 0007)
  concierge-protocol/      daemon <-> client wire types, internal (ADR 0003, 0012)
  concierge-published/     the page of a Published copy, rendered on the Machine (ADR 0095, 0098)
  concierge-share/         the macOS Share extension: has macOS open what is shared in the Concierge.app around it (ADR 0292)
  concierge-client/        the client both UIs use (ADR 0003)
  concierge-daemon/        the headless daemon, its dev systemd unit and launchd agent (ADR 0003)
  concierge-cli/           `concierge`, the terminal client (ADR 0003)
  concierge-app/           the GPUI app for Linux and macOS (ADR 0005, 0063)
scripts/                   the crate boundary check and its test fixtures (ADR 0102)
nix/                       dev shell, rust-doctor, the Concierge package and its home-manager module
packaging/linux/           desktop entries, icon and file manager menus the Linux packages install
packaging/appimage/        both apps' AppRun, build and smoke scripts; the desktop entries they pack are in packaging/linux/ (ADR 0024)
packaging/macos/           the Mac app's Info.plist and its bundle, sign, DMG and notarize scripts (ADR 0067)
integrations/              KDE's Share menu plugin and the browser extension (ADR 0039)
docs/adr/                  architecture decision records, one sequence for both apps
docs/plan/                 Concierge's implementation phases, mirrored in Linear
docs/plan/ensemblr/        Ensemblr's implementation phases, mirrored in Linear
install.sh                 installs either app, or Ensemblr without its app, from the last release on any x86-64 Linux; served from `master`, so a change reaches users when it merges (ADR 0318)
CONTRIBUTING.md            how to build from source, and the repository's layout for contributors
LICENSE-APACHE             the license of the whole repository
```

Most crates are still empty stubs whose doc comment states what they own. Put
code in the crate whose doc comment covers it. If none does, add a crate
instead of stretching one.

## Architecture rules

These come from Concierge's ADRs and are easy to break by accident.
Ensemblr's own rules are in its ADRs, from 0102 on, and its plan's
`README.md`.

- Work an update or an idle restart must not cut off enters through `ensemblr_update::daemon::Updates::admit`, which returns a guard to hold until the daemon's own count shows the work (ADR 0269).
- A daemon task that keeps no handle and can hold the daemon's state across an `await` is spawned through `ensemblr_socket::tasks::Tasks`, not `tokio::spawn`, so that shutdown can drop it (ADR 0273).
- Concierge saves a message from Ensemblr in its store before it acknowledges it, and that entry alone says whether the id was seen before (ADR 0302).
- Ensemblr's own messages to a Concierge Task and its agents' go through the one Bridge mailbox (ADR 0306).
- The two apps update apart: a new field on the Bridge's results is additive and defaulted, and its requests never get a new key (ADR 0302).
- Behaviour belongs in the daemon. The UIs only present what it tells them.
  If both UIs would need the same logic, it goes in Rust (ADR 0002, 0003).
- The app reaches the daemon only through `concierge-client`. Only
  `concierge-daemon` and `concierge-client` depend on `concierge-protocol`.
- Only `ensemblr-claude` parses `claude` stream-json. Concierge never passes
  `--bare` or anything else that narrows where Claude Code reads settings
  (ADR 0001); Ensemblr may narrow them only through
  `SpawnSettings::setting_sources`, and passes `None` until it decides to
  (ADR 0104).
- Only `ensemblr-codex` reads Codex's app-server messages; it turns them
  into `ensemblr-harness`'s `Event`s, so the daemon has one event model
  (ADR 0087). A Task's Harness can change only until its first message
  (ADR 0088).
- Only `ensemblr-pi` reads Pi's RPC messages; it turns them into
  `ensemblr-harness`'s `Event`s (ADR 0089). Mistral, Gemini, local models and
  every other provider come through Pi; never add a Harness for one. Muse Code
  is the one exception: a program whose plan no other Harness can reach, with
  ADR 0110's whole list (ADR 0324).
- Only `ensemblr-muse` reads MSP, Muse's protocol, and both of Muse's hooks
  live there. No Muse Session takes a message until its process has proven
  both hooks; the account and model probes never send a turn. Every Muse
  process gets a private `XDG_DATA_HOME` (ADR 0324).
- Never read, store or proxy Claude, Codex, Pi or Muse credentials (ADR 0001,
  0087, 0089, 0324).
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
- What a level reaches is described once, in `ensemblr-sandbox`'s `Reach`.
  Both the OS sandbox and Claude Code's deny rules come from it; don't build
  either from a list of its own.
- Only `ensemblr-terminal` uses `portable-pty` and `alacritty_terminal`, and
  every terminal and setup and run script starts through the
  daemon's `terminals` module, never through `spawn::command`, whose quieting
  variables mustn't reach a terminal (ADR 0114).
- The Shared memory switch is a row in Ensemblr's store, not a setting. A launch reads it through `ensemblr-daemon`'s `memory::on`; the Memory list and the Fleet's exchange read it through `memory::switch::current`. Everything about a running Harness process reads `SpawnSettings::native_memory`, which its launch settled (ADR 0318).
- Every agent tool call, on every Harness, goes through `ensemblr_policy::gate`
  in the daemon (ADR 0121): Plan Mode, Read only, AFK and the compute queue
  have no other enforcer, and it also refuses a Harness CLI (`codex exec`,
  `claude -p`, `pi -p`, `muse exec`, `muse serve`, `muse acp`, `muse attach`) launched from an agent's shell: agents start other
  agents only as Ensemblr Sessions (ADR 0235). Never turn on a Harness's
  own plan mode, and never answer a tool call without asking the gate.
- Every start of an Ensemblr automation, a pickup's single creation included, asks `permit` in the daemon's `automation` module, and nothing else allows one. An earlier check of the approval or of the repository's Automations Machine may only skip a start (ADR 0275, 0276, 0316).
- A pickup's records and issue sources, the limit, the Fleet's default and per-repository selections and what a run is charged to are stored without raising the store's `user_version`, which would cost the release its rollback (ADR 0275, 0316).
- Everything an agent starts carries the `ENSEMBLR_AGENT` mark (the daemon's
  `agent_mark`): its Harness, and the terminals, scripts and queue jobs a
  control call starts. Both daemon sockets turn away a process with this
  daemon's mark (ADR 0237). A new path that starts a process for an agent
  sets the mark; one the user starts doesn't.

## Rust conventions

- Edition 2024, resolver 3. Every crate inherits `version`, `edition`,
  `rust-version`, `authors` and `publish` from the workspace, sets its
  `license` (`Apache-2.0`, see the table above) and sets
  `[lints] workspace = true`. The one exception is `ensemblr-server`,
  which sets its own `version` because it releases on `server-v<version>`
  tags (ADR 0070).
- New crates go on their side: Concierge's in
  `apps/concierge/crates/concierge-<name>/`, Ensemblr's in
  `apps/ensemblr/crates/ensemblr-<name>/`, shared ones in
  `crates/ensemblr-<name>/`. The first crate in `apps/ensemblr/crates/`
  adds its glob to the workspace's `members`, and its directory to the
  sources of `nix/concierge.nix` and `nix/concierge-server.nix`, which need
  every member's manifest, as `crates/` already is. Declare
  every dependency, internal or third-party, once in
  `[workspace.dependencies]`; crates use `name.workspace = true`.
- Lints: Clippy `pedantic`, `unsafe_code` denied, `unwrap`/`expect` warned
  outside tests. Fix the code first. If a lint is wrong for one site, use
  `#[expect(lint, reason = "...")]`, never a bare `#[allow]`. rust-doctor
  has no comment that silences one finding: fix the code, or turn a rule off
  in `rust-doctor.toml` with the reason. The rust-doctor skill
  (`.agents/skills/rust-doctor/`) explains its findings and how to fix them.
- Errors: libraries return typed errors; never panic on bad input or I/O.
- `EVENT_FORMAT` and the stores' migration and projection versions decide whether a daemon update can roll back.
- Platform code lives in `#[cfg(target_os = "linux")]` and
  `#[cfg(target_os = "macos")]` modules behind one shared API, with
  platform-only dependencies under `[target.'cfg(...)'.dependencies]`. The
  workspace must build on both. In `concierge-app`, each platform concern
  (tray, hotkey, single instance and so on) is a module with `linux` and
  `macos` submodules behind one API (ADR 0063).
- GPUI comes from crates.io: `gpui-kit` (named `gpui` in the workspace) and
  `gpui-component`, both pinned with `=` to releases built on the same
  `gpui-pre` snapshot of a Zed commit (ADR 0005, 0015). Bump them together,
  never with a plain `cargo update`.
- `docs/gpui.md` lists the GPUI and gpui-component quirks found so far
  (window frame, shadows, blur on KWin, theme keys, sizes). Read it before
  changing how the app looks, and add to it when you find another.
- Before adding or reworking a screen, dialog or pane in either app, read
  `docs/new-screens.md`.
- `ensemblr-ui` holds the look both apps share: the theme and the bundled
  fonts (`theme::init`, `theme::init_with` for Ensemblr's look), the icons
  (`assets::Assets`), the window frame and the blur behind translucent
  chrome, the title band (`title_bar`), the content panel and raised
  controls (`chrome`), the clock views read (`clock`), Claude's Markdown and
  small parts (ADR 0119). A
  view that knows Tasks, Projects, Grants or the Quick panel stays in
  `concierge-app`, which reaches the shared modules as
  `crate::ui::{assets, markdown, theme, window_frame}` and
  `crate::ui::parts`. Snapshot tests open their headless app with
  `ensemblr_ui::snapshots::headless()` (feature `test-support`).
- Every word a UI draws comes from its crate's catalogue,
  `locales/<code>/*.ftl` in `ensemblr-app`, `concierge-app` and
  `ensemblr-ui`, named by a literal id through `msg`, `tr` or `tr_with`,
  in all eleven languages (ADR 0212). Each crate's `catalogue_tests` fails
  on a missing language, message or variable; the `check_catalogue`
  example of `ensemblr-lang` runs the same check without building an app.
  Never glue a sentence from two messages or change a message's case in
  code. Text for agents, git, GitHub, Linear, logs and the CLIs stays
  English, and no agent is told which language to answer in.
- Every date and time a UI shows comes from `ensemblr_ui::clock`, which writes
  it the way the system does (ADR 0261). The words around it come from the
  catalogue. A source scan in each app fails on one formatted by hand.
- Every dialog in both apps is a view that implements
  `ensemblr_ui::dialog::Dialog`, or a `dialog::confirm` question (ADR 0266).
  The module draws its title and footer and owns Enter, first focus, the
  running submit and closing; a source scan fails on the library's own open,
  close and `on_ok` calls.
- Every tooltip in both apps is `ensemblr_ui::tooltip`'s: `.tip(..)` on
  any interactive element, a `Button` included, with `Tip::code` for a
  command or a path. A `Button`'s own `.tooltip(..)` and gpui-component's
  `Tooltip` have no width limit and run off the window; a source scan in
  each app fails on them.
- Every button with the refresh icon in both apps is
  `ensemblr_ui::refresh::Refresh`, whose own icon turns from the click until
  the work it started ends; pass it the state that says so (a request on its
  way, an Environment connecting). A plain `Button` with `RefreshCw` never
  turns, and `.loading(..)` swaps the icon for a spinner; a source scan in
  each app fails on both.
- Every terminal command in both apps is in `ensemblr_ui::commands`' command
  box (`parts::command_chip`, its Copy icon inside), a one-time code in its
  code box (`code_chip`), what a program printed in `output_box`; prose never
  holds a command, a flag or a path in mono, and a row's Install or Sign-in
  buttons share one line of prose saying where it happens; a second choice's
  button says only how it differs ("Use Homebrew"). A text "Copy command" button, or a
  mono face set by hand in a Fix view, fails the `hand_rolled_commands` scan
  in each app. The module doc states the four levels.
- The app keeps behaviour out of its views: `model` holds plain data
  folded from the daemon's answers, `state` holds the GPUI entities that keep
  it current, `ui` renders them. View-model tests use `#[gpui::test]`.
- Ensemblr's Main window embeds each region, and the chat tabs each of their
  parts, as a `.cached` view (`main_window::region`): a view that shows
  something must notify itself when it changes.
- Ensemblr's command table is one table per phase, each in its own file and
  one line in `command::TABLES`; read the commands through `command::all()`,
  never one table alone.
- Tests: unit tests in a `#[cfg(test)] mod tests` beside the code, integration
  tests in the crate's own `tests/`. Name tests after the behaviour they
  check. A test waits for the event it is about, never for time,
  and a wait's deadline, which only guards against a hang, is the shared
  `PATIENCE` of its crate's test support. A product time limit a busy machine
  can run into is a `Config` field the test support raises.
- Cargo links one binary per file in `tests/`, and each daemon-sized one is
  hundreds of megabytes. Both daemons, both CLIs, `ensemblr-protocol` and
  `concierge-store` have one, `tests/it/`: a new test file goes there with a
  `mod` line in `tests/it/main.rs`, and what tests share goes in
  `tests/it/support/` (`common/` in `concierge-store`). Filter by module,
  `-E 'test(/^triggers::/)'`, and run them with nextest, which gives each
  test its own process.
- `Cargo.lock` is committed. Release builds keep `overflow-checks` on.
- The macOS app ships with a Developer ID, the hardened runtime and no App
  Sandbox (ADR 0010); `just bundle` builds it (ADR 0067). Local builds sign
  ad hoc. The minimum is macOS 14 (ADR 0219). The
  bundle ID is `dev.ensemblr.concierge`, the app id the Linux app uses too
  (ADR 0216).

## Git

- Conventional Commits: `feat:`, `fix:`, `refactor:`, `docs:`, `test:`,
  `chore:`, `perf:`, `ci:`.
- Never commit generated files: `target/`.

## Conventions

- `.env.example` lists every environment variable a person sets for a run, a
  test, a check or a release. Secrets come from Ensemblr or CI variables,
  never from a file.
- A dev server a run script starts binds `${ENSEMBLR_PORT:-<framework default>}`.

## Factory

This repo follows the repo contract of Ensemblr's factory: pack
`gpui-desktop`, base branch `master`. Issues come from GitHub and from the
Linear team PS, projects Ensemblr and Concierge.

| File | Holds |
| --- | --- |
| `.ensemblr-factory/verify.md` | the verify checklist and the visual matrix |
| `.ensemblr/settings.toml` | setup and run scripts, the automations with their ready markers, the tracker scope |
| `.out-of-scope/<slug>.md` | one rejected idea per file; read before proposing one |

Where the pack's guide (`PACK.md` and its job files) differs, this repo wins:

- Every command runs as `nix develop -c just <recipe>`. There is no
  `scripts/dev.sh`.
- Captures come from `just ui-snapshots-fast`, on Linux and on macOS. There is
  no `scripts/capture.sh` and no driver.
- The run script `app` starts Concierge. Ensemblr's app is
  `just ensemblr-app`.

A `.out-of-scope/` file:

```markdown
# <Title of the rejected idea>

**Decision:** <one sentence>
**Why:**
- <reason>
**Rejected in:** <item ref or pull request>
```
