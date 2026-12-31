{ lib, cfg, pkgs }:
{
  enable = lib.mkEnableOption "Lumen desktop session";
  packageSet = lib.mkOption {
    type = lib.types.pkgs;
    default = pkgs;
    description = "Package set for the desktop session, independently of the host OS package set.";
  };
  user = lib.mkOption { type = lib.types.str; description = "Desktop login user."; };
  displayName = lib.mkOption { type = lib.types.str; default = cfg.user;
      description = "Name shown by the greeter and lock screen."; };
  diagnostics.profileLogin = lib.mkEnableOption "one private QML login trace (subsequent logins run normally)";
  settingsPackage = lib.mkOption { type = lib.types.package;
      description = "Host settings command implementing the settings JSON contract."; };
  shortcuts = import ./shortcut-options.nix { inherit lib; };
  appearance = {
    icons = lib.mkOption { type = lib.types.nullOr lib.types.path; default = null;
        description = "Optional icon directory; supplied by the consumer, never bundled by this module."; };
    brandMark = lib.mkOption { type = lib.types.nullOr lib.types.path; default = null; };
    wallpaper = lib.mkOption { type = lib.types.path; default = ../res/lumen-desktop/shell/wallpaper.png; };
    emojiFamily = lib.mkOption { type = lib.types.str; default = "Noto Color Emoji"; };
  };
  integrations = import ./integration-options.nix { inherit lib; recovery = cfg.integrations.shellRecovery; };
}
