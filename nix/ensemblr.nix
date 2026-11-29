# Ensemblr for Linux: the release-channel daemon, CLI and GPUI app, with the
# daemon's systemd user unit, desktop entry and icon sizes.
#
# `headless = true` is the package for a server with no display (ADR 0193):
# the daemon and the CLI and its systemd user unit, with no GPUI app, no GPUI
# libraries, no desktop entry and no icons. Dictation's PipeWire and
# whisper.cpp stay: they are the daemon's.
{
  lib,
  stdenv,
  rustPlatform,
  pkg-config,
  cmake,
  desktop-file-utils,
  fontconfig,
  freetype,
  libglvnd,
  libx11,
  libxcb,
  libxkbcommon,
  pipewire,
  vulkan-loader,
  wayland,
  gitCommit ? null,
  buildDate ? null,
  headless ? false,
}:

let
  cargoPackages = [
    "ensemblr-daemon"
    "ensemblr-cli"
  ]
  ++ lib.optional (!headless) "ensemblr-app";
  programs = [
    "ensemblr-daemon"
    "ensemblr"
  ];
  gpuiRuntimeLibraries = [
    libglvnd
    libx11
    libxcb
    libxkbcommon
    vulkan-loader
    wayland
  ];
  appId = "dev.soldunov.ensemblr";

  # Cargo loads every workspace member's manifest before it chooses the three
  # packages above. Keep Concierge's manifests available for that resolution,
  # but never put its proprietary source in Ensemblr's public build source.
  conciergeManifests = lib.fileset.fileFilter (
    file: file.type == "regular" && file.name == "Cargo.toml"
  ) ../apps/concierge/crates;
in
rustPlatform.buildRustPackage {
  pname = if headless then "ensemblr-headless" else "ensemblr";
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../.cargo
      conciergeManifests
      ../apps/ensemblr/crates
      ../apps/ensemblr/schemas
      ../crates
      ../vendor
      ../apps/ensemblr/crates/ensemblr-daemon/systemd/ensemblr-daemon.service
      ../packaging/linux/dev.soldunov.ensemblr.desktop
      ../packaging/linux/ensemblr-icons
      ../LICENSE-APACHE
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  cargoBuildFlags = lib.concatMap (name: [
    "-p"
    name
  ]) cargoPackages;

  # `just check` runs the tests. The package build has no session bus or GPU.
  doCheck = false;
  strictDeps = true;

  # The filtered source keeps Concierge's manifests but omits their targets.
  # Empty targets let Cargo load those unselected workspace members without
  # bringing proprietary code into the derivation.
  postPatch = ''
    while IFS= read -r manifest; do
      crate=$(dirname "$manifest")
      mkdir -p "$crate/src"
      : > "$crate/src/lib.rs"
      : > "$crate/src/main.rs"
    done < <(find apps/concierge/crates -name Cargo.toml -type f -print)
  '';

  # Nothing installed may retain the compilers through an embedded path.
  disallowedRequisites = [
    rustPlatform.rust.rustc
    rustPlatform.rust.cargo
    stdenv.cc
    stdenv.cc.cc
  ];

  env = {
    ENSEMBLR_BUILD_CHANNEL = "release";
    ENSEMBLR_BUILD_PACKAGE_MANAGER = "nix";
  }
  // lib.optionalAttrs (gitCommit != null) { ENSEMBLR_GIT_COMMIT = gitCommit; }
  // lib.optionalAttrs (buildDate != null) { ENSEMBLR_BUILD_DATE = buildDate; };

  nativeBuildInputs = [
    pkg-config
  ]
  ++ lib.optional (!headless) desktop-file-utils
  ++ [
    # Dictation's PipeWire and whisper.cpp bindings (ADR 0027).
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
    # Dictation's microphone, in the daemon and the app.
    pipewire
  ]
  ++ lib.optionals (!headless) gpuiRuntimeLibraries;

  postInstall = ''
    install -Dm644 apps/ensemblr/crates/ensemblr-daemon/systemd/ensemblr-daemon.service \
      $out/lib/systemd/user/ensemblr-daemon.service
    substituteInPlace $out/lib/systemd/user/ensemblr-daemon.service \
      --replace-fail @daemon@ $out/bin/ensemblr-daemon
  ''
  + lib.optionalString (!headless) ''
    install -Dm644 packaging/linux/${appId}.desktop \
      $out/share/applications/${appId}.desktop
    substituteInPlace $out/share/applications/${appId}.desktop \
      --replace-fail Exec=ensemblr-app Exec=$out/bin/ensemblr-app
    # Raster sizes only: the brand draws the small sizes by hand (the
    # two-line e fitted to whole pixels up to 64, a solid e at 16), which
    # one scalable icon can't (ADR 0137, 0213).
    for size in 16 24 32 48 64 128 256 512; do
      install -Dm644 packaging/linux/ensemblr-icons/$size.png \
        $out/share/icons/hicolor/''${size}x''${size}/apps/${appId}.png
    done
  '';

  postFixup = lib.optionalString (!headless) ''
    patchelf --add-rpath ${lib.makeLibraryPath gpuiRuntimeLibraries} \
      $out/bin/ensemblr-app
  '';

  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck

    for program in ${lib.escapeShellArgs programs}; do
      version=$($out/bin/$program --version)
      normalized=$(printf '%s' "$version" | tr '[:upper:]' '[:lower:]')
      case "$normalized" in
        *release*nix*) ;;
        *) echo "$program did not report Release channel and Nix ownership: $version" >&2; exit 1 ;;
      esac
    done
    grep -qx "ExecStart=$out/bin/ensemblr-daemon" \
      $out/lib/systemd/user/ensemblr-daemon.service
  ''
  + (
    if headless then
      ''
        test ! -e $out/bin/ensemblr-app
        test ! -e $out/share/applications
        test ! -e $out/share/icons
      ''
    else
      ''
        test -x $out/bin/ensemblr-app
        desktop-file-validate $out/share/applications/${appId}.desktop
        grep -qx "Exec=$out/bin/ensemblr-app" \
          $out/share/applications/${appId}.desktop
        test ! -e $out/share/applications/ensemblr.desktop
      ''
  )
  + ''

    # Only manifests and the empty Cargo target stubs made in postPatch may
    # exist on Concierge's private side of this public build.
    unexpected=$(find apps/concierge/crates -type f \
      ! -name Cargo.toml ! -empty -print -quit)
    test -z "$unexpected"

    runHook postInstallCheck
  '';

  meta = {
    description = "Run coding agents in isolated workspaces";
    homepage = "https://github.com/ensemblr-hq/ensemblr-next";
    license = lib.licenses.asl20;
    platforms = lib.platforms.linux;
    mainProgram = if headless then "ensemblr" else "ensemblr-app";
    # Ensemblr 0.2 keeps `bin/ensemblr` while both packages are installed.
    # Its priority 5 binary wins the temporary collision during cutover.
    priority = 6;
  };
}
