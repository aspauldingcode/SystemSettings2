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
          inherit (self.libFor.${system}) pkgs rustToolchain systemSettings ss2Sign;
        in
        {
          default = systemSettings;
          system-settings = systemSettings;
          rust-toolchain = rustToolchain;
          ldid = pkgs.ldid;
          frida-tools = pkgs.frida-tools;
          ss2-sign = ss2Sign;
        }
      );

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/system-settings";
          meta.description = "Tiny Slint settings prototype";
        };
        ldid = {
          type = "app";
          program = "${self.packages.${system}.ldid}/bin/ldid";
          meta.description = "Link Identity Editor (flake-pinned)";
        };
        ss2-sign = {
          type = "app";
          program = "${self.packages.${system}.ss2-sign}/bin/ss2-sign";
          meta.description = "ldid-sign cargo-built ss2 and system-settings";
        };
      });

      # Dev shell only needs the rust overlay; it does not import Cargo.nix.
      devShells = forAllSystems (
        system:
        let
          inherit (self.libFor.${system}) pkgs rustToolchain nativeInputs ss2Sign;
        in
        {
          default = pkgs.mkShell {
            packages = [
              rustToolchain
              crate2nix.packages.${system}.default
              ss2Sign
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
          # Minimal + rustfmt/clippy only. The default rustup profile pulls
          # rust-docs (~1GB unpack) and this host's APFS volume has ~2GB free.
          rustToolchain = pkgs.rust-bin.stable.latest.minimal.override {
            extensions = [
              "rustfmt"
              "clippy"
            ];
          };

          systemSettingsEntitlements = pkgs.writeText "system-settings-entitlements.plist" ''
            <?xml version="1.0" encoding="UTF-8"?>
            <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
            <plist version="1.0">
            <dict>
              <key>com.apple.private.AuthorizationServices</key>
              <array><string>system.services.systemconfiguration.network</string></array>
              <key>com.apple.bluetooth.internal</key><true/>
              <key>com.apple.bluetooth.settings</key><true/>
              <key>com.apple.bluetooth.system</key><true/>
              <key>com.apple.bluetooth.xpc</key><true/>
              <key>com.apple.private.tcc.allow</key>
              <array>
                <string>kTCCServiceBluetoothAlways</string>
                <string>kTCCServiceBluetoothPeripheral</string>
              </array>
              <key>com.apple.private.corewifi.internal</key><true/>
              <key>com.apple.security.app-sandbox</key><false/>
              <key>com.apple.security.exception.mach-lookup.global-name</key>
              <array>
                <string>com.apple.private.corewifi.internal-xpc</string>
                <string>com.apple.systemadministration.writeconfig</string>
                <string>com.apple.sharingd.nsxpc</string>
                <string>com.apple.bluetooth.xpc</string>
                <string>com.apple.server.bluetooth.le.att.xpc</string>
              </array>
              <key>com.apple.sharing.BluetoothUserInteraction</key><true/>
              <key>com.apple.sharing.Client</key><true/>
              <key>com.apple.sharing.Services</key><true/>
              <key>com.apple.wifi.keychain</key><true/>
              <key>com.apple.wifi.priority.id</key><string>network_prefs</string>
              <key>com.apple.wifi.priority.internal</key><true/>
              <key>keychain-access-groups</key>
              <array>
                <string>apple</string>
                <string>com.apple.certificates</string>
                <string>com.apple.identities</string>
                <string>com.apple.sharing.appleidauthentication</string>
              </array>
            </dict>
            </plist>
          '';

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
            postFixup =
              (old.postFixup or "")
              + lib.optionalString pkgs.stdenv.hostPlatform.isDarwin ''
                ${pkgs.ldid}/bin/ldid -S${systemSettingsEntitlements} \
                  "$out/bin/system-settings"
              '';
            meta = (old.meta or { }) // {
              description = "Slint proto for the system-settings-core engine";
              mainProgram = "system-settings";
            };
          });

          # Sign cargo-built bins with the same entitlements the flake
          # stamps onto $out/bin/system-settings. Needed for CoreBluetooth
          # Nearby (kTCCServiceBluetoothAlways) when using `cargo run -p ss2`.
          ss2Sign = pkgs.writeShellApplication {
            name = "ss2-sign";
            runtimeInputs = [ pkgs.ldid ];
            text = ''
              ents="${systemSettingsEntitlements}"
              signed=0
              for bin in \
                target/debug/ss2 \
                target/debug/system-settings \
                target/release/ss2 \
                target/release/system-settings
              do
                if [ -x "$bin" ]; then
                  ldid -S"$ents" "$bin"
                  echo "ldid signed $bin"
                  signed=1
                fi
              done
              if [ "$signed" -eq 0 ]; then
                echo "ss2-sign: no cargo binaries under target/{debug,release}" >&2
                exit 1
              fi
            '';
          };
        in
        {
          inherit
            pkgs
            rustToolchain
            nativeInputs
            cargoNix
            systemSettings
            ss2Sign
            ;
        }
      );
    };
}
