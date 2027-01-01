{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-spaces-placement-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/group_cleanup.rs ../fixture-support/new_session.rs ];
  };
  sourceRoot = "source/spaces-placement-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
