# The Sync server (ADR 0065): `concierge-server` alone, built from this
# checkout. It is not part of the `concierge` package; the app's packages
# stay free of it, and `nixosModules.concierge-server` runs it.
#
# SQLite is bundled and TLS is rustls over ring, so it needs no library beyond
# the C compiler the build already has.
{
  lib,
  stdenv,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "concierge-server";
  # The server has a version of its own, apart from the app's; the
  # `server-v<version>` tag names it.
  version = (lib.importTOML ../crates/ensemblr-server/Cargo.toml).package.version;

  # What nix/concierge.nix reads, less the desktop entries. The workspace
  # needs every crate's manifest to resolve, so the whole of
  # `apps/concierge/crates`, `apps/ensemblr/crates` and `crates` stays, and a
  # change to the app's crates rebuilds the server too. `vendor` holds GPUI's
  # patched crates, which `[patch.crates-io]` resolves for any build of the
  # workspace (ADR 0167).
  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../.cargo
      ../apps/concierge/crates
      ../apps/ensemblr/crates
      ../crates
      ../vendor
    ];
  };

  # No git dependencies (deny.toml allows none), so no output hashes.
  cargoLock.lockFile = ../Cargo.lock;

  cargoBuildFlags = [
    "-p"
    "ensemblr-server"
    "--bin"
    "concierge-server"
  ];

  # `just check` runs the tests, as it does for the app (nix/concierge.nix).
  doCheck = false;

  strictDeps = true;

  # The compilers stay out of the server's closure, as they do out of the
  # app's (nix/concierge.nix): a path into the Rust toolchain would add
  # rustc, cargo and gcc to every install.
  disallowedRequisites = [
    rustPlatform.rust.rustc
    rustPlatform.rust.cargo
    stdenv.cc
    stdenv.cc.cc
  ];

  doInstallCheck = true;

  installCheckPhase = ''
    runHook preInstallCheck

    $out/bin/concierge-server --version

    runHook postInstallCheck
  '';

  meta = {
    description = "Concierge's Sync server: Accounts and, from phase 19, Machines' history";
    homepage = "https://github.com/ensemblr-hq/ensemblr";
    platforms = lib.platforms.linux;
    mainProgram = "concierge-server";
  };
}
