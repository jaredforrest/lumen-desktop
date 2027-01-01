{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-calendar-qa";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/checked_group.rs
    ];
  };
  sourceRoot = "source/calendar-qa";
  cargoLock.lockFile = ./Cargo.lock;
}
