{ sessionOwners, nixSettings, wallpaperPreferences, inputPreferences, ... }:
{
  lumen-nix-settings = {
    Unit = {
      Description = "Build authoritative desktop Nix settings";
      PartOf = sessionOwners;
      Before = [
        "lumen-desktop-shell.service"
        "lumen-display-layout.service"
        "lumen-appearance.service"
      ];
    };
    Service = {
      Type = "oneshot";
      ExecStart = "${nixSettings}/bin/lumen-nix-settings sync";
      RemainAfterExit = true;
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-wallpaper-preferences = {
    Unit = {
      Description = "Apply selected per-display backgrounds";
      PartOf = [ "sway-session.target" ];
      After = [
        "sway-session.target"
        "lumen-nix-settings.service"
      ];
      Requires = [ "lumen-nix-settings.service" ];
    };
    Service = {
      ExecStart = "${wallpaperPreferences}/bin/lumen-wallpaper-preferences";
      Restart = "on-failure";
      RestartSec = 3;
      UMask = "0077";
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
  lumen-input-preferences = {
    Unit = {
      Description = "Apply saved per-device input preferences";
      PartOf = [ "sway-session.target" ];
      After = [
        "sway-session.target"
        "lumen-nix-settings.service"
      ];
      Requires = [ "lumen-nix-settings.service" ];
    };
    Service = {
      ExecStart = "${inputPreferences}/bin/lumen-input-preferences";
      Restart = "on-failure";
      RestartSec = 3;
      UMask = "0077";
    };
    Install.WantedBy = [ "sway-session.target" ];
  };
}
