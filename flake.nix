{
  description = "Slint proto + system-settings-core engine for macOS System Settings";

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
          inherit (self.libFor.${system}) pkgs rustToolchain systemSettings ss2Helpers ss2Sign;
        in
        {
          default = systemSettings;
          system-settings = systemSettings;
          rust-toolchain = rustToolchain;
          ldid = pkgs.ldid;
          frida-tools = pkgs.frida-tools;
          ss2-sign = ss2Sign;
        }
        // pkgs.lib.optionalAttrs (ss2Helpers != null) {
          ss2-helpers = ss2Helpers;
        }
      );

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.system-settings}/bin/system-settings";
          meta.description = "Slint proto";
        };
        slint = {
          type = "app";
          program = "${self.packages.${system}.system-settings}/bin/system-settings";
          meta.description = "Slint proto";
        };
        ldid = {
          type = "app";
          program = "${self.packages.${system}.ldid}/bin/ldid";
          meta.description = "Link Identity Editor (flake-pinned)";
        };
        ss2-sign = {
          type = "app";
          program = "${self.packages.${system}.ss2-sign}/bin/ss2-sign";
          meta.description = "ldid-sign cargo-built ss2 and Slint proto";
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
            LIBCLANG_PATH = "${pkgs.libclang.lib}/lib";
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
              pkgs.libclang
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
            # crate2nix does not run this crate's build.rs (helpers). The
            # rlib compiles via option_env!; helpers are installed in
            # systemSettings postFixup.
            system-settings-core = _: {
              nativeBuildInputs = nativeInputs;
              buildInputs = nativeInputs;
            };
            system-settings-hook = _: {
              nativeBuildInputs = nativeInputs;
              buildInputs = nativeInputs;
            };
          };

          # Sidecars cargo build.rs writes next to target/debug. Darwin only
          # — entitled Rust twins + a tiny AppKit CGRect shim. ldid stamps
          # the same entitlements the local ad-hoc codesign uses.
          ss2Native = ./crates/system-settings-core/native;
          ss2Helpers =
            if pkgs.stdenv.hostPlatform.isDarwin then
              pkgs.stdenv.mkDerivation {
                pname = "ss2-helpers";
                version = "0.1.0";
                # Flake copies of ./native can drop untracked .rs/.m; name
                # every file so rustc always sees the entitled twins.
                src = lib.fileset.toSource {
                  root = ss2Native;
                  fileset = lib.fileset.unions (
                    map (name: ss2Native + "/${name}") [
                      "objc_rt.rs"
                      "stmgmt.rs"
                      "aamgmt.rs"
                      "idms.rs"
                      "locaccess.rs"
                      "tidmgmt.rs"
                      "usermgmt.rs"
                      "trackpad-demo.rs"
                      "locread.rs"
                      "adread.rs"
                      "cssread.rs"
                      "ldread.rs"
                      "crread.rs"
                      "gkread.rs"
                      "appkit_abi.m"
                      "stmgmt.entitlements"
                      "aamgmt.entitlements"
                      "idms.entitlements"
                      "locaccess.entitlements"
                      "tidmgmt.entitlements"
                      "usermgmt.entitlements"
                      "locread.entitlements"
                      "adread.entitlements"
                      "cssread.entitlements"
                      "ldread.entitlements"
                      "crread.entitlements"
                      "gkread.entitlements"
                      "tidmgmt.Info.plist"
                    ]
                  );
                };
                dontConfigure = true;
                # Strip drops the ad-hoc signature; BiometricKit then
                # returns zero identities (empty Touch ID list).
                dontStrip = true;
                nativeBuildInputs = [
                  rustToolchain
                ];
                buildPhase = ''
                  runHook preBuild
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    stmgmt.rs -o ss2-stmgmt -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    aamgmt.rs -o ss2-aamgmt -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    idms.rs -o ss2-idms -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    locaccess.rs -o ss2-locaccess -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    locread.rs -o ss2-locread -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    adread.rs -o ss2-adread -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    cssread.rs -o ss2-cssread -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    ldread.rs -o ss2-ldread -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    crread.rs -o ss2-crread -l objc -l framework=Foundation
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    gkread.rs -o ss2-gkread -l framework=CoreFoundation
                  clang -fobjc-arc -c appkit_abi.m -o appkit_abi.o
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    tidmgmt.rs -o ss2-tidmgmt -l objc -l framework=Foundation \
                    -l framework=AppKit -l framework=AVFoundation \
                    -l framework=CoreMedia -C link-arg=appkit_abi.o
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    usermgmt.rs -o ss2-usermgmt -l objc -l framework=Foundation \
                    -l framework=AppKit -l framework=AVFoundation \
                    -l framework=CoreMedia -C link-arg=appkit_abi.o
                  rustc --edition 2021 -C panic=abort -C opt-level=3 \
                    trackpad-demo.rs -o ss2-trackpad-demo -l objc \
                    -l framework=Foundation -l framework=AppKit \
                    -l framework=AVFoundation -l framework=CoreMedia \
                    -C link-arg=appkit_abi.o
                  runHook postBuild
                '';
                installPhase = ''
                  runHook preInstall
                  mkdir -p "$out/bin/ss2-tidmgmt.app/Contents/MacOS"
                  cp ss2-stmgmt ss2-aamgmt ss2-idms ss2-locaccess ss2-usermgmt ss2-trackpad-demo \
                    ss2-locread ss2-adread ss2-cssread ss2-ldread \
                    ss2-crread ss2-gkread "$out/bin/"
                  cp ss2-tidmgmt "$out/bin/ss2-tidmgmt.app/Contents/MacOS/ss2-tidmgmt"
                  cp tidmgmt.Info.plist "$out/bin/ss2-tidmgmt.app/Contents/Info.plist"
                  runHook postInstall
                '';
                # Sign after fixup so nothing later replaces the blob.
                # nixpkgs ldid cannot sign on current macOS (ldid.cpp:852
                # assert, exit 1) and runHook would still let the build pass,
                # shipping unsigned helpers with an ignored entitlements blob.
                # Ad-hoc codesign keeps com.apple.private.* entitlements.
                postFixup = ''
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements tidmgmt.entitlements "$out/bin/ss2-tidmgmt.app/Contents/MacOS/ss2-tidmgmt"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements usermgmt.entitlements "$out/bin/ss2-usermgmt"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements aamgmt.entitlements "$out/bin/ss2-aamgmt"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements idms.entitlements "$out/bin/ss2-idms"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements locaccess.entitlements "$out/bin/ss2-locaccess"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements stmgmt.entitlements "$out/bin/ss2-stmgmt"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements locread.entitlements "$out/bin/ss2-locread"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements adread.entitlements "$out/bin/ss2-adread"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements cssread.entitlements "$out/bin/ss2-cssread"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements ldread.entitlements "$out/bin/ss2-ldread"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements crread.entitlements "$out/bin/ss2-crread"
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements gkread.entitlements "$out/bin/ss2-gkread"
                  /usr/bin/codesign -d --entitlements :- "$out/bin/ss2-tidmgmt.app/Contents/MacOS/ss2-tidmgmt" 2>/dev/null | grep -q com.apple.private
                '';
              }
            else
              null;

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
            nativeBuildInputs = (old.nativeBuildInputs or [ ]) ++ [
              pkgs.makeWrapper
            ];
            postFixup =
              (old.postFixup or "")
              + lib.optionalString pkgs.stdenv.hostPlatform.isDarwin ''
                /usr/bin/codesign --force --sign - --timestamp=none \
                  --entitlements ${systemSettingsEntitlements} "$out/bin/system-settings"
                cp -R ${ss2Helpers}/bin/ss2-tidmgmt.app "$out/bin/"
                cp ${ss2Helpers}/bin/ss2-stmgmt ${ss2Helpers}/bin/ss2-aamgmt \
                  ${ss2Helpers}/bin/ss2-idms ${ss2Helpers}/bin/ss2-locaccess \
                  ${ss2Helpers}/bin/ss2-usermgmt ${ss2Helpers}/bin/ss2-trackpad-demo \
                  ${ss2Helpers}/bin/ss2-locread ${ss2Helpers}/bin/ss2-adread \
                  ${ss2Helpers}/bin/ss2-cssread ${ss2Helpers}/bin/ss2-ldread \
                  ${ss2Helpers}/bin/ss2-crread ${ss2Helpers}/bin/ss2-gkread "$out/bin/"
                chmod -R u+w \
                  "$out/bin/ss2-tidmgmt.app" \
                  "$out/bin/ss2-stmgmt" \
                  "$out/bin/ss2-aamgmt" \
                  "$out/bin/ss2-idms" \
                  "$out/bin/ss2-locaccess" \
                  "$out/bin/ss2-usermgmt" \
                  "$out/bin/ss2-trackpad-demo" \
                  "$out/bin/ss2-locread" \
                  "$out/bin/ss2-adread" \
                  "$out/bin/ss2-cssread" \
                  "$out/bin/ss2-ldread" \
                  "$out/bin/ss2-crread" \
                  "$out/bin/ss2-gkread"
                /usr/bin/codesign --force --sign - --timestamp=none \
                  --entitlements ${./crates/system-settings-core/native/tidmgmt.entitlements} \
                  "$out/bin/ss2-tidmgmt.app/Contents/MacOS/ss2-tidmgmt"
                /usr/bin/codesign --force --sign - --timestamp=none \
                  --entitlements ${./crates/system-settings-core/native/usermgmt.entitlements} \
                  "$out/bin/ss2-usermgmt"
                /usr/bin/codesign --force --sign - --timestamp=none \
                  --entitlements ${./crates/system-settings-core/native/aamgmt.entitlements} \
                  "$out/bin/ss2-aamgmt"
                /usr/bin/codesign --force --sign - --timestamp=none \
                  --entitlements ${./crates/system-settings-core/native/idms.entitlements} \
                  "$out/bin/ss2-idms"
                /usr/bin/codesign --force --sign - --timestamp=none \
                  --entitlements ${./crates/system-settings-core/native/locaccess.entitlements} \
                  "$out/bin/ss2-locaccess"
                /usr/bin/codesign --force --sign - --timestamp=none \
                  --entitlements ${./crates/system-settings-core/native/stmgmt.entitlements} \
                  "$out/bin/ss2-stmgmt"
                wrapProgram "$out/bin/system-settings" \
                  --set SS2_TIDMGMT_HELPER "$out/bin/ss2-tidmgmt.app/Contents/MacOS/ss2-tidmgmt" \
                  --set SS2_USERMGMT_HELPER "$out/bin/ss2-usermgmt" \
                  --set SS2_AAMGMT_HELPER "$out/bin/ss2-aamgmt" \
                  --set SS2_IDMS_HELPER "$out/bin/ss2-idms" \
                  --set SS2_LOCACCESS_HELPER "$out/bin/ss2-locaccess" \
                  --set SS2_STMGMT_HELPER "$out/bin/ss2-stmgmt" \
                  --set SS2_LOCREAD_HELPER "$out/bin/ss2-locread" \
                  --set SS2_ADREAD_HELPER "$out/bin/ss2-adread" \
                  --set SS2_CSSREAD_HELPER "$out/bin/ss2-cssread" \
                  --set SS2_LDREAD_HELPER "$out/bin/ss2-ldread" \
                  --set SS2_CRREAD_HELPER "$out/bin/ss2-crread" \
                  --set SS2_GKREAD_HELPER "$out/bin/ss2-gkread" \
                  --set SS2_TRACKPAD_DEMO "$out/bin/ss2-trackpad-demo"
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
            runtimeInputs = [ ];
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
                  /usr/bin/codesign --force --sign - --timestamp=none \
                    --entitlements "$ents" "$bin"
                  echo "codesign signed $bin"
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
            ss2Helpers
            ss2Sign
            ;
        }
      );
    };
}
