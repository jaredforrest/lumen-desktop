{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-surface-matrix-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/controls/child_group.rs ];
  };
  sourceRoot = "source/surface-matrix-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
