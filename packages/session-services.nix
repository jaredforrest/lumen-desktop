{ pkgs, settingsPackage, desktopVaultPackage, desktopTimeZone }:
let
  nixSettings = settingsPackage;
  appearance = import ../packages/lumen-appearance.nix { inherit pkgs nixSettings searchHistory; };
  qtTheme = import ../packages/lumen-qt-theme.nix { inherit pkgs; };
  shellTheme = import ./lumen-qt-theme.nix { inherit pkgs; shell = true; };
  qtTheme5 = import ../packages/lumen-qt-theme.nix { inherit pkgs; qt6 = false; };
  palette = builtins.fromJSON (builtins.readFile ../res/lumen-desktop/appearance/palette.json);
  menuRuntime = import ../packages/global-menu-runtime.nix { inherit pkgs; };
  menuVisibility = pkgs.callPackage ./menu-visibility.nix { };
  personalServices = import ../packages/lumen-personal-services.nix { inherit pkgs; timeZone = desktopTimeZone; };
  fileClipboard = import ../packages/clipboard-wire.nix { inherit pkgs; };
  fileClipboardClient = pkgs.callPackage ./file-clipboard-client.nix { };
  bluetoothPower = pkgs.callPackage ./bluetooth-power.nix { };
  bluetoothPair = pkgs.callPackage ./bluetooth-pair.nix { };
  desktopFiles = pkgs.callPackage ./desktop-files.nix { };
  filePreviewRust = pkgs.callPackage ./file-preview.nix { };
  fileSurfacesRust = pkgs.callPackage ./file-surfaces-rust-wip.nix { };
  batchRenameRust = pkgs.callPackage ./batch-rename.nix { };
  fileJobsRust = pkgs.callPackage ./file-jobs-rust.nix { };
  fileTagsRust = pkgs.callPackage ./file-tags.nix { };
  fileWatchRust = pkgs.callPackage ./file-watch.nix { };
  privacyStatus = pkgs.callPackage ./privacy-status.nix { };
  powerStatus = pkgs.callPackage ./power-status.nix { };
  networkConnectivity = pkgs.callPackage ./network-connectivity.nix { };
  systemControls = pkgs.callPackage ./system-controls.nix {
      inherit desktopVaultPackage bluetoothPower powerStatus networkConnectivity; };
  contextTools = pkgs.callPackage ./context-tools.nix { };
  textTools = pkgs.callPackage ./text-tools.nix { inherit nixSettings contextTools; };
  searchHistory = pkgs.callPackage ./search-history.nix { inherit nixSettings; };
  vpnControl = pkgs.callPackage ./vpn-control.nix { };
  fileAliasRust = pkgs.callPackage ./file-alias.nix { };
  dockDropRust = pkgs.callPackage ./dock-drop.nix { };
  displaySettingsRust = pkgs.callPackage ./display-settings.nix { };
  screenSaverRust = pkgs.callPackage ./screen-saver.nix { };
  inputSettingsRust = pkgs.callPackage ./input-settings.nix { };
  shortcutLayout = pkgs.callPackage ./shortcut-layout.nix { };
  shortcutSettingsRust = pkgs.callPackage ./shortcut-settings.nix { };
  shortcutValidator = pkgs.callPackage ./shortcuts.nix { };
in {
  inherit nixSettings appearance qtTheme shellTheme qtTheme5 palette menuRuntime menuVisibility
    personalServices fileClipboard fileClipboardClient bluetoothPower bluetoothPair desktopFiles
    filePreviewRust fileSurfacesRust batchRenameRust fileJobsRust fileTagsRust fileWatchRust
    privacyStatus powerStatus networkConnectivity systemControls contextTools textTools searchHistory
    vpnControl fileAliasRust dockDropRust displaySettingsRust screenSaverRust inputSettingsRust
    shortcutLayout shortcutSettingsRust shortcutValidator;
}
