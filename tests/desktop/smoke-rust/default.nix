{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-installed-smoke-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ./. ../fixture-support/managed_launch.rs
      ../fixture-support/controls/child_group.rs ../fixture-support/controls/launcher_env.rs ];
  };
  sourceRoot = "source/smoke-rust";
  cargoLock.lockFile = ./Cargo.lock;
  postPatch = ''
    cp ${../browser-workflows-rust/src/keyboard.rs} src/keyboard.rs
    cp -r ${../browser-workflows-rust/src/keyboard} src/keyboard
  '';
  LUMEN_SMOKE_KEYBOARD = "${import ../physical_keyboard_driver.nix { inherit pkgs; }}/bin/lumen-test-physical-keyboard";
  LUMEN_SMOKE_POINTER = "${import ../pointer_driver.nix { inherit pkgs; }}/bin/wlrctl";
}
