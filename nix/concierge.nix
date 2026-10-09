# Concierge for Linux, built from this checkout: the daemon with its sandbox
# init and its Computer use MCP server, the `concierge` CLI and the GPUI app,
# plus the daemon's systemd user unit, the desktop entries and the icon. The flake slices it into one package
# per program.
#
# It builds the revision the flake is at; there is no release channel here
# (phase 11). The AppImage is the build for everyone not on Nix.
{
  lib,
  rustPlatform,
  pkg-config,
  makeBinaryWrapper,
  cmake,
  desktop-file-utils,
  bubblewrap,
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
  # The Cargo packages whose binaries ship. `concierge-computer-use-mcp` and
  # `concierge-sandbox-init` have to sit next to the daemon's binary, which
  # finds them there.
  cargoPackages = [
    "concierge-daemon"
    "concierge-sandbox"
    "concierge-computer-use"
    "concierge-cli"
    "concierge-linux"
  ];

  # The programs that answer `--version`; the install check runs each.
  programs = [
    "concierge-daemon"
    "concierge"
    "concierge-linux"
  ];

  # GPUI opens these with dlopen at runtime, so linking alone does not put
  # them on the app's rpath.
  gpuiRuntimeLibraries = [
    libglvnd
    libx11
    libxcb
    libxkbcommon
    vulkan-loader
    wayland
  ];

  appId = "com.theswisscheese.concierge";
  # The id the daemon gives the desktop portal when it binds the Computer use
  # kill switch (ADR 0022). Its desktop entry names the daemon in the
  # desktop's shortcut settings and is hidden from menus.
  daemonAppId = "${appId}.daemon";
in
rustPlatform.buildRustPackage {
  pname = "concierge";
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;

  # Only what the build reads, so a change to the docs or the Mac app does
  # not rebuild it.
  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../.cargo
      ../crates
      ../packaging/linux
    ];
  };

  # No git dependencies (deny.toml allows none), so no output hashes.
  cargoLock.lockFile = ../Cargo.lock;

  cargoBuildFlags = lib.concatMap (name: [
    "-p"
    name
  ]) cargoPackages;

  # `just check` runs the tests; several need a session bus, bubblewrap or a
  # GPU, which the build sandbox has none of.
  doCheck = false;

  strictDeps = true;

  nativeBuildInputs = [
    pkg-config
    makeBinaryWrapper
    desktop-file-utils
    # The PipeWire bindings behind Computer use's screen capture, and
    # whisper.cpp's behind dictation (ADR 0027).
    rustPlatform.bindgenHook
    # whisper-rs-sys builds whisper.cpp with CMake from its build script.
    cmake
  ];

  # cmake's setup hook would configure the source tree as a CMake project;
  # only whisper-rs-sys's build script runs it.
  dontUseCmakeConfigure = true;

  buildInputs = [
    fontconfig
    freetype
    # The daemon links libpipewire-0.3 for Computer use's screen capture,
    # and the app for dictation's microphone.
    pipewire
  ]
  ++ gpuiRuntimeLibraries;

  postInstall = ''
    install -Dm644 crates/concierge-daemon/systemd/concierge-daemon.service \
      $out/lib/systemd/user/concierge-daemon.service
    substituteInPlace $out/lib/systemd/user/concierge-daemon.service \
      --replace-fail @daemon@ $out/bin/concierge-daemon

    install -Dm644 packaging/linux/${appId}.desktop \
      $out/share/applications/${appId}.desktop
    install -Dm644 packaging/linux/${daemonAppId}.desktop \
      $out/share/applications/${daemonAppId}.desktop
    substituteInPlace $out/share/applications/${daemonAppId}.desktop \
      --replace-fail Exec=concierge-daemon Exec=$out/bin/concierge-daemon
    install -Dm644 packaging/linux/${appId}.svg \
      $out/share/icons/hicolor/scalable/apps/${appId}.svg

    # Suffixed, so a distribution's bwrap on the login shell's PATH (with its
    # AppArmor profile, on Ubuntu) wins over this one.
    wrapProgram $out/bin/concierge-daemon \
      --suffix PATH : ${lib.makeBinPath [ bubblewrap ]}
  '';

  # After fixup, which shrinks the rpath to the libraries the binary links.
  postFixup = ''
    patchelf --add-rpath ${lib.makeLibraryPath gpuiRuntimeLibraries} \
      $out/bin/concierge-linux
  '';

  doInstallCheck = true;

  installCheckPhase = ''
    runHook preInstallCheck

    for program in ${lib.escapeShellArgs programs}; do
      $out/bin/$program --version
    done

    # The daemon finds its sandbox init next to its own executable, which is
    # the wrapped binary, not the wrapper.
    daemon=$out/bin/.concierge-daemon-wrapped
    test -x "$daemon"
    test -x "$(dirname "$daemon")/concierge-sandbox-init"
    test -x "$(dirname "$daemon")/concierge-computer-use-mcp"

    desktop-file-validate $out/share/applications/${appId}.desktop
    desktop-file-validate $out/share/applications/${daemonAppId}.desktop
    grep -qx "ExecStart=$out/bin/concierge-daemon" \
      $out/lib/systemd/user/concierge-daemon.service

    runHook postInstallCheck
  '';

  meta = {
    description = "Claude for work outside code repositories";
    homepage = "https://github.com/psoldunov/concierge";
    platforms = lib.platforms.linux;
    mainProgram = "concierge-linux";
  };
}
