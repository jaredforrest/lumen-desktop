{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-power-provider-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/providers ];
  };
  sourceRoot = "source/power-provider-fixture";
  cargoLock.lockFile = ./Cargo.lock;
}
