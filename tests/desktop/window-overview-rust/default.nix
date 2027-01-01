{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-window-overview-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ../fixture-support/controls/child_group.rs
      ./. ../fixture-support/private_bus.rs ../fixture-support/isolated_session.rs
    ];
  };
  sourceRoot = "source/window-overview-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-window-overview-fixture"
    cp fixture.qml "$out/share/lumen-window-overview-fixture/fixture.qml"
  '';
}
