{ pkgs, system, self, quickshell, settings, session, privateBus, browserPipeChild, ... }:
{
  group-presentation-schema = let
    evaluate = values: import ../packages/desktop-settings-schema.nix { inherit (pkgs) lib; inherit values; };
    rejects = value: !(builtins.tryEval (builtins.deepSeq (evaluate { windows.groupWindowMode = value; }) true))
        .success;
  in assert (evaluate { }).windows.groupWindowMode == "all_together";
     assert (evaluate { windows.groupWindowMode = "one_at_a_time"; }).windows.groupWindowMode == "one_at_a_time";
     assert rejects true && rejects 1 && rejects null && rejects "one" && rejects "ONE_AT_A_TIME";
     pkgs.writeText "lumen-group-presentation-schema" "passed";
  placement-schema = let
    evaluate = values: import ../packages/desktop-settings-schema.nix { inherit (pkgs) lib; inherit values; };
    defaults = evaluate { };
    enabled = evaluate { windows.rememberOwnedGeometry = true; };
    edited = evaluate { windows = { rememberOwnedGeometry = true; tileGap = 12; }; };
    rejects = value: !(builtins.tryEval (builtins.deepSeq (evaluate { windows.rememberOwnedGeometry = value; }) true))
        .success;
  in assert defaults.windows.rememberOwnedGeometry == false;
     assert enabled.windows.rememberOwnedGeometry == true && enabled.windows.tileGap == 8;
     assert edited.windows.rememberOwnedGeometry == true && edited.windows.tileGap == 12;
     assert rejects 1 && rejects "true" && rejects null;
     pkgs.writeText "lumen-placement-schema" "passed";
  session-recovery-fallback = let
    fixture = import ../tests/desktop/session-recovery-rust { inherit pkgs; };
    recovery = import ../packages/session-recovery.nix {
      inherit pkgs;
      systemctl = "${fixture}/bin/systemctl";
      terminal = "${fixture}/bin/foot";
      shell = "${fixture}/bin/recovery-shell";
    };
  in pkgs.runCommand "lumen-session-recovery-fallback" { } ''
    ${fixture}/bin/lumen-session-recovery-fixture --command ${recovery}/bin/lumen-session-recovery
    touch $out
  '';
  transport-frame-fixture = import ../tests/desktop/transport-frame-rust { inherit pkgs; };
  backend-units = let
    inputs = [ pkgs.bash pkgs.nodejs privateBus browserPipeChild quickshell (import ../tests/desktop/input-pane-rust { inherit pkgs; }) (import ../tests/desktop/portal-permission-provider-rust { inherit pkgs; }) (import ../tests/desktop/portal-pane-rust { inherit pkgs; }) (pkgs.callPackage ../packages/file-tags.nix { }) (pkgs.callPackage ../packages/file-watch.nix { }) (pkgs.callPackage ../packages/file-preview.nix { }) (pkgs.callPackage ../packages/file-jobs-rust.nix { }) session.shellLauncher session.launchApp session.openFolder (pkgs.callPackage ../packages/hot-corners.nix { }) (pkgs.callPackage ../packages/desktop-layout.nix { }) (pkgs.callPackage ../packages/remote-desktop.nix { }) (pkgs.callPackage ../packages/window-pair.nix { }) (pkgs.callPackage ../packages/capture-observation.nix { }) (pkgs.callPackage ../packages/portal-permissions.nix { }) (pkgs.callPackage ../packages/reader-commands-rust.nix { }) (pkgs.callPackage ../packages/notifications-runtime.nix { }) (pkgs.callPackage ../packages/airdrop-consent.nix { }) (pkgs.callPackage ../packages/airdrop-ui.nix { }) (pkgs.callPackage ../packages/wallpaper-settings.nix { }) (pkgs.callPackage ../packages/input-settings.nix { }) (pkgs.callPackage ../packages/screen-saver.nix { }) (pkgs.callPackage ../packages/display-settings.nix { }) (pkgs.callPackage ../packages/file-alias.nix { }) (pkgs.callPackage ../packages/dock-drop.nix { }) (pkgs.callPackage ../packages/shortcuts.nix { }) (pkgs.callPackage ../packages/appearance-rust.nix { }) (pkgs.callPackage ../packages/power-status.nix { }) (pkgs.callPackage ../packages/network-connectivity.nix { }) (pkgs.callPackage ../packages/native-window-preferences-rust.nix { }) (pkgs.callPackage ../packages/search-history.nix { nixSettings = settings; }) (pkgs.callPackage ../packages/vpn-control.nix { }) (pkgs.callPackage ../packages/shell-ipc.nix { }) (pkgs.callPackage ../packages/nearby-sharing.nix { }) pkgs.dbus pkgs.git pkgs.glib pkgs.procps pkgs.coreutils pkgs.util-linux ];
  in builtins.derivation {
    name = "lumen-backend-units";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [ "${../tests/project/backend_units.nu}" "${import ../packages/model-source.nix { inherit pkgs; root = self; }}" ];
    PATH = pkgs.lib.makeBinPath ([ pkgs.nushell ] ++ inputs);
    LUMEN_SHELL_IPC_BIN = "${pkgs.callPackage ../packages/shell-ipc.nix { }}/bin/lumen-shell-ipc";
  };
}
