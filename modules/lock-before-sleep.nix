{ guard, guardPath, desktopUser, lib }:
{
  description = "Require compositor lock before sleep";
  requiredBy = [ "sleep.target" ];
  before = [ "sleep.target" ];
  serviceConfig = {
    User = desktopUser;
    Type = "oneshot";
    ExecStart = "${guard}/bin/lumen-session-guard prepare";
    TimeoutStartSec = 12;
    NoNewPrivileges = true;
  };
  environment.PATH = lib.mkForce guardPath;
}
