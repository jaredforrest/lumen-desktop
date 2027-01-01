{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-preview-input-fixtures";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../native-input-rust/src ];
  };
  sourceRoot = "source/preview-input-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
