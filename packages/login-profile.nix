{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-login-profile";
  version = "0.1.0";
  src = ../res/login-profile;
  cargoLock.lockFile = ../res/login-profile/Cargo.lock;
}
