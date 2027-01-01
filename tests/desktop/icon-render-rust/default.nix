{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-icon-render-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/controls/child_group.rs
      ../fixture-support/new_session.rs
    ];
  };
  sourceRoot = "source/icon-render-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
