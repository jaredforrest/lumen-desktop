{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-phone-approval";
  version = "0.1.0";
  src = ../res/lumen-desktop/phone-approval;
  cargoLock.lockFile = ../res/lumen-desktop/phone-approval/Cargo.lock;
}
