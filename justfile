# Concierge task runner. Run inside the Nix dev shell; `just` lists the
# recipes this platform has. Swift recipes exist only on macOS.

# --norc: Nix's bash reads /etc/bashrc even non-interactively under SSH.
set shell := ["bash", "--norc", "-euo", "pipefail", "-c"]

macos := justfile_directory() / "macos"
swift_sources := "Concierge Packages"
derived_data := justfile_directory() / "target" / "xcode"
mac_app := derived_data / "Build/Products/Debug/Concierge.app"
nix_files := "flake.nix nix/*.nix"
mac_host := env("CONCIERGE_MAC_HOST", "10.24.24.6")
mac_dir := "/tmp/concierge"

default:
    @just --list

# Ensemblr's setup script runs this in every new workspace.
# Allow .envrc, fetch crates and, on macOS, generate the Xcode project.
setup:
    if command -v direnv >/dev/null; then direnv allow; fi
    cargo fetch --locked
    {{ if os() == "macos" { "just xcodeproj" } else { "true" } }}

# Every gate, as CI runs it. The Swift half only runs on macOS.
check: nix-fmt-check rust-check
    {{ if os() == "macos" { "just swift-check" } else { "true" } }}

# Format Nix, Rust and, on macOS, Swift.
fmt:
    nixfmt {{ nix_files }}
    cargo fmt --all
    {{ if os() == "macos" { "just swift-fmt" } else { "true" } }}

nix-fmt-check:
    nixfmt --check {{ nix_files }}

# Build and start this platform's UI: GPUI on Linux, the SwiftUI app on macOS.
app:
    {{ if os() == "macos" { "just mac-app" } else { "cargo run -p concierge-linux" } }}

# Needs a GPU, so `check` and CI never run it.
# Render the Main window's states, light and dark, to target/ui-snapshots/.
[linux]
ui-snapshots:
    cargo nextest run -p concierge-linux --locked --run-ignored ignored-only

# --- Rust -------------------------------------------------------------------

# Rust formatting, lints, rust-doctor, cargo-deny and tests.
rust-check: rust-fmt-check clippy doctor deny test

rust-fmt-check:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# rust-doctor's scan of the whole workspace; any warning fails it.
doctor *args:
    rust-doctor . --yes {{ args }}

deny:
    cargo deny check

test:
    cargo nextest run --workspace --locked --no-tests=pass
    cargo test --workspace --locked --doc

# Uses the real API on your account, so `check` and CI never run it.
# Smoke-test concierge-claude against the installed, logged-in claude.
test-live-claude:
    CONCIERGE_LIVE_CLAUDE=1 cargo nextest run -p concierge-claude --locked --test live --no-capture

# --- Swift (macOS only) -----------------------------------------------------

# Swift formatting, SwiftLint, a build of the app and Periphery.
[macos]
swift-check: swift-fmt-check swiftlint mac-build periphery

# Regenerate macos/Concierge.xcodeproj from macos/project.yml.
[macos]
xcodeproj:
    cd {{ macos }} && xcodegen generate --quiet

# Open the generated project in Xcode.
[macos]
xcode: xcodeproj
    open {{ macos }}/Concierge.xcodeproj

[macos]
swift-fmt:
    cd {{ macos }} && xcrun swift-format format --in-place --recursive --parallel {{ swift_sources }}

[macos]
swift-fmt-check:
    cd {{ macos }} && xcrun swift-format lint --strict --recursive --parallel {{ swift_sources }}

[macos]
swiftlint:
    cd {{ macos }} && swiftlint lint --strict --quiet

# Debug build of the app, signed ad hoc, into target/xcode.
[macos]
mac-build: xcodeproj
    xcodebuild -project {{ macos }}/Concierge.xcodeproj -scheme Concierge -configuration Debug \
        -destination "platform=macOS,arch=$(uname -m)" -derivedDataPath {{ derived_data }} -quiet build

# Runs in the foreground: output shows here, and stopping the recipe quits it.
# Build the app and run it.
[macos]
mac-app: mac-build
    {{ mac_app }}/Contents/MacOS/Concierge

[macos]
periphery: xcodeproj
    cd {{ macos }} && periphery scan --quiet

# --- Daemon and CLI ---------------------------------------------------------

# Talk to the running daemon: `just concierge chat "hello"`.
[positional-arguments]
concierge *args:
    cargo run --quiet -p concierge-cli -- "$@"

# Runs this checkout's debug build; `just daemon-logs` follows it.
# Build the daemon and (re)start it as a systemd user unit.
[linux]
daemon-start:
    cargo build -p concierge-daemon -p concierge-sandbox --bins
    mkdir -p "{{ config_directory() }}/systemd/user"
    sed "s|@daemon@|{{ justfile_directory() }}/target/debug/concierge-daemon|" \
        crates/concierge-daemon/systemd/concierge-daemon.service \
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

# --- Remote Mac (from Linux) ------------------------------------------------

# CONCIERGE_MAC_HOST picks the Mac; it needs Nix and Xcode.
# Copy this checkout to a Mac and run `just check` there.
[linux]
mac-check:
    rsync -a --delete --filter=':- .gitignore' --exclude=.git ./ {{ mac_host }}:{{ mac_dir }}/
    ssh {{ mac_host }} "bash -lc 'cd {{ mac_dir }} && (test -d .git || git init -q) && git add -A && /nix/var/nix/profiles/default/bin/nix develop -c just check'"
