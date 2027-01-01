{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-status-clock-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/controls ];
  };
  sourceRoot = "source/status-clock-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-status-clock-fixture"
    cp fixture.qml "$out/share/lumen-status-clock-fixture/fixture.qml"
  '';
}
