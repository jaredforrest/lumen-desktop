{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-hot-corners-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/wayland_sockets.rs
      ../fixture-support/group_cleanup.rs
    ];
  };
  sourceRoot = "source/hot-corners-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
