{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-clipboard-wire";
  version = "0.1.0";
  src = ../res/lumen-desktop/clipboard-wire;
  cargoLock.lockFile = ../res/lumen-desktop/clipboard-wire/Cargo.lock;
}
