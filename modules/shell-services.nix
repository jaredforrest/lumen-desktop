{ lib, cfg, recovery, sessionOwners, pkgs, shellCache, shellCachePath, shellRecovery, shellLauncher,
  ... }:
{
  lumen-shell-cache = lib.mkIf (shellCache != null) {
    Unit = {
      Description = "Prepare the compiled Lumen shell cache";
      ConditionPathExists = "!${shellCachePath}/.precompiled";
      Before = [ "lumen-desktop-shell.service" ];
    };
    Service = {
      Type = "oneshot";
      Environment = [ "QML_DISK_CACHE_PATH=${shellCachePath}" ];
      ExecStart = "${pkgs.nushell}/bin/nu --no-config-file ${./install-cache.nu} ${pkgs.coreutils}/bin ${shellCache}";
    };
    Install.WantedBy = [ "lumen-nix-settings.service" "lumen-desktop-shell.service" ];
  };
  lumen-desktop-shell = {
    Unit = {
      Description = "Lumen-style desktop menu bar and Dock";
      StartLimitIntervalSec = 60;
      StartLimitBurst = 3;
      OnFailure = lib.optional cfg.integrations.shellRecovery.enableFallback "lumen-desktop-recovery.service";
      PartOf = sessionOwners;
      After = [ "graphical-session.target" "lumen-file-operations.service" "lumen-nix-settings.service" ];
      Wants = [ "lumen-notifications.service" "lumen-file-operations.service" ];
      Requires = [ "lumen-nix-settings.service" ];
    };
    Service = {
      ExecStart = if cfg.diagnostics.profileLogin then
        "${import ../packages/login-profile.nix { inherit pkgs; }}/bin/lumen-login-profile launch "
        + "${shellLauncher}/bin/lumen-desktop-shell "
        + "${pkgs.qt6.qtdeclarative}/bin/qmlprofiler ${pkgs.systemd}/bin/systemctl"
        else "${shellLauncher}/bin/lumen-desktop-shell";
      Restart = if recovery.supervise then "always" else "on-failure";
      TimeoutStopSec = lib.mkIf recovery.supervise 4;
      RestartSec = 2;
    } // lib.optionalAttrs (shellCache != null) {
      Environment = [ "QML_DISK_CACHE_PATH=${shellCachePath}" ];
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-desktop-recovery = lib.mkIf cfg.integrations.shellRecovery.enableFallback {
    Unit = { Description = "Independent desktop recovery terminal"; PartOf = sessionOwners; };
    Service = { Environment = lib.optional recovery.terminateOnFailure "LUMEN_RECOVERY_LOGOUT=1"; Type = "exec";
        ExecStart = "${shellRecovery}/bin/lumen-session-recovery"; Restart = "no"; UMask = "0077"; };
  };
}
