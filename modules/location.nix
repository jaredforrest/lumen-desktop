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
      source = pkgs.writeTextFile {
        name = "lumen-location-network-change";
        executable = true;
        text = ''
          #!${pkgs.nushell}/bin/nu --no-config-file
          def main [interface: string, event: string] {
            if $event in [up dhcp4-change dhcp6-change connectivity-change] {
              ^${pkgs.systemd}/bin/systemctl --no-block start lumen-location.service
            }
          }
        '';
      };
    }];
  };
}
