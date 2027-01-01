{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-projection-protocol-client";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../wayland-fixtures/src/dispatch.rs ];
  };
  sourceRoot = "source/projection-client-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
