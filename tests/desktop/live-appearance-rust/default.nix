{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-live-appearance-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/private_bus.rs ];
  };
  sourceRoot = "source/live-appearance-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-live-appearance-fixture"
    cp fixture.qml "$out/share/lumen-live-appearance-fixture/fixture.qml"
  '';
}
