# The development shell: `nix develop`, or `direnv allow` with the repository's
# `.envrc`.
#
# Linux gets a C toolchain and the native libraries GPUI links or dlopens.
# macOS gets no C toolchain from Nix at all: the linker and the SDK cargo
# uses come from the user's Xcode, which Nix cannot provide.
{
  lib,
  stdenv,
  mkShell,
  mkShellNoCC,
  rustPlatform,
  rustToolchain,
  rust-doctor,
  cargo-nextest,
  cargo-deny,
  cargo-llvm-cov,
  actionlint,
  curl,
  gh,
  jq,
  just,
  minisign,
  nixfmt,
  openssh,
  shellcheck,
  # macOS
  resvg,
  # Linux
  bubblewrap,
  cargo-flamegraph,
  cmake,
  dbus,
  perf,
  pkg-config,
  fontconfig,
  freetype,
  libglvnd,
  libx11,
  libxcb,
  libxkbcommon,
  pipewire,
  vulkan-loader,
  wayland,
}:

let
  tools = [
    rust-doctor
    cargo-nextest
    cargo-deny
    # `just coverage`, with the toolchain's llvm-tools (phase 12).
    cargo-llvm-cov
    # `just workflow-lint` checks .github/workflows with it, and with
    # shellcheck on every `run:` step (ADR 0221).
    actionlint
    shellcheck
    # Local update signing tests use this copy. The sign job installs its own
    # from Ubuntu's package repository (ADR 0221).
    minisign
    # `just signoff` posts its result to GitHub with it (ADR 0019).
    gh
    # `just boundaries` reads `cargo metadata` with it (ADR 0102).
    jq
    just
    nixfmt
    # A real `sshd` and `ssh-keygen` on loopback for `ensemblr daemon pipe`'s
    # tests, and the `ssh` the app runs (ADR 0193).
    openssh
    # The automation end-to-end test's script calls the Control server with
    # it, so it never depends on the host's `curl` or `python3`.
    curl
  ];

  # GPUI opens these with dlopen at runtime, so linking alone does not find
  # them; they also have to be on the library path.
  gpuiRuntimeLibraries = [
    libglvnd
    libx11
    libxcb
    libxkbcommon
    vulkan-loader
    wayland
  ];

  linux = mkShell {
    packages = tools ++ [
      rustToolchain
      pkg-config
      # The sandbox below Full access (ADR 0004); the escape tests run it.
      bubblewrap
      # `concierge-app`'s D-Bus tests run a private `dbus-daemon`.
      dbus
      # Sets LIBCLANG_PATH and BINDGEN_EXTRA_CLANG_ARGS for the PipeWire
      # bindings that Computer use's screen capture builds (ADR 0022), and
      # for whisper.cpp's, which dictation builds (ADR 0027).
      rustPlatform.bindgenHook
      # whisper-rs-sys builds whisper.cpp from source with CMake.
      cmake
      # `just bench-profile` records the daemon with perf and draws it with
      # cargo-flamegraph's `flamegraph` (ADR 0108).
      cargo-flamegraph
      perf
    ];
    buildInputs = [
      fontconfig
      freetype
      # Computer use's screen capture and dictation's microphone link
      # libpipewire-0.3.
      pipewire
    ]
    ++ gpuiRuntimeLibraries;
    LD_LIBRARY_PATH = lib.makeLibraryPath gpuiRuntimeLibraries;
  };

  darwin = mkShellNoCC {
    packages = tools ++ [
      # `just bundle` draws the app's icon with resvg (ADR 0067).
      resvg
      # whisper-rs-sys builds whisper.cpp from source with CMake, for
      # Ensemblr's dictation on macOS (ADR 0142). The C++ compiler is
      # Xcode's.
      cmake
    ];
    # The Rust toolchain goes on PATH here rather than in `packages`: as a
    # package, rust-overlay propagates Nix's clang wrapper, libiconv and
    # NIX_LDFLAGS, and Rust binaries would then link dylibs from /nix/store
    # that a shipped .app cannot load.
    #
    # Then point every Apple tool at an Xcode. Keep a DEVELOPER_DIR the
    # user chose (an Xcode beta, say) unless it is a Nix SDK, then fall back
    # to xcode-select, then to /Applications/Xcode.app when xcode-select names
    # the Command Line Tools, which have no xcodebuild.
    shellHook = ''
      export PATH="${rustToolchain}/bin:$PATH"

      case "''${DEVELOPER_DIR:-}" in
        "" | /nix/store/*) DEVELOPER_DIR="$(/usr/bin/xcode-select -p 2>/dev/null || true)" ;;
      esac
      case "$DEVELOPER_DIR" in
        *.app/Contents/Developer) ;;
        *) DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer ;;
      esac
      export DEVELOPER_DIR
      # Nix's darwin stdenv exports its own SDK and minimum macOS. Drop both
      # so Xcode's SDK is used and .cargo/config.toml sets the minimum.
      unset SDKROOT MACOSX_DEPLOYMENT_TARGET
      if [ ! -x "$DEVELOPER_DIR/usr/bin/xcodebuild" ]; then
        echo "concierge: no Xcode at $DEVELOPER_DIR; install Xcode 26 or later, or set DEVELOPER_DIR" >&2
      fi
    '';
  };
in
if stdenv.hostPlatform.isDarwin then darwin else linux
