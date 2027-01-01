{ pkgs }:
(import ./owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-application-control";
  version = "0.1.0";
  inherit (import ./runtime-source.nix {
    inherit pkgs;
    crate = "application-control";
    support = [ "process" ];
  }) src sourceRoot;
  cargoLock.lockFile = ../res/lumen-desktop/application-control/Cargo.lock;
  buildInputs = [ pkgs.libxcb ];
  nativeCheckInputs = [ pkgs.sway pkgs.coreutils ];
}
