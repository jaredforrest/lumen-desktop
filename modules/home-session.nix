{ lib, cfg, assets, auth, pkgs, session, readerCommand, networkLocations, quickshell, nixSettings,
  appearance, qtTheme, qtTheme5, personalServices, desktopState, clipboardHistory, launchApp,
  shellLauncher, audioKey, notifications, menuCommand, desktopDoctor, desktopAction, appLauncher,
  filesLauncher, archiveLauncher, remoteDesktopLauncher, calendarLauncher, settingsLauncher,
  desktopKeybindings, ... }:
{
  wayland.windowManager.sway.config.keybindings = lib.mkOptionDefault (desktopKeybindings // {
    "Mod4+n" = lib.mkForce desktopKeybindings."Mod4+n";
  });

  # Use HM's Qt plugin discovery, but let the patched adapter choose its style
  # dynamically. HM's gnome preset requires a static QT_STYLE_OVERRIDE.
  qt.enable = true;
  home.sessionVariables.QT_QPA_PLATFORMTHEME = "gnome";
  systemd.user.sessionVariables.QT_QPA_PLATFORMTHEME = "gnome";
  home.packages = [
    readerCommand networkLocations clipboardHistory desktopState remoteDesktopLauncher auth.lock
    calendarLauncher personalServices qtTheme qtTheme5 desktopDoctor menuCommand desktopAction
    launchApp notifications audioKey pkgs.trash-cli filesLauncher archiveLauncher settingsLauncher
    pkgs.ddcutil pkgs.foot quickshell shellLauncher appearance nixSettings appLauncher
  ] ++ lib.optionals (cfg.integrations.wifiDesktopPackage != null) [
    cfg.integrations.wifiDesktopPackage
    (import ../packages/wifi-enrollment.nix { inherit pkgs; })
  ];
  # Consumers explicitly opt in to replacing competing bar services.
  programs.waybar.systemd.enable = lib.mkIf cfg.integrations.replaceExistingShell (lib.mkForce false);
  wayland.windowManager.sway.config.output."*".bg = lib.mkDefault "${assets}/shell/wallpaper.png fill";
  services.mako.enable = lib.mkIf cfg.integrations.replaceExistingShell (lib.mkForce false);
  xdg.dataFile."dbus-1/services/org.freedesktop.Notifications.service".text = ''
    [D-BUS Service]
    Name=org.freedesktop.Notifications
    Exec=${notifications}/bin/lumen-notifications serve
    SystemdService=lumen-notifications.service
  '';

  # Sway's idle manager issues swaymsg commands, so keep it in the Sway session.
  services.swayidle.systemdTargets = [ "sway-session.target" ];
}
