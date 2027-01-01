{ pkgs }:
let
  quickshell = import ../../../packages/quickshell-runtime.nix { inherit pkgs; };
  inputMethod = (import ../../../res/character-viewer/input { inherit pkgs; }).tests;
in
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-search-native-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/display ../fixture-support/private_bus.rs ../fixture-support/session_bus.rs
    ];
  };
  sourceRoot = "source/search-native-rust";
  cargoLock.lockFile = ./Cargo.lock;
  env.LUMEN_TEST_INPUT_METHOD = "${inputMethod}/bin/lumen-test-input-method";
  env.LUMEN_TEST_COMPOSITION_TOOLS = pkgs.lib.makeBinPath [ quickshell pkgs.dbus pkgs.coreutils ];
}
