{ lib, cfg, recovery, guard, guardPath, lockStatus, session, quickshell, ... }:
{
  lumen-session-guard = lib.mkIf recovery.supervise {
    Unit = {
      Description = "Supervise the active Lumen desktop";
      PartOf = [ "sway-session.target" ];
      After = [ "sway-session.target" ];
    };
    Service = {
      ExecStart = "${guard}/bin/lumen-session-guard ${if recovery.terminateOnFailure then "recover" else "monitor"}";
      Environment = [ "PATH=${quickshell}/bin:${guardPath}" ];
      WatchdogSec = 24;
      WatchdogSignal = "SIGKILL";
      Restart = "on-failure";
      RestartSec = 3;
      TimeoutStopSec = 4;
      NoNewPrivileges = true;
      UMask = "0077";
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-session-lock-status = lib.mkIf cfg.integrations.sessionLockStatus.enable {
    Unit = {
      Description = "Publish Lumen session lock state";
      PartOf = [ "sway-session.target" ];
      After = [ "graphical-session-pre.target" ];
      Before = [ "sway-session.target" "lumen-desktop-shell.service" ];
    };
    Service = {
      Type = "dbus";
      BusName = "org.freedesktop.ScreenSaver";
      ExecStart = "${lockStatus}/bin/lumen-session-lock-status";
      Restart = "on-failure";
      RestartSec = 2;
      TimeoutStartSec = 5;
      TimeoutStopSec = 4;
      NoNewPrivileges = true;
      RestrictAddressFamilies = "AF_UNIX";
      UMask = "0077";
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
}
