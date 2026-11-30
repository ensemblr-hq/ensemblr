# Concierge for Linux, built from this checkout: the daemon with its sandbox
# init and its Computer use MCP server, the `concierge` CLI and the GPUI app,
# plus the daemon's systemd user unit, the desktop entries and the icon. The flake slices it into one package
# per program.
#
# It also carries what puts "Send to Concierge" in other apps (ADR 0039): the
# share desktop entry behind Open with, Dolphin's service menu, Nemo's
# action, Thunar's Send To entry, the script home-manager links into
# Nautilus's Scripts menu, and the browser extension's native messaging host.
#
# It builds the revision the flake is at; there is no release channel here
# (phase 11). The AppImage is the build for everyone not on Nix.
{
  lib,
  stdenv,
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
  # The commit and its day (YYYY-MM-DD) that Settings' About shows (ADR
  # 0040). The flake passes its own; left out, About says "development
  # build".
  gitCommit ? null,
  buildDate ? null,
}:

let
  # The Cargo packages whose binaries ship. `concierge-computer-use-mcp` and
  # `concierge-sandbox-init` have to sit next to the daemon's binary, which
  # finds them there.
  cargoPackages = [
    "concierge-daemon"
    "ensemblr-sandbox"
    "concierge-computer-use"
    "concierge-cli"
    "concierge-app"
  ];

  # The programs that answer `--version`; the install check runs each.
  programs = [
    "concierge-daemon"
    "concierge"
    "concierge-app"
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

  appId = "dev.ensemblr.concierge";
  # The id the daemon gives the desktop portal when it binds the Computer use
  # kill switch (ADR 0022). Its desktop entry names the daemon in the
  # desktop's shortcut settings and is hidden from menus.
  daemonAppId = "${appId}.daemon";
  # "Send to Concierge": the share desktop entry and the file managers' menus.
  shareId = "${appId}.share";
in
rustPlatform.buildRustPackage {
  pname = "concierge";
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;

  # Only what the build reads, so a change to the docs or the Mac app does
  # not rebuild it. Ensemblr's crates are there because the workspace needs
  # every member's manifest to resolve; nothing builds them.
  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../.cargo
      ../apps/concierge/crates
      ../apps/ensemblr/crates
      ../crates
      ../packaging/linux
      ../vendor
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

  # Nothing installed may keep the compilers alive: a path into the Rust
  # toolchain, such as std's sources in a panic message, would add rustc,
  # cargo and gcc to every install, about 1.1 GiB. Nix fails the build on one
  # (see `packageToolchainFor` in flake.nix).
  disallowedRequisites = [
    rustPlatform.rust.rustc
    rustPlatform.rust.cargo
    stdenv.cc
    stdenv.cc.cc
  ];

  # Both apps read the build identity from `ensemblr-base`, so this build says
  # what ensemblr.nix does: the Release channel, installed through Nix.
  env = {
    ENSEMBLR_BUILD_CHANNEL = "release";
    ENSEMBLR_BUILD_PACKAGE_MANAGER = "nix";
  }
  // lib.optionalAttrs (gitCommit != null) { CONCIERGE_GIT_COMMIT = gitCommit; }
  // lib.optionalAttrs (buildDate != null) { CONCIERGE_BUILD_DATE = buildDate; };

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
    install -Dm644 apps/concierge/crates/concierge-daemon/systemd/concierge-daemon.service \
      $out/lib/systemd/user/concierge-daemon.service
    substituteInPlace $out/lib/systemd/user/concierge-daemon.service \
      --replace-fail @daemon@ $out/bin/concierge-daemon

    install -Dm644 packaging/linux/${appId}.desktop \
      $out/share/applications/${appId}.desktop
    substituteInPlace $out/share/applications/${appId}.desktop \
      --replace-fail Exec=concierge-app Exec=$out/bin/concierge-app
    install -Dm644 packaging/linux/${daemonAppId}.desktop \
      $out/share/applications/${daemonAppId}.desktop
    substituteInPlace $out/share/applications/${daemonAppId}.desktop \
      --replace-fail Exec=concierge-daemon Exec=$out/bin/concierge-daemon
    install -Dm644 packaging/linux/${appId}.svg \
      $out/share/icons/hicolor/scalable/apps/${appId}.svg

    # Sharing from other apps (ADR 0039). The file managers' menus start the
    # app by its store path, so they work whatever PATH the file manager has.
    app=$out/bin/concierge-app
    install -Dm644 packaging/linux/${shareId}.desktop \
      $out/share/applications/${shareId}.desktop
    # Open with starts the app by its store path too: a GLib app, the OpenURI
    # portal or xdg-open may not have the profile's bin on its PATH.
    substituteInPlace $out/share/applications/${shareId}.desktop \
      --replace-fail Exec=concierge-app Exec=$app
    # KIO runs a service menu outside the system directories only when it
    # is executable, and a profile in the home directory is outside them.
    install -Dm755 packaging/linux/dolphin/${shareId}.desktop \
      $out/share/kio/servicemenus/${shareId}.desktop
    install -Dm644 packaging/linux/nemo/${shareId}.nemo_action \
      $out/share/nemo/actions/${shareId}.nemo_action
    install -Dm644 packaging/linux/thunar/${shareId}.desktop \
      $out/share/Thunar/sendto/${shareId}.desktop
    install -Dm755 "packaging/linux/nautilus/Send to Concierge" \
      "$out/share/concierge/nautilus/Send to Concierge"
    for menu in $out/share/kio/servicemenus/${shareId}.desktop \
        $out/share/nemo/actions/${shareId}.nemo_action \
        $out/share/Thunar/sendto/${shareId}.desktop \
        "$out/share/concierge/nautilus/Send to Concierge"; do
      substituteInPlace "$menu" --replace-fail "concierge-app --share" "$app --share"
    done

    # Browsers start a native messaging host with arguments of their own, so
    # the host is a program that runs `concierge browser-host` with them.
    makeBinaryWrapper $out/bin/concierge $out/libexec/concierge/browser-host \
      --add-flags browser-host

    # Suffixed, so a distribution's bwrap on the login shell's PATH (with its
    # AppArmor profile, on Ubuntu) wins over this one.
    wrapProgram $out/bin/concierge-daemon \
      --suffix PATH : ${lib.makeBinPath [ bubblewrap ]}
  '';

  # After fixup, which shrinks the rpath to the libraries the binary links.
  postFixup = ''
    patchelf --add-rpath ${lib.makeLibraryPath gpuiRuntimeLibraries} \
      $out/bin/concierge-app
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
    desktop-file-validate $out/share/applications/${shareId}.desktop
    grep -qx "Exec=$out/bin/concierge-app --share %U" \
      $out/share/applications/${shareId}.desktop
    test -x $out/share/kio/servicemenus/${shareId}.desktop
    test -x "$out/share/concierge/nautilus/Send to Concierge"
    grep -q "^Exec=$out/bin/concierge-app --share %F$" \
      $out/share/nemo/actions/${shareId}.nemo_action
    test -x $out/libexec/concierge/browser-host
    grep -qx "ExecStart=$out/bin/concierge-daemon" \
      $out/lib/systemd/user/concierge-daemon.service

    runHook postInstallCheck
  '';

  meta = {
    description = "Claude for work outside code repositories";
    homepage = "https://github.com/ensemblr-hq/ensemblr";
    platforms = lib.platforms.linux;
    mainProgram = "concierge-app";
  };
}
