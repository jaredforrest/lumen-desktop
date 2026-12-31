{ pkgs, privateBus, browserPipeChild, quickshell, settings, session }:
[
  pkgs.bash
  pkgs.nodejs
  privateBus
  browserPipeChild
  quickshell
  (import ../tests/desktop/input-pane-rust {
    inherit pkgs;
  })
  (import ../tests/desktop/portal-permission-provider-rust {
    inherit pkgs;
  })
  (import ../tests/desktop/portal-pane-rust { inherit pkgs; })
  (pkgs.callPackage ../packages/file-tags.nix { })
  (pkgs.callPackage ../packages/file-watch.nix { })
  (pkgs.callPackage ../packages/file-preview.nix { })
  (pkgs.callPackage ../packages/file-jobs-rust.nix { })
  session.shellLauncher
  session.launchApp
  session.openFolder
  (pkgs.callPackage ../packages/hot-corners.nix { })
  (pkgs.callPackage ../packages/desktop-layout.nix { })
  (pkgs.callPackage ../packages/remote-desktop.nix { })
  (pkgs.callPackage ../packages/window-pair.nix { })
  (pkgs.callPackage ../packages/capture-observation.nix { })
  (pkgs.callPackage ../packages/portal-permissions.nix { })
  (pkgs.callPackage ../packages/reader-commands-rust.nix { })
  (pkgs.callPackage ../packages/notifications-runtime.nix { })
  (pkgs.callPackage ../packages/airdrop-consent.nix { })
  (pkgs.callPackage ../packages/airdrop-ui.nix { })
  (pkgs.callPackage ../packages/wallpaper-settings.nix { })
  (pkgs.callPackage ../packages/input-settings.nix { })
  (pkgs.callPackage ../packages/screen-saver.nix { })
  (pkgs.callPackage ../packages/display-settings.nix { })
  (pkgs.callPackage ../packages/file-alias.nix { })
  (pkgs.callPackage ../packages/dock-drop.nix { })
  (pkgs.callPackage ../packages/shortcuts.nix { })
  (pkgs.callPackage ../packages/appearance-rust.nix { })
  (pkgs.callPackage ../packages/power-status.nix { })
  (pkgs.callPackage ../packages/network-connectivity.nix { })
  (pkgs.callPackage ../packages/native-window-preferences-rust.nix { })
  (pkgs.callPackage ../packages/search-history.nix {
    nixSettings = settings;
  })
  (pkgs.callPackage ../packages/vpn-control.nix { })
  (pkgs.callPackage ../packages/shell-ipc.nix { })
  (pkgs.callPackage ../packages/nearby-sharing.nix { })
  pkgs.dbus
  pkgs.git
  pkgs.glib
  pkgs.procps
  pkgs.coreutils
  pkgs.util-linux
]
