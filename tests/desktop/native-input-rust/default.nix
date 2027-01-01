{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-native-input-fixtures";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/display
      ../fixture-support/headless.rs ../fixture-support/single_output.rs
      ../fixture-support/private_bus.rs ../fixture-support/session_bus.rs
    ];
  };
  sourceRoot = "source/native-input-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
