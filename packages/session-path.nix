{ pkgs, rofiPackage, remoteClient, quickshell, backgroundRemoval, auth,
  services, tools, commands, sharing }:
[
  services.shortcutLayout tools.shortcutSettings sharing.shareDestinations services.filePreviewRust
  services.fileSurfacesRust services.batchRenameRust services.contextTools sharing.nearbySharing
  tools.desktopLayoutRust tools.remoteDesktopRust tools.windowPairRust tools.captureObservationRust
  tools.portalPermissionsRust remoteClient pkgs.fontconfig pkgs.hyprpicker services.personalServices
  backgroundRemoval pkgs.whisper-cpp pkgs.pipewire (pkgs.tesseract.override { enableLanguages = [
  "eng" ]; }) (pkgs.aspellWithDicts (d: [ d.en ])) pkgs.wordnet pkgs.espeak-ng pkgs.wtype
  pkgs.poppler-utils pkgs.ffmpeg-headless pkgs.util-linux services.fileClipboard
  services.fileClipboardClient services.bluetoothPower services.bluetoothPair services.desktopFiles
  services.privacyStatus services.powerStatus services.networkConnectivity services.systemControls
  services.textTools services.searchHistory services.vpnControl pkgs.wl-clipboard pkgs.glib
  pkgs.udisks2 sharing.launchApp pkgs.ddcutil pkgs.blueman pkgs.coreutils pkgs.jq pkgs.sway
  commands.focusWindow services.menuVisibility sharing.windowGeometry quickshell pkgs.foot
  pkgs.wireplumber pkgs.pavucontrol commands.hotCorners commands.spaces commands.windowOverview
  commands.networkLocations commands.trashActions services.fileTagsRust services.fileWatchRust
  sharing.clipboardHistory tools.groupControlRust sharing.desktopState sharing.shellIpc
  commands.dockDrop services.displaySettingsRust services.screenSaverRust services.inputSettingsRust
  tools.wallpaperSettingsRust commands.applicationControl commands.applicationLifecycle
  commands.fileAlias auth.lock pkgs.swaylock pkgs.xdg-utils pkgs.trash-cli services.appearance
  services.nixSettings rofiPackage
]
