{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-toplevel-identity-wire";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../wayland-fixtures/src/dispatch.rs ];
  };
  sourceRoot = "source/toplevel-identity-wire-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
