{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-auth-render-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/new_session.rs
      ../fixture-support/checked_group.rs
    ];
  };
  sourceRoot = "source/auth-render-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
