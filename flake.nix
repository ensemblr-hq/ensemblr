{
  description = "Concierge: Claude for work outside code repositories";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );
      # One toolchain for the dev shell and every package built here, read
      # from the same file rustup users get.
      toolchainFor = pkgs: pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
      # The packages build with that toolchain less its components: rustc,
      # cargo and the standard library. With rust-src in the sysroot, rustc
      # swaps std's `/rustc/<commit>` source paths for the sysroot's own, and
      # the panic locations that carries into every binary would keep the
      # whole toolchain, gcc included, in the package's runtime closure.
      packageToolchainFor = pkgs: (toolchainFor pkgs).override { extensions = [ ]; };
      # The day of the revision being built, YYYY-MM-DD, for Settings' About;
      # null where the flake has no date.
      buildDate =
        flake:
        let
          date = flake.lastModifiedDate or null;
          part = start: length: builtins.substring start length date;
        in
        if date == null then null else "${part 0 4}-${part 4 2}-${part 6 2}";
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          toolchain = packageToolchainFor pkgs;
          rustPlatform = pkgs.makeRustPlatform {
            cargo = toolchain;
            rustc = toolchain;
          };
        in
        {
          rust-doctor = pkgs.callPackage ./nix/rust-doctor.nix { inherit rustPlatform; };
        }
        # Concierge itself, from this revision (phase 11). The macOS app is
        # built with cargo on a Mac, not here.
        // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux (
          let
            concierge = pkgs.callPackage ./nix/concierge.nix {
              inherit rustPlatform;
              gitCommit = self.shortRev or self.dirtyShortRev or "unknown";
              buildDate = buildDate self;
            };
            ensemblr = pkgs.callPackage ./nix/ensemblr.nix {
              inherit rustPlatform;
              gitCommit = self.shortRev or self.dirtyShortRev or "unknown";
              buildDate = buildDate self;
            };
            # The daemon and the CLI for a server with no display (ADR 0193).
            ensemblr-headless = pkgs.callPackage ./nix/ensemblr.nix {
              inherit rustPlatform;
              headless = true;
              gitCommit = self.shortRev or self.dirtyShortRev or "unknown";
              buildDate = buildDate self;
            };
            conciergeSlice = pkgs.callPackage ./nix/slice.nix { inherit concierge; };
            # The daemon and CLI slices come from the headless build, so they
            # don't pull GPUI; the app's own slice comes from the full one.
            ensemblrSlice = pkgs.callPackage ./nix/slice.nix { concierge = ensemblr; };
            ensemblrHeadlessSlice = pkgs.callPackage ./nix/slice.nix { concierge = ensemblr-headless; };
            appId = "dev.soldunov.concierge";
            ensemblrAppId = "dev.soldunov.ensemblr";
          in
          {
            inherit concierge ensemblr ensemblr-headless;
            default = concierge;
            # The Sync server (phase 18), apart from the app's package and
            # its slices.
            concierge-server = pkgs.callPackage ./nix/concierge-server.nix { inherit rustPlatform; };
            concierge-browser = pkgs.callPackage ./nix/concierge-browser.nix { };
            concierge-daemon = conciergeSlice "concierge-daemon" {
              mainProgram = "concierge-daemon";
              paths = [
                "bin/concierge-daemon"
                "bin/concierge-sandbox-init"
                "bin/concierge-computer-use-mcp"
                "lib/systemd/user/concierge-daemon.service"
                "share/applications/${appId}.daemon.desktop"
              ];
            };
            concierge-cli = conciergeSlice "concierge-cli" {
              mainProgram = "concierge";
              paths = [
                "bin/concierge"
                "libexec/concierge/browser-host"
              ];
            };
            concierge-app = conciergeSlice "concierge-app" {
              mainProgram = "concierge-app";
              paths = [
                "bin/concierge-app"
                "share/applications/${appId}.desktop"
                "share/applications/${appId}.share.desktop"
                "share/icons/hicolor/scalable/apps/${appId}.svg"
                "share/kio/servicemenus/${appId}.share.desktop"
                "share/nemo/actions/${appId}.share.nemo_action"
                "share/Thunar/sendto/${appId}.share.desktop"
                "share/concierge/nautilus/Send to Concierge"
              ];
            };
            ensemblr-daemon = ensemblrHeadlessSlice "ensemblr-daemon" {
              mainProgram = "ensemblr-daemon";
              paths = [
                "bin/ensemblr-daemon"
                "lib/systemd/user/ensemblr-daemon.service"
              ];
            };
            ensemblr-cli = ensemblrHeadlessSlice "ensemblr-cli" {
              mainProgram = "ensemblr";
              paths = [ "bin/ensemblr" ];
            };
            ensemblr-app = ensemblrSlice "ensemblr-app" {
              mainProgram = "ensemblr-app";
              # The raster sizes nix/ensemblr.nix installs (ADR 0137).
              paths = [
                "bin/ensemblr-app"
                "share/applications/${ensemblrAppId}.desktop"
              ]
              ++ map (size: "share/icons/hicolor/${size}x${size}/apps/${ensemblrAppId}.png") [
                "16"
                "24"
                "32"
                "48"
                "64"
                "128"
                "256"
                "512"
              ];
            };
            # KDE's Share menu; built on its own against KF6 (THE-260).
            concierge-purpose = pkgs.callPackage ./nix/concierge-purpose.nix { };
          }
        )
      );

      # Home Manager modules keep their application-specific option trees.
      homeManagerModules.default = import ./nix/home-manager.nix self;
      homeManagerModules.concierge = self.homeManagerModules.default;
      homeManagerModules.ensemblr = import ./nix/ensemblr-home-manager.nix self;
      homeModules.default = self.homeManagerModules.default;
      homeModules.concierge = self.homeManagerModules.concierge;
      homeModules.ensemblr = self.homeManagerModules.ensemblr;

      # `services.concierge-server`; nix/nixos-module.nix has the options.
      nixosModules.default = import ./nix/nixos-module.nix self;
      nixosModules.concierge-server = self.nixosModules.default;
      # `programs.ensemblr.fleet`: opens the Fleet's port for a NixOS Machine.
      nixosModules.ensemblr = import ./nix/ensemblr-nixos.nix self;

      checks = forAllSystems (
        pkgs:
        nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          home-manager-module = pkgs.callPackage ./nix/home-manager-check.nix {
            module = self.homeManagerModules.default;
            package = self.packages.${pkgs.stdenv.hostPlatform.system}.concierge;
          };
          ensemblr-home-manager-module = pkgs.callPackage ./nix/ensemblr-home-manager-check.nix {
            module = self.homeManagerModules.ensemblr;
            package = self.packages.${pkgs.stdenv.hostPlatform.system}.ensemblr;
          };
          # Evaluated by `just flake-check`; builds nothing.
          nixos-module = pkgs.callPackage ./nix/nixos-module-check.nix {
            module = self.nixosModules.default;
            package = self.packages.${pkgs.stdenv.hostPlatform.system}.concierge-server;
          };
          ensemblr-nixos-module = pkgs.callPackage ./nix/ensemblr-nixos-check.nix {
            module = self.nixosModules.ensemblr;
          };
          # A NixOS VM that runs the module and signs up over SMTP. It builds
          # the server and boots a VM, so `just check` doesn't run it; build
          # it with `just server-test`.
          concierge-server-nixos = pkgs.callPackage ./nix/nixos-test.nix {
            module = self.nixosModules.default;
          };
        }
      );

      devShells = forAllSystems (pkgs: {
        default = pkgs.callPackage ./nix/devshell.nix {
          # The file's toolchain plus llvm-tools, which `just coverage` needs.
          rustToolchain = (toolchainFor pkgs).override {
            extensions = (builtins.fromTOML (builtins.readFile ./rust-toolchain.toml)).toolchain.components ++ [
              "llvm-tools"
            ];
          };
          inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) rust-doctor;
        };
      });

      formatter = forAllSystems (pkgs: pkgs.nixfmt);
    };
}
