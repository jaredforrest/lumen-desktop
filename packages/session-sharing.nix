{ pkgs, clipboardRetentionSeconds, clipboardMaxItems, nearbySharingProvider, nearbySharingLabel,
  shareProviders, lib, quickshell, tools, commands }:
let
  inherit (tools) stateRust nuExec;
  inherit (commands) windowGeometryRust;
  windowGeometry = nuExec { name = "lumen-window-geometry"; command = "${windowGeometryRust}/bin/lumen-window-geometry";
      runtimeInputs = [ pkgs.sway ]; };
  clipboardObserver = import ./clipboard-wire.nix { inherit pkgs; };
  clipboardHistoryRust = pkgs.callPackage ./clipboard-history.nix { };
  clipboardHistory = nuExec {
    name = "lumen-clipboard-history";
    command = "${clipboardHistoryRust}/bin/lumen-clipboard-history";
    runtimeInputs = [ clipboardObserver pkgs.wl-clipboard pkgs.systemd pkgs.coreutils ];
    setup = ''
      $env.LUMEN_CLIPBOARD_RETENTION_SECONDS = ($env.LUMEN_CLIPBOARD_RETENTION_SECONDS? | default "${
        toString clipboardRetentionSeconds
      }")
      $env.LUMEN_CLIPBOARD_MAX_ITEMS = ($env.LUMEN_CLIPBOARD_MAX_ITEMS? | default "${toString clipboardMaxItems}")
    '';
  };
  shellIpcRust = pkgs.callPackage ./shell-ipc.nix { };
  shellIpc = nuExec {
    name = "lumen-shell-ipc";
    command = "${shellIpcRust}/bin/lumen-shell-ipc";
    runtimeInputs = [ pkgs.systemd quickshell ];
    arguments = "--systemctl ${pkgs.systemd}/bin/systemctl --quickshell ${quickshell}/bin/quickshell -- ...$args";
  };
  desktopState = nuExec { name = "lumen-desktop-state"; command = "${stateRust}/bin/lumen-desktop-state";
      runtimeInputs = [ pkgs.sway ]; };
  launchApp = import ./launch-app.nix { inherit pkgs; };
  openFolder = import ./open-folder.nix { inherit pkgs; };
  nearbySharing = pkgs.callPackage ./nearby-sharing.nix { };
  shareDestinationEntries = (lib.optional (nearbySharingProvider != null) {
    id = "nearby"; label = nearbySharingLabel; executable = "${nearbySharingProvider}/bin/lumen-nearby-provider";
    mode = "nearby";
  }) ++ (map (provider: {
    inherit (provider) id label; executable = "${provider.providerPackage}/bin/lumen-share-provider"; mode = "protocol";
  }) shareProviders);
  shareDestinationManifest = pkgs.writeText "lumen-share-destinations.json" (builtins.toJSON (
    if builtins.length shareDestinationEntries > 4 || builtins.length (
        lib.unique (map (entry: entry.id) shareDestinationEntries)) != builtins.length shareDestinationEntries
    then throw "Sharing supports at most four destinations with unique identifiers"
    else shareDestinationEntries));
  shareDestinationsRust = pkgs.callPackage ./share-destinations.nix { };
  shareDestinations = nuExec {
    name = "lumen-share-destinations"; command = "${shareDestinationsRust}/bin/lumen-share-destinations";
    setup = ''
      $env.LUMEN_SHARE_DESTINATIONS = "${shareDestinationManifest}"
    '';
  };
in {
  inherit windowGeometry clipboardHistory shellIpc desktopState launchApp openFolder nearbySharing
    shareDestinations;
}
