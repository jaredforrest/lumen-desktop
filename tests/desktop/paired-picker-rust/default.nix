{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-paired-picker-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/isolated_session.rs
      ../fixture-support/group_cleanup.rs
    ];
  };
  sourceRoot = "source/paired-picker-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
