{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-session-lock-status";
  version = "0.1.0";
  src = ../res/lumen-desktop/session-lock-status;
  cargoLock.lockFile = ../res/lumen-desktop/session-lock-status/Cargo.lock;
  nativeCheckInputs = [ pkgs.dbus ];
}
