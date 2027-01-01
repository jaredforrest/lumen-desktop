{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-settings-search-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [ ../fixture-support/controls/child_group.rs
      ./. ../fixture-support/source_hashes.rs
      ../fixture-support/private_bus.rs
    ];
  };
  sourceRoot = "source/settings-search-rust";
  cargoLock.lockFile = ./Cargo.lock;
  LUMEN_SETTINGS_SEARCH_DBUS_DAEMON = "${pkgs.dbus}/bin/dbus-daemon";
  LUMEN_SETTINGS_SEARCH_GRIM = "${pkgs.grim}/bin/grim";
}
