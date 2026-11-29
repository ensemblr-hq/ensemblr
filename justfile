# Concierge task runner. Run inside the Nix dev shell; `just` lists the
# recipes this platform has.

# --norc: Nix's bash reads /etc/bashrc even non-interactively under SSH.
set shell := ["bash", "--norc", "-euo", "pipefail", "-c"]

nix_files := "flake.nix nix/*.nix"
mac_host := env("CONCIERGE_MAC_HOST", "10.24.24.6")
# One folder on the Mac per worktree, so two worktrees' copies never mix.
mac_dir := "/tmp/concierge-" + file_name(justfile_directory())
linux_host := env("ENSEMBLR_LINUX_HOST", "bigtasty")
# Relative to the host's home; one folder per worktree, so two worktrees' copies never mix.
linux_dir := "ensemblr-ci"
linux_name := file_name(justfile_directory())
platform := if os() == "macos" { "macOS" } else { "Linux" }

default:
    @just --list

# Ensemblr's setup script runs this in every new workspace.
# Allow .envrc and fetch crates.
setup:
    if command -v direnv >/dev/null; then direnv allow; fi
    cargo fetch --locked

# CI runs only the gates that compile nothing (ADR 0019). This runs them all,
# and `just signoff` reports it to the pull request.
# Every gate.
check: nix-fmt-check flake-check boundaries ensemblr-macos-packaging-test concierge-macos-packaging-test rust-check

# CI runs this, and nothing else, on every push.
# The gates that compile nothing: Nix and Rust formatting, the flake's
# evaluation, the crate boundaries, cargo-deny.
ci: nix-fmt-check flake-check boundaries ensemblr-macos-packaging-test concierge-macos-packaging-test rust-fmt-check deny

# ADR 0102: nothing in crates/ or apps/ensemblr/ may depend on Concierge's
# crates, nor anything in crates/ on Ensemblr's own, and each crate's license
# says its side. Its test runs first, on fixtures.
# Check the crate boundaries and the licenses.
boundaries:
    scripts/tests/check-crate-boundaries.sh
    scripts/check-crate-boundaries.sh

# Shell-only contract for Ensemblr's two macOS channels, both artifact
# architectures and its place in the release. It runs on Linux too, so CI catches packaging drift.
ensemblr-macos-packaging-test:
    packaging/macos/tests/ensemblr.sh

# Shell-only contract for Concierge's Mac bundle: the hardened runtime, and
# the Apple Events entitlement and usage string Tasks need (ADR 0182).
concierge-macos-packaging-test:
    packaging/macos/tests/concierge.sh

# Vouches for HEAD as GitHub has it, so it refuses uncommitted or unpushed
# work, and checks a detached worktree of that commit, not this live one
# (ADR 0171). Its target directory is its own, never this checkout's: cargo
# judges a crate fresh by mtime, so a build of an edit here could pass for the
# commit's. The escape tests must run a real sandbox, not skip. A failing run
# marks the commit failing, so an earlier pass doesn't stand.
# Run `just check` on HEAD and post it to GitHub as `just check (<platform>)`.
signoff: require-pushed
    #!/usr/bin/env bash
    set -euo pipefail
    sha=$(git rev-parse HEAD)
    export CONCIERGE_REQUIRE_SANDBOX=1
    # `ensemblr daemon pipe`'s tests need a real `sshd`, not a skip.
    export ENSEMBLR_REQUIRE_SSHD=1
    export CARGO_TARGET_DIR="{{ justfile_directory() }}/target/signoff"
    state=success result=Passed
    scripts/at-commit.sh "$sha" just check || { state=failure result=Failed; }
    gh api --method POST "repos/{owner}/{repo}/statuses/$sha" --silent \
        -f state="$state" -f context="just check ({{ platform }})" \
        -f description="$result on $(uname -n)"
    echo "signoff: marked $sha as $state for just check ({{ platform }})"
    [ "$state" = success ]

# A signoff names a commit, so the tree has to be that commit, and GitHub has
# to have it to show the status.
[private]
require-pushed:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "$(git status --porcelain)" ]; then
        echo "signoff: commit or stash your changes first" >&2
        exit 1
    fi
    sha=$(git rev-parse HEAD)
    if ! gh api "repos/{owner}/{repo}/commits/$sha" --silent; then
        echo "signoff: push $sha first; GitHub can only mark a commit it has" >&2
        exit 1
    fi

# Format Nix and Rust.
fmt:
    nixfmt {{ nix_files }}
    cargo fmt --all

nix-fmt-check:
    nixfmt --check {{ nix_files }}

# Builds nothing: evaluates every output of every system the flake has, so a
# slip in the macOS dev shell fails on Linux too, and checks the home-manager
# module.
# Evaluate the flake for every system: packages, dev shells, home-manager module.
flake-check:
    nix flake check --no-build --all-systems

# Release build of every Linux binary, the unit, desktop entry and icon.
# Build the Nix package into ./result, as the flake's users get it.
[linux]
package:
    nix build .#concierge -L

# Release-channel Ensemblr from the flake, including the daemon, CLI, app,
# systemd unit, desktop entry and icon.
# Build the Nix package into ./result, as Ensemblr's NixOS users get it.
[linux]
ensemblr-package:
    nix build .#ensemblr -L

# Build and start the app.
app:
    cargo run -p concierge-app

# Runs outside the dev shell, on Ubuntu 24.04 only: the release workflow runs
# it (ADR 0024). Anywhere else, use `just appimage-docker`.
# Build the AppImage into target/appimage/.
[linux]
appimage:
    packaging/appimage/build.sh concierge

# Ensemblr's own, built with ENSEMBLR_BUILD_CHANNEL=release so it updates
# itself; its daemon, CLI and app share one AppImage (ADR 0024, 0219).
# Build target/appimage/Ensemblr-<version>-x86_64.AppImage.
[linux]
ensemblr-appimage:
    packaging/appimage/build.sh ensemblr

# Starts the AppImage in a clean ubuntu:24.04 container under Xvfb: the app
# stays up for 20 s, the CLI prints its version and the daemon starts. Needs
# Docker and a built AppImage; the release workflow runs it too.
# Smoke-test Concierge's AppImage.
[linux]
appimage-smoke:
    packaging/appimage/smoke.sh concierge

# Smoke-test Ensemblr's AppImage, as `just appimage-smoke` does Concierge's.
[linux]
ensemblr-appimage-smoke:
    packaging/appimage/smoke.sh ensemblr

# Crates and the Rust toolchain stay in two Docker volumes between runs, and
# what the build writes is handed back to you: target/appimage is made as you
# first, so a fresh checkout's target/ isn't root's. The base is pinned by digest,
# as packaging/server/Dockerfile's are, so a release starts from the image its
# commit names; bump it from `docker buildx imagetools inspect ubuntu:24.04`.
# Build the AppImage in an ubuntu:24.04 container, as the release does.
[linux]
appimage-docker:
    mkdir -p "{{ justfile_directory() }}/target/appimage"
    docker run --rm --volume "{{ justfile_directory() }}:/src" --workdir /src \
        --volume concierge-appimage-cargo:/root/.cargo \
        --volume concierge-appimage-rustup:/root/.rustup \
        --env OWNER="$(id -u):$(id -g)" \
        --env CONCIERGE_GIT_COMMIT --env CONCIERGE_BUILD_DATE \
        ubuntu:24.04@sha256:73b999393d07f2bf65a40373778a44dc9a6d54ad7718d29247d8ff9413c4d6a8 \
        bash -c 'trap "chown -R \$OWNER target/appimage" EXIT; \
            packaging/appimage/build-deps.sh && packaging/appimage/build.sh concierge'

# The same container and volumes as `just appimage-docker`; the release passes
# ENSEMBLR_GIT_COMMIT and ENSEMBLR_BUILD_DATE in, as git can't read its
# worktree there.
# Build Ensemblr's AppImage in an ubuntu:24.04 container, as the release does.
[linux]
ensemblr-appimage-docker:
    mkdir -p "{{ justfile_directory() }}/target/appimage"
    docker run --rm --volume "{{ justfile_directory() }}:/src" --workdir /src \
        --volume concierge-appimage-cargo:/root/.cargo \
        --volume concierge-appimage-rustup:/root/.rustup \
        --env OWNER="$(id -u):$(id -g)" \
        --env ENSEMBLR_GIT_COMMIT --env ENSEMBLR_BUILD_DATE \
        ubuntu:24.04@sha256:73b999393d07f2bf65a40373778a44dc9a6d54ad7718d29247d8ff9413c4d6a8 \
        bash -c 'trap "chown -R \$OWNER target/appimage" EXIT; \
            packaging/appimage/build-deps.sh && packaging/appimage/build.sh ensemblr'

# Signs ad hoc unless APPLE_SIGNING_IDENTITY names a Developer ID
# certificate (ADR 0067).
# Build target/macos/Concierge.app from release binaries and sign it.
[macos]
bundle:
    packaging/macos/bundle.sh
    packaging/macos/sign.sh

# Packs the app as it is: `just bundle` first, and for a release notarize it
# too. Signed when APPLE_SIGNING_IDENTITY is set.
# Pack target/macos/Concierge.app into a DMG.
[macos]
dmg:
    packaging/macos/dmg.sh

# Needs an App Store Connect API key in APPLE_API_KEY_PATH, APPLE_API_KEY_ID
# and APPLE_API_ISSUER, or a keychain profile in CONCIERGE_NOTARY_PROFILE.
# Notarize the app or the DMG and staple the ticket to it.
[macos]
notarize file:
    packaging/macos/notarize.sh "{{ file }}"

# ENSEMBLR_BUILD_CHANNEL selects release or dev; dev is never released. The
# default is release. ARCH is native, arm64 or x64.
# Build and sign one Ensemblr app bundle.
[macos]
ensemblr-bundle arch="native":
    ENSEMBLR_MAC_ARCH="{{ arch }}" packaging/macos/ensemblr-bundle.sh
    ENSEMBLR_MAC_ARCH="{{ arch }}" packaging/macos/ensemblr-sign.sh

# Pack the signed Ensemblr app as its architecture-specific DMG.
[macos]
ensemblr-dmg arch="native":
    ENSEMBLR_MAC_ARCH="{{ arch }}" packaging/macos/ensemblr-dmg.sh

# Pack the signed, and for release already notarized, Ensemblr app as ZIP.
[macos]
ensemblr-zip arch="native":
    ENSEMBLR_MAC_ARCH="{{ arch }}" packaging/macos/ensemblr-zip.sh

# Uses the existing APPLE_API_KEY_* or CONCIERGE_NOTARY_PROFILE credential
# interface. Notarize the app before making its ZIP, and notarize the DMG.
[macos]
ensemblr-notarize file:
    packaging/macos/ensemblr-notarize.sh "{{ file }}"

# Build the signed app, DMG and ZIP for one architecture. Developer ID builds
# notarize and staple the app and DMG through the existing credential interface.
[macos]
ensemblr-macos-artifacts arch="native":
    ENSEMBLR_MAC_ARCH="{{ arch }}" packaging/macos/ensemblr-artifacts.sh

# Needs a GPU, so `check` and CI never run it. Linux renders Concierge and
# Ensemblr; macOS renders Ensemblr through the main-thread runner AppKit needs.
# Every scene is rendered twice and compared.
ui-snapshots:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ "$(uname -s)" == "Darwin" ]]; then
        cargo run -p concierge-app --locked --features ui-snapshots -- --ui-snapshots
        cargo run -p ensemblr-app --locked --features ui-snapshots -- --ui-snapshots
    else
        cargo nextest run -p concierge-app -p ensemblr-app --locked --run-ignored ignored-only \
            -E 'test(render_the_concierge_app) | test(render_the_ensemblr_app)'
    fi

# `ui-snapshots`, faster: each shot rendered once (no determinism check), the
# run split across UI_SNAPSHOTS_JOBS processes of one build (default: half the
# cores). `app` is concierge, ensemblr or all. Takes ENSEMBLR_SCENES,
# ENSEMBLR_PACK, CONCIERGE_SCENES and UI_SNAPSHOTS_ONLY; a shot that fails is
# listed at the end, the rest rendered regardless.
ui-snapshots-fast app="all":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ app }}" in
        all) apps=(concierge ensemblr) ;;
        concierge | ensemblr) apps=("{{ app }}") ;;
        *) echo "app is concierge, ensemblr or all, not {{ app }}" >&2; exit 2 ;;
    esac
    # One build per app, as `cargo run -p` makes it: built together, their
    # features would unify and change what each binary draws.
    for app in "${apps[@]}"; do
        cargo build -p "$app-app" --locked --features ui-snapshots
    done
    export UI_SNAPSHOTS_ONCE="${UI_SNAPSHOTS_ONCE:-1}" UI_SNAPSHOTS_JOBS="${UI_SNAPSHOTS_JOBS:-auto}"
    status=0
    for app in "${apps[@]}"; do
        "${CARGO_TARGET_DIR:-target}/debug/$app-app" --ui-snapshots || status=$?
    done
    exit "$status"

# --- Rust -------------------------------------------------------------------

# Rust formatting, lints, rust-doctor, cargo-deny and tests.
rust-check: rust-fmt-check clippy doctor deny test

rust-fmt-check:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo clippy -p ensemblr-app --all-targets --locked --features bench -- -D warnings
    cargo clippy -p ensemblr-app --all-targets --locked --features ui-snapshots -- -D warnings
    cargo clippy -p concierge-app --all-targets --locked --features ui-snapshots -- -D warnings

# rust-doctor's scan of the whole workspace; any warning fails it.
doctor *args:
    rust-doctor . --yes {{ args }}

deny:
    cargo deny check

test:
    cargo nextest run --workspace --locked --no-tests=pass
    cargo test --workspace --locked --doc

coverage_crates := "concierge-core ensemblr-base ensemblr-harness ensemblr-claude concierge-store ensemblr-sandbox ensemblr-event ensemblr-log"

# The release gate (phase 12) holds these crates to 80% of their lines. Runs
# their own tests once, instrumented, in target/llvm-cov-target, then reports
# each crate apart from the rest; `check` and CI never run it. Arguments go
# to every report, e.g. `just coverage --show-missing-lines`.
# Report the line coverage of the release gate's crates; under 80% fails.
coverage *args:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo llvm-cov clean --workspace
    cargo llvm-cov nextest --no-report --locked --no-tests=pass \
        $(printf -- '-p %s ' {{ coverage_crates }})
    status=0
    for crate in {{ coverage_crates }}; do
        others=$(basename -a apps/concierge/crates/*/ crates/*/ | grep -vx "$crate" | paste -sd '|' -)
        echo "coverage: $crate"
        cargo llvm-cov report --ignore-filename-regex "crates/($others)/" \
            --fail-under-lines 80 {{ args }} || status=1
    done
    exit "$status"

# Uses the real API on your account, so `check` and CI never run it.
# Smoke-test ensemblr-claude against the installed, logged-in claude.
test-live-claude:
    CONCIERGE_LIVE_CLAUDE=1 cargo nextest run -p ensemblr-claude --locked --test live --no-capture

# Uses the real API on your account, so `check` and CI never run it.
# Smoke-test ensemblr-codex against the installed, signed-in codex.
test-live-codex:
    CONCIERGE_LIVE_CODEX=1 cargo nextest run -p ensemblr-codex --locked --test live --no-capture

# Uses the real API on your account, so `check` and CI never run it.
# Smoke-test ensemblr-pi against the installed pi and its providers, then a
# real pi inside a Pi Task's sandbox, then a Sandboxed Pi Task through the
# daemon. CONCIERGE_LIVE_PI_MODEL picks the model as <provider>/<id>.
test-live-pi:
    CONCIERGE_LIVE_PI=1 cargo nextest run -p ensemblr-pi --locked --test live --no-capture
    CONCIERGE_LIVE_PI=1 cargo nextest run -p ensemblr-sandbox --locked --test live_pi --no-capture
    cargo build -p ensemblr-sandbox --locked --bin concierge-sandbox-init
    CONCIERGE_LIVE_PI=1 cargo nextest run -p concierge-daemon --locked --test live_pi --no-capture

# Needs a microphone and downloads the speech model, so `check` and CI never
# run it. Record five seconds of speech and transcribe it with whisper.cpp.
[linux]
test-live-dictation:
    CONCIERGE_LIVE_DICTATION=1 cargo nextest run -p ensemblr-dictation --locked --test live --no-capture

# Reads the desktop's clipboard, so `check` and CI never run it. Copy some
# files in a file manager, then run it to see what Ctrl+V in the composer
# would attach, read from the compositor and from the X server.
[linux]
test-live-clipboard:
    CONCIERGE_LIVE_CLIPBOARD=1 cargo nextest run -p concierge-app --locked --no-capture the_desktops_clipboard_lists_the_copied_files

# Takes screenshots, moves the pointer, and arms the kill switch and presses
# its keys, so `check` and CI never run it. The terminal needs Screen & System
# Audio Recording and Accessibility; macOS asks the first time. Press
# Control-Option-Shift-Escape while it waits to see the kill switch fire.
[macos]
test-live-computer-use:
    CONCIERGE_LIVE_COMPUTER_USE=1 cargo nextest run -p concierge-computer-use --locked --test live --no-capture

# --- Daemon and CLI ---------------------------------------------------------

# Talk to the running daemon: `just concierge chat "hello"`.
[positional-arguments]
concierge *args:
    cargo run --quiet -p concierge-cli -- "$@"

# Runs this checkout's debug build; `just daemon-logs` follows it.
# Build the daemon and (re)start it as a systemd user unit.
[linux]
daemon-start:
    cargo build -p concierge-daemon -p ensemblr-sandbox -p concierge-computer-use -p concierge-cli --bins
    mkdir -p "{{ config_directory() }}/systemd/user"
    sed -e "s|@daemon@|{{ justfile_directory() }}/target/debug/concierge-daemon|" \
        -e "s|^Description=.*|& (development build)|" \
        -e "/^\[Service\]/a Environment=CONCIERGE_LOG=info,concierge_daemon=debug" \
        apps/concierge/crates/concierge-daemon/systemd/concierge-daemon.service \
        > "{{ config_directory() }}/systemd/user/concierge-daemon.service"
    systemctl --user daemon-reload
    systemctl --user restart concierge-daemon.service

# Stop the daemon's systemd user unit.
[linux]
daemon-stop:
    systemctl --user stop concierge-daemon.service

# Follow the daemon's log in the journal.
[linux]
daemon-logs:
    journalctl --user --unit concierge-daemon.service --follow

launchd_label := "dev.ensemblr.concierge.daemon"
launch_agent := home_directory() / "Library/LaunchAgents" / (launchd_label + ".plist")
daemon_log := home_directory() / "Library/Logs/Concierge/daemon.log"

# Runs this checkout's debug build; `just daemon-logs` follows it.
# Build the daemon and (re)start it as a launchd agent.
[macos]
daemon-start:
    cargo build -p concierge-daemon -p ensemblr-sandbox -p concierge-computer-use -p concierge-cli --bins
    mkdir -p "$(dirname "{{ launch_agent }}")"
    sed -e "s|@daemon@|{{ justfile_directory() }}/target/debug/concierge-daemon|" \
        apps/concierge/crates/concierge-daemon/launchd/{{ launchd_label }}.plist > "{{ launch_agent }}"
    plutil -insert EnvironmentVariables.CONCIERGE_LOG -string "info,concierge_daemon=debug" "{{ launch_agent }}"
    plutil -lint -s "{{ launch_agent }}"
    if launchctl print "gui/$(id -u)/{{ launchd_label }}" >/dev/null 2>&1; then \
        launchctl bootout "gui/$(id -u)/{{ launchd_label }}"; \
    fi
    launchctl bootstrap "gui/$(id -u)" "{{ launch_agent }}"

# Removing the plist keeps it from starting again at the next login.
# Stop the daemon's launchd agent and remove it.
[macos]
daemon-stop:
    if launchctl print "gui/$(id -u)/{{ launchd_label }}" >/dev/null 2>&1; then \
        launchctl bootout "gui/$(id -u)/{{ launchd_label }}"; \
    fi
    rm -f "{{ launch_agent }}"

# Follow the daemon's log.
[macos]
daemon-logs:
    tail -F "{{ daemon_log }}"

# --- Ensemblr's daemon and CLI (phase 4) ------------------------------------

# Starts the daemon when no socket answers. ENSEMBLR_NEXT_DIRS moves every
# place under one directory (ADR 0106).
# Talk to Ensemblr's daemon: `just ensemblr project list`.
[positional-arguments]
ensemblr *args:
    cargo run --quiet -p ensemblr-cli -- "$@"

# Runs this checkout's debug build; `journalctl --user --unit
# ensemblr-next-daemon.service` follows it. The macOS agent waits for phase 18.
# Build Ensemblr's daemon and (re)start it as a systemd user unit.
[linux]
ensemblr-daemon-start:
    cargo build -p ensemblr-daemon -p ensemblr-cli --bins
    mkdir -p "{{ config_directory() }}/systemd/user"
    sed -e "s|@daemon@|{{ justfile_directory() }}/target/debug/ensemblr-daemon|" \
        -e "s|^Description=.*|& (development build)|" \
        apps/ensemblr/crates/ensemblr-daemon/systemd/ensemblr-next-daemon.service \
        > "{{ config_directory() }}/systemd/user/ensemblr-next-daemon.service"
    systemctl --user daemon-reload
    systemctl --user restart ensemblr-next-daemon.service

# Stop Ensemblr's daemon's systemd user unit.
[linux]
ensemblr-daemon-stop:
    systemctl --user stop ensemblr-next-daemon.service

# --- Ensemblr's live Harness tests (phase 6) --------------------------------

# Uses the real API on your account, so `check` and CI never run it. Its
# places and Project are temporary; ENSEMBLR_LIVE_CLAUDE_MODEL picks the
# model, haiku by default.
# Smoke-test Ensemblr's daemon against the installed, logged-in claude.
ensemblr-test-live-claude:
    ENSEMBLR_LIVE_CLAUDE=1 cargo nextest run -p ensemblr-daemon --locked --test live_claude --test modes_live --run-ignored only --no-capture

# Uses your ChatGPT account, so `check` and CI never run it.
# ENSEMBLR_LIVE_CODEX_MODEL picks the model, Codex's default otherwise.
# Smoke-test Ensemblr's daemon against the installed, signed-in codex.
ensemblr-test-live-codex:
    ENSEMBLR_LIVE_CODEX=1 cargo nextest run -p ensemblr-daemon --locked --test live_codex --test modes_live --run-ignored only --no-capture

# Uses a Pi provider's account, so `check` and CI never run it.
# ENSEMBLR_LIVE_PI_MODEL names the model as <provider>/<id>; it is required.
# Smoke-test Ensemblr's daemon against the installed pi.
ensemblr-test-live-pi:
    ENSEMBLR_LIVE_PI=1 cargo nextest run -p ensemblr-daemon --locked --test live_pi --test modes_live --run-ignored only --no-capture

# Pushes to and merges in a real GitHub repository, so `check` and CI never
# run it. ENSEMBLR_LIVE_GH_REPO names a scratch repository you own
# (owner/name); it is required, and the installed gh must be signed in.
# Push, open, check and squash-merge a pull request with the real gh.
ensemblr-test-live-gh:
    cargo nextest run -p ensemblr-daemon --locked --test review_live_gh --run-ignored only --no-capture

# --- Ensemblr's bench (phase 5, ADR 0108) -----------------------------------

# ADR 0108's 50-agent scenario against a release build of the daemon, on the
# fake Harness, in a temporary root under /var/tmp, and the app in a real
# window on this desktop (keep it visible). Writes target/bench/report.json and
# report.md. Needs a quiet machine and a graphical session, so `check` and CI
# never run it. Arguments go to ensemblr-bench: `just bench --keep`.
# Run the 50-agent benchmark; fails on a missed budget.
[positional-arguments]
bench *args:
    cargo build --release --locked -p ensemblr-daemon -p ensemblr-cli -p ensemblr-bench --bins
    cargo build --release --locked -p ensemblr-app --features bench
    target/release/ensemblr-bench --daemon target/release/ensemblr-daemon \
        --app target/release/ensemblr-app \
        --scripts "{{ justfile_directory() }}/apps/ensemblr/bench/scripts" "$@"

# A 30-minute load after a 5-minute warm-up, then the app plays a minute of use
# again and again for about 36 minutes. Needs a quiet machine, so `check` and
# CI never run it.
# Run the benchmark for 30 minutes; fails if the daemon's or the app's RSS grows over 5%.
[positional-arguments]
bench-soak *args:
    just bench --soak "$@"

# perf records the daemon for 20 s of the load, cargo-flamegraph draws it; the
# build is release with line tables (`[profile.profiling]`). Needs a quiet
# machine, so `check` and CI never run it.
# Run the benchmark and draw the daemon under load to target/bench/flamegraph.svg.
[linux]
[positional-arguments]
bench-profile *args:
    cargo build --profile profiling --locked -p ensemblr-daemon -p ensemblr-bench --bins
    target/profiling/ensemblr-bench --daemon target/profiling/ensemblr-daemon \
        --scripts "{{ justfile_directory() }}/apps/ensemblr/bench/scripts" \
        --flamegraph target/bench/flamegraph.svg "$@"

# Offscreen there is no vsync, present or compositor, so this is a regression
# guard with no budget. Needs a GPU, so `check` and CI never run it.
# Print the CPU cost of Window::draw for every Ensemblr scene, offscreen.
[linux]
bench-app-headless:
    cargo nextest run -p ensemblr-app --release --locked --run-ignored ignored-only \
        -E 'test(offscreen_draw_cost)' --no-capture

# --- Sync server (ADR 0065) -------------------------------------------------

# Listens on 127.0.0.1:8470 and logs the sign-in codes it would mail instead of
# sending them: the code is in the server's log, at warn level. Its config and
# database are in target/server/; the config is written once, so edit it there.
# Sign-ups are open to every domain.
# Build and run the Sync server from this checkout.
server:
    #!/usr/bin/env bash
    set -euo pipefail
    dir="{{ justfile_directory() }}/target/server"
    mkdir -p "$dir"
    if [ ! -f "$dir/config.toml" ]; then
        cat > "$dir/config.toml" <<EOF
    listen = "127.0.0.1:8470"
    database = "$dir/concierge.db"

    [accounts]
    sign_ups = true
    allowed_domains = []

    [mail]
    transport = "log"
    EOF
    fi
    exec cargo run -p ensemblr-server --bin concierge-server -- serve --config "$dir/config.toml"

# The image the `server-v<version>` release workflow publishes, built the same
# way. Needs Docker; mount a config to run it (packaging/server/README.md).
# Build the Sync server's Docker image as concierge-server:dev.
server-image:
    docker build -f packaging/server/Dockerfile -t concierge-server:dev .

# Boots a NixOS VM, so it needs KVM, and builds the server first. It signs up
# over SMTP, signs a second Machine in and runs the admin commands. `check`
# and CI never run it.
# Run the NixOS module's VM test.
[linux]
server-test:
    nix build .#checks.{{ arch() }}-linux.concierge-server-nixos -L

# --- Remote Mac (from Linux) ------------------------------------------------

# CONCIERGE_MAC_HOST picks the Mac; it needs Nix and Xcode. A
# CONCIERGE_REQUIRE_SANDBOX and ENSEMBLR_REQUIRE_SSHD set here go with it.
# Copy this checkout to a Mac and run `just check` there.
[linux]
mac-check: (mac-check-tree "." mac_dir)

# Copies the tree at `src` to the Mac's folder `dir` and runs `just check`
# there.
[linux]
[private]
mac-check-tree src dir:
    rsync -a --delete --filter=':- .gitignore' --exclude=.git {{ src }}/ {{ mac_host }}:{{ dir }}/
    ssh {{ mac_host }} "bash -lc 'cd {{ dir }} && (test -d .git || git init -q) && git add -A && ${CONCIERGE_REQUIRE_SANDBOX:+CONCIERGE_REQUIRE_SANDBOX=1} ${ENSEMBLR_REQUIRE_SSHD:+ENSEMBLR_REQUIRE_SSHD=1} /nix/var/nix/profiles/default/bin/nix develop -c just check'"

# `just signoff` for the Mac, from here: the Mac checks a detached worktree
# of a clean, pushed HEAD, in a folder of that commit's own, so neither this
# worktree's edits nor another worktree's `mac-check` reach what it vouches
# for (ADR 0171). This machine posts the status. The escape tests must run a
# real Seatbelt sandbox, not skip.
# Run `just check` on the Mac and post it to GitHub as `just check (macOS)`.
[linux]
mac-signoff: require-pushed
    #!/usr/bin/env bash
    set -euo pipefail
    sha=$(git rev-parse HEAD)
    dir=/tmp/concierge-signoff-$sha
    # The copy and its target dir take many GB; drop them, pass or fail.
    trap 'ssh {{ mac_host }} "rm -rf $dir" || echo "mac-signoff: could not remove {{ mac_host }}:$dir" >&2' EXIT
    state=success result=Passed
    CONCIERGE_REQUIRE_SANDBOX=1 ENSEMBLR_REQUIRE_SSHD=1 scripts/at-commit.sh "$sha" \
        just mac-check-tree . "$dir" || { state=failure result=Failed; }
    gh api --method POST "repos/{owner}/{repo}/statuses/$sha" --silent \
        -f state="$state" -f context="just check (macOS)" \
        -f description="$result on {{ mac_host }} over SSH"
    echo "mac-signoff: marked $sha as $state for just check (macOS)"
    [ "$state" = success ]

# Needs a logged-in GUI session on the Mac that lets SSH capture the screen;
# without one `screencapture` fails, and that goes in ASSUMPTIONS.md.
# Capture Ensemblr's menu bar and screen on the Mac into docs/plan/ensemblr/design/mac/.
[linux]
mac-ui-capture:
    #!/usr/bin/env bash
    set -euo pipefail
    rsync -a --delete --filter=':- .gitignore' --exclude=.git ./ {{ mac_host }}:{{ mac_dir }}/
    ssh {{ mac_host }} "bash -lc 'cd {{ mac_dir }} && (test -d .git || git init -q) && git add -A && /nix/var/nix/profiles/default/bin/nix develop -c cargo build --release --locked -p ensemblr-daemon -p ensemblr-app'"
    ssh {{ mac_host }} bash -s <<'EOF'
    set -euo pipefail
    out={{ mac_dir }}/target/mac-ui-capture
    rm -rf "$out" && mkdir -p "$out/root"
    bin={{ mac_dir }}/target/release
    clean="env -u ENSEMBLR_CONTROL_URL -u ENSEMBLR_CONTROL_TOKEN ENSEMBLR_NEXT_DIRS=$out/root"
    launchctl asuser "$(id -u)" $clean "$bin/ensemblr-daemon" >"$out/daemon.log" 2>&1 &
    sleep 2
    launchctl asuser "$(id -u)" $clean "$bin/ensemblr-app" >"$out/app.log" 2>&1 &
    sleep 6
    screencapture -x "$out/screen.png"
    screencapture -x -R 0,0,1728,40 "$out/menu-bar.png"
    pkill -f "$bin/ensemblr-app" || true
    pkill -f "$bin/ensemblr-daemon" || true
    EOF
    mkdir -p docs/plan/ensemblr/design/mac
    scp "{{ mac_host }}:{{ mac_dir }}/target/mac-ui-capture/*.png" docs/plan/ensemblr/design/mac/

# --- Remote Linux (from a Mac) ----------------------------------------------

# ENSEMBLR_LINUX_HOST picks the machine (BigTasty by default, `ssh bigtasty`);
# it needs Nix. Work happens in ~/ensemblr-ci/<worktree>/ there, never in
# ~/Ensemblr. Afterwards its `target/` is always removed, and the folder with
# it unless KEEP=1 (the sources stay, for a retry). Whopper
# is often asleep, so it isn't the default. Nothing on the host is restarted
# or installed. A CONCIERGE_REQUIRE_SANDBOX and ENSEMBLR_REQUIRE_SSHD set here
# go with it.
# Copy this checkout to the Linux host and run `just check` there.
[macos]
linux-check:
    #!/usr/bin/env bash
    set -euo pipefail
    dir="{{ linux_dir }}/{{ linux_name }}"
    trap 'just linux-remove "$dir" "${KEEP-}"' EXIT
    just linux-check-tree . "$dir"

# The host's disk is shared with a media server, so `target/` always goes, and
# the whole folder with it unless `keep` is set.
[macos]
[private]
linux-remove dir keep="":
    ssh -o BatchMode=yes {{ linux_host }} "rm -rf {{ dir }}/target{{ if keep == "" { " " + dir } else { "" } }}" || echo "linux: could not remove {{ linux_host }}:{{ dir }}" >&2

# Copies the tree at `src` to the host's folder `dir`, a fresh git repository
# so the flake sees every file, and runs `just check` there.
[macos]
[private]
linux-check-tree src dir:
    ssh -o BatchMode=yes {{ linux_host }} "mkdir -p {{ dir }}"
    rsync -a --delete --filter=':- .gitignore' --exclude=.git --exclude=/target {{ src }}/ {{ linux_host }}:{{ dir }}/
    ssh -o BatchMode=yes {{ linux_host }} "bash -lc 'cd {{ dir }} && (test -d .git || git init -q) && git add -A && ${CONCIERGE_REQUIRE_SANDBOX:+CONCIERGE_REQUIRE_SANDBOX=1} ${ENSEMBLR_REQUIRE_SSHD:+ENSEMBLR_REQUIRE_SSHD=1} nix develop -c just check'"

# `just signoff` for Linux, from a Mac: the host checks a detached worktree of
# a clean, pushed HEAD, in a folder of that commit's own (ADR 0171). This
# machine posts the status. The escape tests must run a real bubblewrap
# sandbox, not skip.
# Run `just check` on the Linux host and post it to GitHub as `just check (Linux)`.
[macos]
linux-signoff: require-pushed
    #!/usr/bin/env bash
    set -euo pipefail
    sha=$(git rev-parse HEAD)
    dir="{{ linux_dir }}/{{ linux_name }}-signoff-$sha"
    trap 'just linux-remove "$dir" "${KEEP-}"' EXIT
    state=success result=Passed
    CONCIERGE_REQUIRE_SANDBOX=1 ENSEMBLR_REQUIRE_SSHD=1 scripts/at-commit.sh "$sha" \
        just linux-check-tree . "$dir" || { state=failure result=Failed; }
    gh api --method POST "repos/{owner}/{repo}/statuses/$sha" --silent \
        -f state="$state" -f context="just check (Linux)" \
        -f description="$result on {{ linux_host }} over SSH"
    echo "linux-signoff: marked $sha as $state for just check (Linux)"
    [ "$state" = success ]

# Removes ~/ensemblr-ci/<this worktree> and ~/ensemblr-ci/<this worktree>-signoff-*
# on the host: what `just linux-check` and `just linux-signoff` leave behind
# when KEEP=1 or a dropped connection stopped them cleaning up.
# Delete this worktree's scratch folders on the Linux host.
[macos]
linux-clean:
    ssh -o BatchMode=yes {{ linux_host }} "bash -c 'rm -rf {{ linux_dir }}/{{ linux_name }} {{ linux_dir }}/{{ linux_name }}-signoff-*'"

# --- Releases (ADR 0068) ----------------------------------------------------

# Releases Concierge and Ensemblr together at the workspace version: one tag,
# one GitHub Release, one SHA256SUMS. Needs the Apple secrets, which
# Ensemblr's `release` run script takes from Infisical, the Mac at
# CONCIERGE_MAC_HOST, and Docker. Only a pushed commit with both `just check`
# statuses and an untagged version is published.
# Build Concierge's AppImage and both apps' notarized DMGs and publish them as v<version>.
[linux]
release:
    packaging/release.sh

# Builds nothing: the secrets, the Mac's signing and notarization, the Mac's
# readiness to build both apps, and the commit's signoffs.
# Check that this commit could be released, Concierge and Ensemblr both.
[linux]
release-check:
    packaging/release.sh --check
