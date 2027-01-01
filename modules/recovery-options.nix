{ lib, recovery }:
{
  supervise = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = "Supervise Lumen shell recovery and retire session-owned applications on logout.";
  };
  terminateOnFailure = lib.mkOption {
    type = lib.types.bool;
    default = recovery.supervise;
    defaultText = lib.literalExpression "config.services.lumen-desktop.integrations.shellRecovery.supervise";
    description =
      "End the affected login after sustained compositor failure or shell restart"
      + " exhaustion. Unsaved work can be lost.";
  };
  requireLockBeforeSleep = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = "Require a confirmed Lumen compositor lock before systemd sleep.";
  };
  enableFallback = lib.mkOption { type = lib.types.bool; default = true;
      description = "Open an independent recovery terminal when the shell exhausts its restart limit."; };
  fallbackPackage = lib.mkOption {
    type = lib.types.nullOr lib.types.package;
    default = null;
    description =
      "Optional consumer package exposing bin/lumen-session-recovery. The default terminal"
      + " only explains recovery and never restarts the session automatically.";
  };
}
