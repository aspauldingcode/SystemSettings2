{
  description = "Minimal macOS System Settings clone (Rust + Slint), built with crate2nix";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    crate2nix.url = "github:nix-community/crate2nix";
  };

  nixConfig = {
    extra-trusted-public-keys = "eigenvalue.cachix.org-1:ykerQDDa55PGxU25CETy9wF6uVDpadGGXYrFNJA3TUs=";
    extra-substituters = "https://eigenvalue.cachix.org";
    allow-import-from-derivation = true;
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      crate2nix,
    }:
    let
      systems = [
        "aarch64-darwin"
        "x86_64-darwin"
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      packages = forAllSystems (
        system:
        let
          inherit (self.libFor.${system}) rustToolchain cargoNix;
        in
        {
          default = cargoNix.rootCrate.build;
          system-settings = cargoNix.rootCrate.build;
          rust-toolchain = rustToolchain;
        }
      );

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/system-settings";
        };
      });

      # Dev shell does not evaluate crate2nix IFD, so `nix develop` works
      # before Cargo.lock exists (`cargo generate-lockfile`).
      devShells = forAllSystems (
        system:
        let
          inherit (self.libFor.${system}) pkgs rustToolchain nativeInputs;
        in
        {
          default = pkgs.mkShell {
            packages = [
              rustToolchain
              crate2nix.packages.${system}.default
            ]
            ++ nativeInputs;
            SLINT_STYLE = "cupertino";
          };
        }
      );

      libFor = forAllSystems (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          };
          inherit (pkgs) lib;
          rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;

          nativeInputs =
            [ pkgs.pkg-config ]
            ++ lib.optionals pkgs.stdenv.hostPlatform.isLinux [
              pkgs.fontconfig
              pkgs.freetype
              pkgs.libGL
              pkgs.libxkbcommon
              pkgs.wayland
              pkgs.xorg.libX11
              pkgs.xorg.libXcursor
              pkgs.xorg.libXi
              pkgs.xorg.libXrandr
            ]
            ++ lib.optionals pkgs.stdenv.hostPlatform.isDarwin [ pkgs.libiconv ];

          crateOverrides = pkgs.defaultCrateOverrides // {
            system-settings = _: {
              pname = "system-settings";
              nativeBuildInputs = nativeInputs;
              buildInputs = nativeInputs;
              SLINT_STYLE = "cupertino";
            };
            # crate2nix does not export CARGO_ENCODED_RUSTFLAGS; these
            # crates unwrap it in build.rs (same as cargo's default empty value).
            av-scenechange = _: {
              CARGO_ENCODED_RUSTFLAGS = "";
            };
            rav1e = _: {
              CARGO_ENCODED_RUSTFLAGS = "";
            };
          };

          generated = crate2nix.tools.${system}.generatedCargoNix {
            name = "system-settings";
            src = lib.cleanSource ./.;
          };

          cargoNix = import generated {
            inherit pkgs;
            buildRustCrateForPkgs =
              p:
              p.buildRustCrate.override {
                rustc = rustToolchain;
                cargo = rustToolchain;
                defaultCrateOverrides = crateOverrides;
              };
          };
        in
        {
          inherit
            pkgs
            rustToolchain
            nativeInputs
            cargoNix
            ;
        }
      );
    };
}
