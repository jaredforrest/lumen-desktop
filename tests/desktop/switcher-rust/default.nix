{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-switcher-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/private_runtime.rs
      ../fixture-support/checked_group.rs
    ];
  };
  sourceRoot = "source/switcher-rust";
  env.LUMEN_LAYOUT_KEYMAP_US = pkgs.runCommand "lumen-layout-fixture-us" {} ''
    ${pkgs.libxkbcommon}/bin/xkbcli compile-keymap \
      --include ${pkgs.xkeyboard_config}/share/X11/xkb --layout us --format 1 > $out
  '';
  env.LUMEN_LAYOUT_KEYMAP_DE = pkgs.runCommand "lumen-layout-fixture-de" {} ''
    ${pkgs.libxkbcommon}/bin/xkbcli compile-keymap \
      --include ${pkgs.xkeyboard_config}/share/X11/xkb --layout de --format 1 > $out
  '';
  cargoLock.lockFile = ./Cargo.lock;
}
