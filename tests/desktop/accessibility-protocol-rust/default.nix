{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-accessibility-protocol-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/new_session.rs
      ../fixture-support/controls/child_group.rs
    ];
  };
  sourceRoot = "source/accessibility-protocol-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
