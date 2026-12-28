{ pkgs, system, settings, session, auth, profileBridge, ... }:
{
  nu-launchers = builtins.derivation {
    name = "lumen-nu-launchers";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [
      "${../tests/project/nu_launchers.nu}"
      "${session.hotCorners}/bin/lumen-hot-corners"
      "${session.spaces}/bin/lumen-spaces"
      "${session.windowOverview}/bin/lumen-window-overview"
      "${session.wallpaperPreferences}/bin/lumen-wallpaper-preferences"
      "${session.inputPreferences}/bin/lumen-input-preferences"
      "${session.displayLayout}/bin/lumen-display-layout"
      "${session.trashActions}/bin/lumen-trash-actions"
      "${session.fileOperations}/bin/lumen-file-operations"
      "${session.applicationLifecycle}/bin/lumen-application-lifecycle"
      "${session.applicationControl}/bin/lumen-application-control"
      "${session.fileAlias}/bin/lumen-file-alias"
      "${session.dockDrop}/bin/lumen-dock-drop"
      "${session.windowGeometry}/bin/lumen-window-geometry"
      "${session.clipboardHistory}/bin/lumen-clipboard-history"
      "${session.shellIpc}/bin/lumen-shell-ipc"
      "${session.desktopState}/bin/lumen-desktop-state"
      "${session.notifications}/bin/lumen-notifications"
      "${session.filesLauncher}/bin/lumen-files"
      "${session.remoteDesktopLauncher}/bin/lumen-remote-desktop"
      "${session.calendarLauncher}/bin/lumen-calendar-app"
      "${session.settingsLauncher}/bin/lumen-system-settings"
      "${session.audioKey}/bin/lumen-audio-key"
      "${session.desktopAction}/bin/lumen-desktop-action"
      "${session.appLauncher}/bin/lumen-app-launcher"
      "${session.readerCommand}/bin/lumen-reader-command"
      "${session.appearance}/bin/lumen-appearance"
      "${session.nixSettings}/bin/lumen-nix-settings"
      "${session.personalServices}/bin/lumen-google-calendar-setup"
      "${session.personalServices}/bin/lumen-calendar"
      "${session.personalServices}/bin/lumen-google-calendar-sync"
      "${session.personalServices}/bin/lumen-icloud-setup"
      "${session.desktopDoctor}/bin/lumen-desktop-doctor"
      "${profileBridge}/bin/lumen-native-profile"
      "${auth.greeterClient}"
      "${auth.greeter}/bin/lumen-greeter"
      "${auth.activateLogin}/bin/lumen-auth-activate-login"
      "${auth.lock}/bin/lumen-lock"
      "${pkgs.callPackage ../packages/file-preview.nix { }}/bin/lumen-file-preview"
      "${pkgs.callPackage ../packages/search-history.nix { nixSettings = settings; }}/bin/lumen-search-history"
      "${pkgs.callPackage ../packages/menu-bridge.nix { }}/bin/lumen-menu-bridge"
      "${session.systemControls}/bin/lumen-system-controls"
      "${pkgs.callPackage ../packages/privacy-status.nix { }}/bin/lumen-privacy-status"
      "${pkgs.callPackage ../packages/menu-visibility.nix { }}/bin/lumen-menu-visibility"
      "${pkgs.callPackage ../packages/desktop-files.nix { }}/bin/lumen-desktop-files"
      "${session.focusWindow}/bin/lumen-focus-window"
      "${pkgs.callPackage ../packages/bluetooth-power.nix { }}/bin/lumen-bluetooth-power"
    ];
    PATH = pkgs.lib.makeBinPath [ pkgs.nushell pkgs.coreutils pkgs.binutils ];
  };
}
