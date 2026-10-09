# The development shell: `nix develop`, or `direnv allow` with the repository's
# `.envrc`.
#
# Linux gets a C toolchain and the native libraries GPUI links or dlopens.
# macOS gets no C toolchain from Nix at all: Swift, xcodebuild and the linker
# cargo calls all come from the user's Xcode, which Nix cannot provide.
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
  gh,
  just,
  nixfmt,
  # Linux
  bubblewrap,
  cmake,
  dbus,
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
  # macOS
  periphery,
  swiftlint,
  xcodegen,
}:

let
  tools = [
    rust-doctor
    cargo-nextest
    cargo-deny
    # `just signoff` posts its result to GitHub with it (ADR 0019).
    gh
    just
    nixfmt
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
      # `concierge-linux`'s D-Bus tests run a private `dbus-daemon`.
      dbus
      # Sets LIBCLANG_PATH and BINDGEN_EXTRA_CLANG_ARGS for the PipeWire
      # bindings that Computer use's screen capture builds (ADR 0022), and
      # for whisper.cpp's, which dictation builds (ADR 0027).
      rustPlatform.bindgenHook
      # whisper-rs-sys builds whisper.cpp from source with CMake.
      cmake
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
      periphery
      swiftlint
      xcodegen
    ];
    # The Rust toolchain goes on PATH here rather than in `packages`: as a
    # package, rust-overlay propagates Nix's clang wrapper, libiconv and
    # NIX_LDFLAGS, and Rust binaries would then link dylibs from /nix/store
    # that a shipped .app cannot load.
    #
    # Then point every Apple tool at a full Xcode. Keep a DEVELOPER_DIR the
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
