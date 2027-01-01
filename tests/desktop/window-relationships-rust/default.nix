{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-window-relationships-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/input_children.rs
      ../fixture-support/group_cleanup.rs
    ];
  };
  sourceRoot = "source/window-relationships-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
