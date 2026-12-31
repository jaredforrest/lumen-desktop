{ lib, cfg, sessionOwners, config, hotCorners, spaces, clipboardHistory, ... }:
{
  lumen-hot-corners = {
    Unit = {
      Description = "Native corner action policy";
      PartOf = [ "sway-session.target" ];
      After = [ "sway-session.target" ];
    };
    Service = {
      ExecStart = "${hotCorners}/bin/lumen-hot-corners watch";
      Restart = "on-failure";
      RestartSec = 2;
      UMask = "0077";
      Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ];
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-spaces = {
    Unit = {
      Description = "Application desktop assignments and recent desktop order";
      PartOf = [ "sway-session.target" ];
      After = [ "sway-session.target" ];
    };
    Service = {
      ExecStart = "${spaces}/bin/lumen-spaces watch";
      Restart = "on-failure";
      RestartSec = 2;
      UMask = "0077";
      Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ];
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-clipboard-history = lib.mkIf cfg.integrations.clipboard.enable {
    Unit = {
      Description = "Opt-in ephemeral text clipboard history";
      PartOf = sessionOwners;
      After = [ "sway-session.target" ];
      ConditionPathExists = "${config.xdg.stateHome}/lumen-desktop/clipboard/consent";
    };
    Service = {
      ExecStart = "${clipboardHistory}/bin/lumen-clipboard-history watch";
      Restart = "on-failure";
      RestartSec = 2;
      UMask = "0077";
      Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ];
      StandardOutput = "null";
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
}
