{ pkgs }:
(import ../../../packages/owned-rust.nix { inherit pkgs; }) {
  pname = "lumen-desktop-policy-fixture";
  version = "0.1.0";
  src = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ./.
      ../fixture-support/private_runtime.rs
      ../fixture-support/checked_group.rs
      ../file_transfer_portal.rs
    ];
  };
  sourceRoot = "source/desktop-policy-rust";
  cargoLock.lockFile = ./Cargo.lock;
  env.LUMEN_DBUS_DAEMON = "${pkgs.dbus}/bin/dbus-daemon";
  env.LUMEN_GRIM = "${pkgs.grim}/bin/grim";
  env.LUMEN_SHELL_SOURCE_DIR = "${import ../../../packages/model-source.nix { inherit pkgs; }}/shell";
  postInstall = ''
    mkdir -p "$out/share/lumen-desktop-policy-fixture"
    cp application.qml lifecycle.qml display_recovery.qml owned_geometry.qml owned_components.qml \
      owned_inactive.qml typography.qml desktop_typography.qml utility_typography.qml \
      calendar_detail_typography.qml overview_typography.qml folder_stack.qml launcher_typography.qml \
      shared_control_typography.qml essential_dialog.qml essential_dialog_offscreen.qml dock_motion.qml \
      reduced_motion.qml semantic_state.qml live_overlay.qml OverlayShell.qml pointer_retirement.qml \
      window_controls_client.qml window_controls_dock.qml minimized_dock.qml dock_offer_peer.qml \
      dock_offer_dock.qml "$out/share/lumen-desktop-policy-fixture/"
  '';
}
