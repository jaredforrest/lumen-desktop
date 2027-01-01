{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-office-workflows";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./. ../application-isolation ../fixtures/x11-us.xkb
      ../browser-workflows-rust/src/keyboard/transport.rs
    ];
  };
  sourceRoot = "source/office-workflows-rust";
  cargoLock.lockFile = ./Cargo.lock;
  RUSTFLAGS = "-D warnings";
}
