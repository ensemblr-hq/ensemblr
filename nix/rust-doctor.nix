# rust-doctor is not in nixpkgs, so it is built from its crates.io release.
# Bump `version`, then set both hashes to `lib.fakeHash` and copy the real
# values from the build errors.
{
  lib,
  rustPlatform,
  fetchCrate,
}:

rustPlatform.buildRustPackage rec {
  pname = "rust-doctor";
  version = "0.7.0";

  src = fetchCrate {
    inherit pname version;
    hash = "sha256-OsJmvDKXc+5WLI5prZ28dtP3tAbQAbkHtUvvyk4ATH0=";
  };

  cargoHash = "sha256-YsFLtayCRbtk6bDiJ+j7Kl97wwT/m5098GS7jKzev5o=";

  # The test suite drives cargo and clippy against fixture workspaces, which
  # the build sandbox cannot do.
  doCheck = false;

  meta = {
    description = "Scans a Cargo workspace for security, correctness and maintainability issues";
    homepage = "https://rust-doctor.com";
    license = with lib.licenses; [
      mit
      asl20
    ];
    mainProgram = "rust-doctor";
  };
}
