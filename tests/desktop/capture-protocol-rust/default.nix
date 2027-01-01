{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-capture-protocol-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/capture.conf
      ../fixture-support/controls/child_group.rs
    ];
  };
  sourceRoot = "source/capture-protocol-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
