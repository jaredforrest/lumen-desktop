{ lib, config, cfg, sessionOwners, pkgs, hotCorners, spaces, wallpaperPreferences, inputPreferences,
  nixSettings, displayLayout, fileOperations, clipboardHistory, notifications, ... }:
{
  lumen-hot-corners = {
    Unit = { Description = "Native corner action policy"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" ]; };
    Service = { ExecStart = "${hotCorners}/bin/lumen-hot-corners watch"; Restart = "on-failure"; RestartSec = 2; UMask = "0077"; Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ]; };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-spaces = {
    Unit = { Description = "Application desktop assignments and recent desktop order"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" ]; };
    Service = { ExecStart = "${spaces}/bin/lumen-spaces watch"; Restart = "on-failure"; RestartSec = 2; UMask = "0077"; Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ]; };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-clipboard-history = lib.mkIf cfg.integrations.clipboard.enable {
    Unit = { Description = "Opt-in ephemeral text clipboard history"; PartOf = sessionOwners; After = [ "sway-session.target" ]; ConditionPathExists = "${config.xdg.stateHome}/lumen-desktop/clipboard/consent"; };
    Service = { ExecStart = "${clipboardHistory}/bin/lumen-clipboard-history watch"; Restart = "on-failure"; RestartSec = 2; UMask = "0077"; Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ]; StandardOutput = "null"; };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-nix-settings = {
    Unit = { Description = "Build authoritative desktop Nix settings"; PartOf = sessionOwners; Before = [ "lumen-desktop-shell.service" "lumen-display-layout.service" "lumen-appearance.service" ]; };
    Service = { Type = "oneshot"; ExecStart = "${nixSettings}/bin/lumen-nix-settings sync"; RemainAfterExit = true; };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-wallpaper-preferences = {
    Unit = { Description = "Apply selected per-display backgrounds"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" "lumen-nix-settings.service" ]; Requires = [ "lumen-nix-settings.service" ]; };
    Service = { ExecStart = "${wallpaperPreferences}/bin/lumen-wallpaper-preferences"; Restart = "on-failure"; RestartSec = 3; UMask = "0077"; };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-input-preferences = {
    Unit = { Description = "Apply saved per-device input preferences"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" "lumen-nix-settings.service" ]; Requires = [ "lumen-nix-settings.service" ]; };
    Service = { ExecStart = "${inputPreferences}/bin/lumen-input-preferences"; Restart = "on-failure"; RestartSec = 3; UMask = "0077"; };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-display-layout = {
    Unit = { Description = "Apply Nix monitor layouts"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" "lumen-nix-settings.service" ]; Requires = [ "lumen-nix-settings.service" ]; };
    Service = { ExecStart = "${displayLayout}/bin/lumen-display-layout"; Restart = "on-failure"; RestartSec = 3; UMask = "0077"; };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-file-operations = {
    Unit = { Description = "Files background file operations"; PartOf = sessionOwners; };
    Service = { ExecStart = "${fileOperations}/bin/lumen-file-operations"; Restart = "on-failure"; UMask = "0077"; TimeoutStopSec = 120; };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-notifications = {
    Unit = { Description = "Desktop notification service and history"; PartOf = sessionOwners; After = [ "lumen-nix-settings.service" ]; Requires = [ "lumen-nix-settings.service" ]; };
    Service = {
      Type = "dbus";
      BusName = "org.freedesktop.Notifications";
      # Nix wraps Mako as .mako-wrapped; match both executable names.
      ExecStartPre = lib.mkIf cfg.integrations.replaceExistingShell "-${pkgs.procps}/bin/pkill -x (mako|[.]mako-wrapped)";
      ExecStart = "${notifications}/bin/lumen-notifications serve";
      Restart = "on-failure";
      RestartSec = 2;
      UMask = "0077";
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  # Prepare a new cache alongside settings. A shell started on its own
  # also requests the job. Cache failure leaves Qt free to compile normally.
}
