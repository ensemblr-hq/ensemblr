{
  description = "Rust toolchain and native libraries for this GPUI app";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/a349d4b3ce421fa2a68b233bf13609665ebf0884";
    rust-overlay = {
      url = "github:oxalica/rust-overlay/620b6d10bec8609fc1978eeab96076a56cbf8221";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      eachSystem = nixpkgs.lib.genAttrs [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
    in
    {
      devShells = eachSystem (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          };
          inherit (pkgs) lib stdenv;
          toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          # GPUI opens these with dlopen, so they must be on the loader path, not only linked.
          runtime = with pkgs; [
            libglvnd
            libx11
            libxcb
            libxkbcommon
            vulkan-loader
            wayland
          ];
          # scripts/capture.sh renders on a private X server with Mesa's software Vulkan driver.
          capture = with pkgs; [
            imagemagick
            xvfb-run
          ];
          softwareVulkan = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.${stdenv.hostPlatform.uname.processor}.json";
          # macOS links against Xcode's SDK, so its shell takes the system compiler.
          mkShell = if stdenv.hostPlatform.isDarwin then pkgs.mkShellNoCC else pkgs.mkShell;
        in
        {
          default = mkShell (
            {
              APP_DEV_SHELL = "1";
              nativeBuildInputs = [
                toolchain
              ]
              ++ lib.optionals stdenv.hostPlatform.isLinux ([ pkgs.pkg-config ] ++ capture);
              buildInputs = lib.optionals stdenv.hostPlatform.isLinux (
                runtime
                ++ (with pkgs; [
                  fontconfig
                  freetype
                  openssl
                  zstd
                ])
              );
            }
            // lib.optionalAttrs stdenv.hostPlatform.isLinux {
              CAPTURE_VULKAN_ICD = softwareVulkan;
              LD_LIBRARY_PATH = lib.makeLibraryPath runtime;
            }
          );
        }
      );
    };
}
