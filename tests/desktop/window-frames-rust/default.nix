{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-window-frames-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/group_cleanup.rs ];
  };
  sourceRoot = "source/window-frames-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
