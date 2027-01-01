{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-batch-rename-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/headless.rs ../fixture-support/files_session.rs
      ../fixture-support/group_cleanup.rs
    ];
  };
  sourceRoot = "source/batch-rename-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
