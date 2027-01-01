{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-display-visual-fixtures";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/display ];
  };
  sourceRoot = "source/display-visual-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
