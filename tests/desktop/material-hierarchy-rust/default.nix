{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-material-hierarchy-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/controls/child_group.rs
      ../fixture-support/new_session.rs
      ../fixture-support/sandbox_bus.rs
    ];
  };
  sourceRoot = "source/material-hierarchy-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
