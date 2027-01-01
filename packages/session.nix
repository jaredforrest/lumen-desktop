{ pkgs, settingsPackage, user ? "user", displayName ? user, homeDirectory ? "/home/${user}", timeZone ? "UTC",
    swayPackage ? pkgs.sway, rofiPackage ? pkgs.rofi, emojiFamily ? "Noto Color Emoji",
    assets ? import ./assets.nix { inherit pkgs; },
    clipboardRetentionSeconds ? 3600, clipboardMaxItems ? 100, networkProviderPackage ? null,
    readerCommandsEnabled ? false, nearbySharingProvider ? null, nearbySharingLabel ? "Nearby Sharing",
    desktopVaultPackage ? null, shareProviders ? [] }:
let
  lib = pkgs.lib;
  remoteClient = import ./remote-client.nix { inherit pkgs; };
  quickshell = import ./quickshell-runtime.nix { inherit pkgs; };
  shellQuickshell = import ./quickshell-runtime.nix { inherit pkgs; cache = true; };
  backgroundRemoval = import ./rembg-local.nix { inherit pkgs; };
  desktopTimeZone = timeZone;
  readerCommand = import ./reader-commands.nix { inherit pkgs assets; enabled = readerCommandsEnabled; };
  auth = import ./lumen-auth.nix { inherit pkgs user displayName assets; swayPackage = swayPackage; };
  services = import ./session-services.nix {
    inherit pkgs settingsPackage desktopVaultPackage desktopTimeZone;
  };
  tools = import ./session-tools.nix {
    inherit pkgs lib services;
  };
  commands = import ./session-commands.nix {
    inherit pkgs assets networkProviderPackage auth services tools sharing actions launchers;
  };
  sharing = import ./session-sharing.nix {
    inherit pkgs clipboardRetentionSeconds clipboardMaxItems nearbySharingProvider nearbySharingLabel
      shareProviders lib quickshell tools commands;
  };
  shellLauncher = import ./session-shell.nix {
    inherit pkgs user homeDirectory rofiPackage assets nearbySharingProvider nearbySharingLabel
      remoteClient quickshell shellQuickshell backgroundRemoval auth services tools commands sharing;
  };
  actions = import ./session-actions.nix {
    inherit pkgs emojiFamily services tools sharing;
  };
  launchers = import ./session-launchers.nix {
    inherit pkgs rofiPackage services tools sharing;
  };
in {
  inherit readerCommand quickshell shellLauncher;
  inherit (commands) hotCorners spaces windowOverview wallpaperPreferences inputPreferences
    networkLocations displayLayout trashActions fileOperations focusWindow dockDrop applicationControl
    applicationLifecycle fileAlias;
  inherit (services) nixSettings appearance qtTheme qtTheme5 palette menuRuntime personalServices
    fileClipboard systemControls;
  inherit (sharing) windowGeometry desktopState shellIpc clipboardHistory launchApp openFolder;
  inherit (actions) audioKey mediaKey notifications menuCommand desktopDoctor desktopAction;
  inherit (launchers) appLauncher filesLauncher archiveLauncher remoteDesktopLauncher calendarLauncher
    settingsLauncher;
}
