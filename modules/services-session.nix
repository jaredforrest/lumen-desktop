{ lib, cfg, pkgs, sessionOwners, displayLayout, fileOperations, notifications, ... }:
{
  lumen-display-layout = {
    Unit = {
      Description = "Apply Nix monitor layouts";
      PartOf = [ "sway-session.target" ];
      After = [
        "sway-session.target"
        "lumen-nix-settings.service"
      ];
      Requires = [ "lumen-nix-settings.service" ];
    };
    Service = {
      ExecStart = "${displayLayout}/bin/lumen-display-layout";
      Restart = "on-failure";
      RestartSec = 3;
      UMask = "0077";
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-file-operations = {
    Unit = {
      Description = "Files background file operations";
      PartOf = sessionOwners;
    };
    Service = {
      ExecStart = "${fileOperations}/bin/lumen-file-operations";
      Restart = "on-failure";
      UMask = "0077";
      TimeoutStopSec = 120;
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-notifications = {
    Unit = {
      Description = "Desktop notification service and history";
      PartOf = sessionOwners;
      After = [ "lumen-nix-settings.service" ];
      Requires = [ "lumen-nix-settings.service" ];
    };
    Service = {
      Type = "dbus";
      BusName = "org.freedesktop.Notifications";
      # Nix wraps Mako as .mako-wrapped; match both executable names.
      ExecStartPre = lib.mkIf cfg.integrations.replaceExistingShell
        "-${pkgs.procps}/bin/pkill -x (mako|[.]mako-wrapped)";
      ExecStart = "${notifications}/bin/lumen-notifications serve";
      Restart = "on-failure";
      RestartSec = 2;
      UMask = "0077";
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
}
