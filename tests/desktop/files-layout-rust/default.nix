{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-files-layout-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/files_session.rs
      ../fixture-support/group_cleanup.rs
      ../fixture-support/display/pinned.rs
      ../fixture-support/checked_group.rs
    ];
  };
  sourceRoot = "source/files-layout-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
