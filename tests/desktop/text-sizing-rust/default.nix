{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-text-sizing-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/controls ../fixture-support/widgets ];
  };
  sourceRoot = "source/text-sizing-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-text-sizing-fixture"
    cp fixture.qml "$out/share/lumen-text-sizing-fixture/fixture.qml"
  '';
}
