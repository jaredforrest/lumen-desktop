{ pkgs, system, self, nixpkgs, session, auth, ... }:
{
  unattended-update = let
    checks = self.checks.${system};
  in pkgs.linkFarm "lumen-unattended-update" (map (name: { inherit name; path = checks.${name}; }) [
    "app-policy" "source-contracts" "offscreen-qml" "compiled-shell-cache" "shell-launcher"
  ]);
  app-policy = import ../tests/project/app-policy.nix { inherit pkgs session; };
  asset-overrides = let
    icons = ../tests/project/fixtures/icons;
    mark = ../tests/project/fixtures/mark.svg;
    wallpaper = ../res/lumen-desktop/shell/wallpaper.png;
    assets = import ../packages/assets.nix { inherit pkgs icons wallpaper; brandMark = mark; };
    login = import ../packages/lumen-auth.nix { inherit pkgs assets; };
    plain = import ../packages/lumen-auth.nix {
      inherit pkgs;
      assets = import ../packages/assets.nix { inherit pkgs wallpaper; };
    };
  in assert login.greeter == plain.greeter && login.lock == plain.lock;
  builtins.derivation {
    name = "lumen-asset-overrides";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [
      "${../tests/project/asset_overrides.nu}" "${icons}" "${mark}" "${wallpaper}" "${assets}" "${login.assets}"
      "${session.shellLauncher}/bin/lumen-desktop-shell"
    ];
    PATH = pkgs.lib.makeBinPath [ pkgs.diffutils pkgs.coreutils ];
  };
  compiled-shell-cache = import ../packages/compiled-shell-cache.nix {
    inherit pkgs;
    assets = import ../packages/assets.nix { inherit pkgs; };
    launcher = session.shellLauncher;
    quickshell = import ../packages/quickshell-runtime.nix { inherit pkgs; cache = true; };
  };
  font-configuration = import ../tests/project/font-configuration.nix { inherit pkgs; };
  consumer-boundary = assert import ../tests/project/boundary.nix { inherit nixpkgs system; };
  pkgs.writeText "lumen-consumer-boundary" "passed";
  codex-session = pkgs.runCommand "lumen-codex-session-check" {
    nativeBuildInputs = [ pkgs.rustc pkgs.stdenv.cc ];
  } ''
    rustc --edition=2024 -Dwarnings ${../tests/project/codex_session.rs} -o fixture
    ./fixture ${pkgs.nushell}/bin/nu ${../res/codex-session/launch.nu}
    touch "$out"
  '';
  session-lock-status = self.packages.${system}.session-lock-status;
  phone-inbox = self.packages.${system}.phone-inbox;
  phone-inbox-page = self.packages.${system}.phone-inbox-page;
  phone-approval = self.packages.${system}.phone-approval;
  source-contracts = builtins.derivation {
    name = "lumen-source-contracts";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [ "${self}/tests/project/source_contracts.nu" "${self}" ];
  };
  owned-rust-warning-policy = import ../tests/project/rust-warning-policy { inherit pkgs; };
  native-window-policy = (import ../packages/owned-rust.nix { inherit pkgs; }) {
    pname = "lumen-native-window-policy-tests";
    version = "0.1.0";
    src = ../res/lumen-desktop/window-policy;
    cargoLock.lockFile = ../res/lumen-desktop/window-policy/Cargo.lock;
    installPhase = ''mkdir -p "$out"; touch "$out/passed"'';
  };
  native-application-appearance = pkgs.callPackage ../packages/native-window-preferences-rust.nix { };
}
