{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-preview-input-fixtures";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../browser-workflows-rust/src/keyboard/keys.rs
      ../native-input-rust/src ../fixture-support/display ../fixture-support/controls/tree.rs
      ../fixture-support/private_bus.rs ../fixture-support/session_bus.rs
    ];
  };
  sourceRoot = "source/preview-input-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
