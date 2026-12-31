{ lib, cfg, recovery, sessionOwners, assets, session, personalServices, shortcutEditor,
  shortcutRegistry, ... }:
{
  systemd.user.services.lumen-wifi-vault-sync = lib.mkIf cfg.integrations.wifiVault.enable {
    Unit = { Description = "Sync Bitwarden Wi-Fi passwords to the offline network cache";
        After = [ "graphical-session.target" ]; };
    Service = { Type = "oneshot"; ExecStart = "${session.systemControls}/bin/lumen-system-controls wifi-vault-retry";
        UMask = "0077"; TimeoutStartSec = "5min"; StandardOutput = "null"; };
  };
  # Adopt the same owned unit names after a live, per-user installation.
  xdg.configFile = {
    "systemd/user/app-lumen-desktop-.scope.d/session.conf" = lib.mkIf recovery.supervise {
      text = ''
        [Unit]
        PartOf=sway-session.target
        Requisite=sway-session.target
        After=sway-session.target
      '';
    };
    "foot/foot.ini".source = "${assets}/foot.ini";
    "lumen-desktop/shortcuts.json".source = shortcutRegistry;
    "lumen-desktop/shortcut-editor.json".source = shortcutEditor;
  } // lib.optionalAttrs cfg.integrations.wifiVault.enable {
    "systemd/user/lumen-wifi-vault-sync.service".force = true;
    "systemd/user/lumen-wifi-vault-sync.timer".force = true;
  };
  systemd.user.timers.lumen-wifi-vault-sync = lib.mkIf cfg.integrations.wifiVault.enable {
    Unit.Description = "Retry Wi-Fi password sync when Bitwarden is unlocked";
    Timer = { OnBootSec = "2min"; OnUnitInactiveSec = "5min"; RandomizedDelaySec = "15s"; };
    Install.WantedBy = [ "graphical-session.target" ];
  };
  systemd.user.services.lumen-calendar-sync = lib.mkIf cfg.integrations.calendar.enable {
    Unit = {
      Description = "Sync connected iCloud and Google calendars";
      After = [ "graphical-session.target" ];
      PartOf = sessionOwners;
    };
    Service = {
      Type = "oneshot";
      ExecStart = "${personalServices}/bin/lumen-calendar --sync-background";
      TimeoutStartSec = "125s";
      UMask = "0077";
    };
  };
  systemd.user.timers.lumen-calendar-sync = lib.mkIf cfg.integrations.calendar.enable {
    Unit.PartOf = sessionOwners;
    Timer = { OnActiveSec = "2min"; OnUnitInactiveSec = "15min"; RandomizedDelaySec = "30s"; };
    Install.WantedBy = [ "graphical-session.target" ];
  };
}
