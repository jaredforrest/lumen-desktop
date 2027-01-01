{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-application-lifecycle";
  version = "0.1.0";
  env.RUSTFLAGS = "-D warnings";
  inherit (import ./runtime-source.nix {
    inherit pkgs;
    crate = "application-lifecycle";
    support = [ "process" ];
    extra = [ ../res/lumen-desktop/window-policy ];
  }) src sourceRoot;
  cargoLock.lockFile = ../res/lumen-desktop/application-lifecycle/Cargo.lock;
}
