{ lib, config, cfg, sessionOwners, authorizationAgent, pkgs, appearance, desktopAction, appLauncher,
  readerBindings, baseDesktopKeybindings, shortcutSettings, shortcutRegistry, ... }:
{
  assertions = [{
    assertion = cfg.integrations.wifiDesktopPackage == null || !cfg.integrations.wifiVault.enable;
    message = "Choose only one Wi-Fi vault provider.";
  } {
    assertion = cfg.integrations.wifiDesktopPackage == null ||
        (cfg.integrations.wifiDesktopPackage.lumenWifiEnrollmentVersion or null) == 1;
    message = "The selected Bitwarden package must support Lumen Wi-Fi enrollment v1.";
  } {
    assertion = builtins.intersectAttrs readerBindings baseDesktopKeybindings == {};
    message = "Reader command bindings must not replace desktop shortcuts.";
  }];
  # Session UI only: the consumer retains all authentication policy.
  wayland.windowManager.sway.config.startup = lib.optionals cfg.integrations.authorization.enable [
    { command = "${authorizationAgent}/libexec/polkit-gnome-authentication-agent-1"; }
  ] ++ lib.optional cfg.shortcuts.editable {
      command = "${shortcutSettings}/bin/lumen-shortcut-runtime-witness ${shortcutRegistry}"; always = true; };
  # Own the theme declaratively, rather than keeping temporary config links.
  wayland.windowManager.sway.extraConfig = lib.mkAfter (builtins.readFile ../res/lumen-desktop/sway.conf + ''
    # libinput exposes three-finger swipes; two-finger edge gestures are not available in Sway.
    bindgesture swipe:3:left exec ${desktopAction}/bin/lumen-desktop-action notifications-open
    bindgesture swipe:3:right exec ${desktopAction}/bin/lumen-desktop-action notifications-close
  '');
  wayland.windowManager.sway.config.menu = lib.mkForce "${appLauncher}/bin/lumen-app-launcher";
  programs.rofi.theme = lib.mkForce "${config.xdg.stateHome}/lumen-desktop/launcher.rasi";
  programs.rofi.settings.display-drun = lib.mkForce "⌕";
  programs.rofi.settings.drun-display-format = lib.mkForce "{name}";
  gtk.theme = { name = lib.mkDefault "WhiteSur-Light"; package = lib.mkDefault pkgs.whitesur-gtk-theme; };
  gtk.gtk4.theme = config.gtk.theme;
  gtk.font = { name = "Interlude Variable"; size = 10; };
  # GTK reads both its own settings and the desktop portal's GSettings value.
  gtk.gtk3.extraConfig.gtk-decoration-layout = "close,minimize,maximize:";
  gtk.gtk4.extraConfig.gtk-decoration-layout = "close,minimize,maximize:";
  dconf.settings."org/gnome/desktop/wm/preferences".button-layout = "close,minimize,maximize:";
  dconf.settings."org/gnome/desktop/interface".toolkit-accessibility = true;
  dconf.settings."org/gnome/desktop/interface".font-name = "Interlude Variable 10";
  dconf.settings."org/gnome/desktop/interface".document-font-name = "Interlude Variable 10";
  dconf.settings."org/gnome/desktop/interface".color-scheme = lib.mkDefault "default";
  home.activation.lumenAppearance = lib.hm.dag.entryAfter [ "dconfSettings" ] ''
    $DRY_RUN_CMD ${appearance}/bin/lumen-appearance
  '';
  systemd.user.services.lumen-appearance = {
    Unit = { Description = "Scheduled desktop appearance"; After = [ "graphical-session.target" ];
        PartOf = sessionOwners; };
    Service = { Type = "oneshot"; ExecStart = "${appearance}/bin/lumen-appearance"; };
  };
  systemd.user.timers.lumen-appearance = {
    Unit.PartOf = sessionOwners;
    Timer = { OnActiveSec = "2s"; OnUnitActiveSec = "60s"; AccuracySec = "1s"; };
    Install.WantedBy = [ "graphical-session.target" ];
  };
}
