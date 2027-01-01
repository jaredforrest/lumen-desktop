{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-wallpaper-settings";
  version = "0.1.0";
  inherit (import ./runtime-source.nix {
    inherit pkgs;
    crate = "wallpaper-settings";
    support = [ "settings" ];
  }) src sourceRoot;
  cargoLock.lockFile = ../res/lumen-desktop/wallpaper-settings/Cargo.lock;
}
