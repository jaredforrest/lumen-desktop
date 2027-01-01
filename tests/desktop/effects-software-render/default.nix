{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-effects-software-render";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/private_bus.rs
      ../fixture-support/controls/child_group.rs
    ];
  };
  sourceRoot = "source/effects-software-render";
  cargoLock.lockFile = ./Cargo.lock;
}
