{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-input-settings-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/controls ../fixture-support/settings ];
  };
  sourceRoot = "source/input-settings-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-input-settings-fixture"
    cp fixture.qml "$out/share/lumen-input-settings-fixture/fixture.qml"
    cp ${../fixtures/settings_fixture.nu} "$out/share/lumen-input-settings-fixture/settings_fixture.nu"
    cp ${../fixtures/settings_adapter.nu} "$out/share/lumen-input-settings-fixture/settings_adapter.nu"
  '';
}
