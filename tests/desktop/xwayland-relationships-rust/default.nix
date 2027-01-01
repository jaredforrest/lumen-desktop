{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-xwayland-relationships-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../../..;
    fileset = pkgs.lib.fileset.unions [
        ./. ../fixture-support/controls/child_group.rs
        ../../../res/lumen-desktop/spaces ../../../res/lumen-desktop/window-policy ];
  };
  sourceRoot = "source/tests/desktop/xwayland-relationships-rust";
  cargoLock.lockFile = ./Cargo.lock;
}
