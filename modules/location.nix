# Opt-in host policy: approximate network location, without retaining IP addresses or history.
{ config, lib, pkgs, ... }:
let
  cfg = config.services.lumen-location;
  service = pkgs.callPackage ../packages/location-service.nix {};
in {
  options.services.lumen-location.enable = lib.mkEnableOption "automatic local timezone and solar appearance location";
  config = lib.mkIf cfg.enable {
    time.timeZone = lib.mkForce null;
    services.timesyncd.enable = lib.mkDefault true;
    systemd.packages = [ service ];
    systemd.timers.lumen-location.wantedBy = [ "timers.target" ];
    networking.networkmanager.dispatcherScripts = [{
      source = pkgs.writeShellScript "lumen-location-network-change" ''
        case "$2" in
          up|dhcp4-change|dhcp6-change|connectivity-change)
            ${pkgs.systemd}/bin/systemctl --no-block start lumen-location.service
            ;;
        esac
      '';
    }];
  };
}
