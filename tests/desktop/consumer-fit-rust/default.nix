{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-consumer-fit-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ../fixture-support/controls/child_group.rs
      ./. ../fixture-support/source_hashes.rs
      ../fixture-support/managed_launch.rs
      ../fixture-support/owned_process.rs ../fixture-support/owned_session.rs
    ];
  };
  sourceRoot = "source/consumer-fit-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postInstall = ''
    mkdir -p "$out/share/lumen-consumer-fit-fixture"
    cp fixture.qml "$out/share/lumen-consumer-fit-fixture/"
  '';
}
