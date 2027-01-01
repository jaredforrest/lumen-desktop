{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-network-connectivity-provider-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/providers ];
  };
  sourceRoot = "source/network-connectivity-provider-fixture";
  cargoLock.lockFile = ./Cargo.lock;
}
