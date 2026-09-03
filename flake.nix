{
  description = "Tiny Slint settings prototype, built with crate2nix";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    crate2nix.url = "github:nix-community/crate2nix";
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
          inherit (self.libFor.${system}) rustToolchain systemSettings;
        in
        {
          default = systemSettings;
          system-settings = systemSettings;
          rust-toolchain = rustToolchain;
        }
      );

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/system-settings";
          meta.description = "Tiny Slint settings prototype";
        };
      });

      # Dev shell only needs the rust overlay; it does not import Cargo.nix.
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
            [
              pkgs.pkg-config
              pkgs.ldid
              pkgs.frida-tools
              pkgs.sqlite
            ]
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
            # crate2nix does not export CARGO_ENCODED_RUSTFLAGS; some crates unwrap it.
            av-scenechange = _: {
              CARGO_ENCODED_RUSTFLAGS = "";
            };
            rav1e = _: {
              CARGO_ENCODED_RUSTFLAGS = "";
            };
            system-settings = _: {
              pname = "system-settings";
              nativeBuildInputs = nativeInputs;
              buildInputs = nativeInputs;
            };
            system-settings-core = _: {
              nativeBuildInputs = nativeInputs;
              buildInputs = nativeInputs;
            };
            system-settings-hook = _: {
              nativeBuildInputs = nativeInputs;
              buildInputs = nativeInputs;
            };
          };

          cargoNix = import ./Cargo.nix {
            inherit pkgs;
            buildRustCrateForPkgs =
              p:
              p.buildRustCrate.override {
                rustc = rustToolchain;
                cargo = rustToolchain;
                defaultCrateOverrides = crateOverrides;
              };
          };

          systemSettings = cargoNix.workspaceMembers."system-settings".build.overrideAttrs (old: {
            meta = (old.meta or { }) // {
              description = "Slint proto for the system-settings-core engine";
              mainProgram = "system-settings";
            };
          });
        in
        {
          inherit
            pkgs
            rustToolchain
            nativeInputs
            cargoNix
            systemSettings
            ;
        }
      );
    };
}
