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
    curl --proto '=https' --tlsv1.2 --fail --silent --show-error https://sh.rustup.rs |
        sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
    # shellcheck source=/dev/null
    . "$HOME/.cargo/env"
fi

# With no argument, rustup installs the toolchain rust-toolchain.toml names.
cd "$(dirname "$0")/../.."
rustup toolchain install
