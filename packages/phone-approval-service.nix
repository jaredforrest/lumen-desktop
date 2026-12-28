# System service factory. The consumer owns accounts, firewall and Polkit.
{ pkgs, package, account, requester, unit, listen, phone, node, owner, title, detail
, runtime ? "16min" }:
let
  policy = pkgs.writeText "lumen-approval-policy.json" (builtins.toJSON {
    inherit requester unit listen phone node owner title detail;
  });
in {
  description = "Lumen phone approval for ${unit}";
  after = [ "tailscaled.service" ];
  requires = [ "tailscaled.service" ];
  path = [ pkgs.tailscale pkgs.systemd pkgs.acl ];
  serviceConfig = {
    User = account;
    Group = account;
    ExecStart = "${package}/bin/lumen-phone-approval ${policy}";
    RuntimeDirectory = account;
    RuntimeDirectoryMode = "0711";
    RuntimeMaxSec = runtime;
    UMask = "0077";
    NoNewPrivileges = true;
    PrivateTmp = true;
    PrivateDevices = true;
    ProtectSystem = "strict";
    ProtectHome = true;
    ProtectKernelTunables = true;
    ProtectControlGroups = true;
    RestrictSUIDSGID = true;
    RestrictAddressFamilies = [ "AF_INET" "AF_UNIX" "AF_NETLINK" ];
    CapabilityBoundingSet = "";
    IPAddressDeny = "any";
    IPAddressAllow = phone;
    MemoryMax = "128M";
    TasksMax = 48;
    LimitNOFILE = 128;
    LimitCORE = 0;
  };
}
