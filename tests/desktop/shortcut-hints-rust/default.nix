{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-shortcut-hints-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../fixture-support/group_cleanup.rs
      ../fixture-support/wayland_sockets.rs ../fixture-support/copy_assets.rs
    ];
  };
  sourceRoot = "source/shortcut-hints-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
