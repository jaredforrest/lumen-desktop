{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-content-clipping-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/headless.rs ];
  };
  sourceRoot = "source/content-clipping-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
