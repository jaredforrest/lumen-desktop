{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-trash-confirmation-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/wayland_sockets.rs ../fixture-support/copy_assets.rs
      ../fixture-support/group_cleanup.rs
    ];
  };
  sourceRoot = "source/trash-confirmation-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
