{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-files-layout-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/files_session.rs
      ../fixture-support/group_cleanup.rs
    ];
  };
  sourceRoot = "source/files-layout-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
