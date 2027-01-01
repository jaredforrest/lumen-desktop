{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-notifications-runtime";
  version = "0.1.0";
  inherit (import ./runtime-source.nix {
    inherit pkgs;
    crate = "notifications/runtime";
    support = [ "lock" ];
  }) src sourceRoot;
  cargoLock.lockFile = ../res/lumen-desktop/notifications/runtime/Cargo.lock;
  nativeCheckInputs = [ pkgs.dbus ];
}
