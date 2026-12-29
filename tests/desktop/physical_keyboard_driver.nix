{ pkgs }:
(import ../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-test-physical-keyboard";
  version = "0.1.0";
  src = ./keyboard-rust;
  cargoLock.lockFile = ./keyboard-rust/Cargo.lock;
  postPatch = ''
    cp ${pkgs.wtype.src}/protocol/virtual-keyboard-unstable-v1.xml protocol.xml
  '';
  env.XKB_CLI = "${pkgs.libxkbcommon}/bin/xkbcli";
  env.XKB_ROOT = "${pkgs.xkeyboard_config}/share/X11/xkb";
}
