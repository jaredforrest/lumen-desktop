{ pkgs, privateBus }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-desktop-surface-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/harness_checks.rs
      ../file_transfer_portal.rs
      ../fixture-support/controls/child_group.rs
      ../fixture-support/new_session.rs
      ../fixture-support/logged_process.rs
    ];
  };
  sourceRoot = "source/desktop-surface-rust";
  cargoLock.lockFile = ./Cargo.lock;
  nativeBuildInputs = [ pkgs.pkg-config ];
  buildInputs = [ pkgs.gtk3 ];
  LUMEN_FIXTURE_SOFTWARE_DRIVER = "${pkgs.mesa}";
  LUMEN_FIXTURE_DBUS_RUN_SESSION = "${privateBus}/bin/dbus-run-session";
  LUMEN_FIXTURE_GRIM = "${pkgs.grim}/bin/grim";
  LUMEN_FIXTURE_FONTCONFIG = (import ../../../packages/font-configuration.nix { inherit pkgs; }) {
    fontDirectories =
        [ "${pkgs.callPackage ../../../packages/interlude.nix {}}/share/fonts" "${pkgs.dejavu_fonts}/share/fonts" ];
  };
}
