{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-reader-commands";
  version = "0.1.0";
  inherit (import ./runtime-source.nix {
    inherit pkgs;
    crate = "reader-commands";
    support = [ "lock" ];
  }) src sourceRoot;
  cargoLock.lockFile = ../res/lumen-desktop/reader-commands/Cargo.lock;
}
