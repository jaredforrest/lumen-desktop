{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-owned-window-context-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ../fixture-support/controls/child_group.rs
      ./. ../fixture-support/managed_launch.rs
      ../fixture-support/owned_process.rs ../fixture-support/owned_session.rs
    ];
  };
  sourceRoot = "source/owned-window-context-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-owned-window-context-fixture"
    cp standalone.qml full-shell.fragment.qml "$out/share/lumen-owned-window-context-fixture/"
  '';
}
