{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-dialog-lifetime-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/group_cleanup.rs
      ../fixture-support/display/pinned.rs
    ];
  };
  sourceRoot = "source/dialog-lifetime-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
