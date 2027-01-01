{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-search-history-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ../fixture-support/controls/child_group.rs
      ./. ../fixture-support/managed_launch.rs
      ../fixture-support/owned_process.rs ../fixture-support/owned_session.rs
    ];
  };
  sourceRoot = "source/search-history-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-search-history-fixture"
    cp audit.fragment.qml "$out/share/lumen-search-history-fixture/"
  '';
}
