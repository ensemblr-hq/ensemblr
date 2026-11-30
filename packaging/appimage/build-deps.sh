#!/usr/bin/env bash
# Installs what build.sh needs on Ubuntu 24.04 (ADR 0024): a C toolchain, the
# headers the workspace links against, and the Rust toolchain that
# rust-toolchain.toml names, through rustup. The release workflow runs it on
# GitHub's runner and `just appimage-docker` in an ubuntu:24.04 container.
# Ubuntu's `just` is too old for the justfile; the workflow installs its own.
#
# The AppImage is the one build outside Nix: a Nix-built binary loads its
# libraries from /nix/store, which other distributions don't have.
set -euo pipefail

sudo=()
if [ "$(id -u)" -ne 0 ]; then
    sudo=(sudo)
fi

packages=(
    binutils
    build-essential
    ca-certificates
    curl
    file
    pkg-config
    # GPUI: it links xcb and xkbcommon, opens Wayland and Vulkan with dlopen,
    # and its font crates build against fontconfig and freetype.
    libfontconfig-dev
    libfreetype-dev
    libvulkan-dev
    libwayland-dev
    libx11-dev
    libx11-xcb-dev
    libxcb1-dev
    libxkbcommon-dev
    libxkbcommon-x11-dev
    # Computer use's screenshots: the pipewire crate links libpipewire-0.3 and
    # runs bindgen, which needs libclang, over its headers and SPA's.
    clang
    libclang-dev
    libpipewire-0.3-dev
    libspa-0.2-dev
    # Dictation (ADR 0027): whisper-rs-sys builds whisper.cpp from source
    # with CMake and build-essential's g++, and bindgen over its headers.
    cmake
)

export DEBIAN_FRONTEND=noninteractive
"${sudo[@]}" apt-get update -q
"${sudo[@]}" apt-get install -y -q --no-install-recommends "${packages[@]}"

if ! command -v rustup >/dev/null; then
    if [ -f "$HOME/.cargo/env" ]; then
        # shellcheck source=/dev/null
        . "$HOME/.cargo/env"
    fi
fi
if ! command -v rustup >/dev/null; then
    # rustup-init itself, pinned like the tools build.sh downloads. To bump it,
    # take the version from https://static.rust-lang.org/rustup/release-stable.toml
    # and the checksum from the `.sha256` file next to the binary.
    rustup_version=1.29.1
    rustup_sha256=dda7234360b7f578ca8b0ddcb80145646fa61a67c1720a5abc7051b35c9fcb71
    # rustup reads what to be from its file name, so keep it rustup-init.
    rustup_dir=$(mktemp -d)
    rustup_init=$rustup_dir/rustup-init
    curl --proto '=https' --tlsv1.2 --fail --silent --show-error --output "$rustup_init" \
        "https://static.rust-lang.org/rustup/archive/$rustup_version/x86_64-unknown-linux-gnu/rustup-init"
    if ! echo "$rustup_sha256  $rustup_init" | sha256sum --check --quiet; then
        echo "build-deps: rustup-init $rustup_version doesn't have the pinned checksum" >&2
        exit 1
    fi
    chmod +x "$rustup_init"
    "$rustup_init" -y --no-modify-path --profile minimal --default-toolchain none
    rm -f "$rustup_init"
    rmdir "$rustup_dir"
    # shellcheck source=/dev/null
    . "$HOME/.cargo/env"
fi

# With no argument, rustup installs the toolchain rust-toolchain.toml names.
cd "$(dirname "$0")/../.."
rustup toolchain install
