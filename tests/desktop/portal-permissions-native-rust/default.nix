{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-portal-permissions-native-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/controls ../fixture-support/settings ];
  };
  sourceRoot = "source/portal-permissions-native-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-portal-permissions-native-fixture"
    cp fixture.qml "$out/share/lumen-portal-permissions-native-fixture/fixture.qml"
  '';
}
