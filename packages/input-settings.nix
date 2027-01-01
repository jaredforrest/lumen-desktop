{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-input-settings";
  version = "0.1.0";
  inherit (import ./runtime-source.nix {
    inherit pkgs;
    crate = "input-settings";
    support = [ "settings" ];
  }) src sourceRoot;
  cargoLock.lockFile = ../res/lumen-desktop/input-settings/Cargo.lock;
}
