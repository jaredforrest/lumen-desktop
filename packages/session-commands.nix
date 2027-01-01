{ pkgs, assets, networkProviderPackage, auth, services, tools, sharing, actions, launchers }:
let
  fileAliasCommand = "${fileAliasRust}/bin/lumen-file-alias";
  inherit (services) nixSettings fileJobsRust fileAliasRust dockDropRust displaySettingsRust
    inputSettingsRust;
  inherit (tools) wallpaperSettingsRust hotCornersRust applicationControlRust applicationLifecycleRust
    spacesRust nuLauncher nuExec;
  inherit (sharing) launchApp;
  inherit (actions) desktopAction;
  inherit (launchers) appLauncher;
  hotCorners = nuExec { name = "lumen-hot-corners"; command = "${hotCornersRust}/bin/lumen-hot-corners";
      runtimeInputs = [ pkgs.sway desktopAction appLauncher auth.lock ]; };
  spaces = nuExec { name = "lumen-spaces"; command = "${spacesRust}/bin/lumen-spaces"; runtimeInputs = [ pkgs.sway ]; };
  windowOverview = nuExec { name = "lumen-window-overview"; command = "${spacesRust}/bin/lumen-window-overview"; };
  wallpaperPreferences = nuExec {
    name = "lumen-wallpaper-preferences";
    command = "${wallpaperSettingsRust}/bin/lumen-wallpaper-settings";
    runtimeInputs = [ pkgs.sway nixSettings ];
    arguments = "watch";
    setup = ''$env.LUMEN_WALLPAPER_FALLBACK = "${assets}/shell/wallpaper.png"'';
  };
  inputPreferences = nuExec { name = "lumen-input-preferences";
      command = "${inputSettingsRust}/bin/lumen-input-settings"; runtimeInputs = [ nixSettings ];
      arguments = "watch"; };
  displayLayout = nuExec { name = "lumen-display-layout"; command = "${displaySettingsRust}/bin/lumen-display-settings";
      runtimeInputs = [ pkgs.sway nixSettings launchApp ]; arguments = "watch"; };
  networkLocations = import ./lumen-network-locations.nix { inherit pkgs; providerPackage = networkProviderPackage; };
  trashActions = nuExec { name = "lumen-trash-actions"; command = "${fileJobsRust}/bin/lumen-file-jobs";
      arguments = "trash-client ...$args"; };
  fileOperations = nuExec { name = "lumen-file-operations"; command = "${fileJobsRust}/bin/lumen-file-jobs";
      arguments = "serve"; };
  applicationLifecycle = nuExec { name = "lumen-application-lifecycle";
      command = "${applicationLifecycleRust}/bin/lumen-application-lifecycle"; runtimeInputs = [ pkgs.sway ]; };
  applicationControl = nuExec { name = "lumen-application-control";
      command = "${applicationControlRust}/bin/lumen-application-control"; runtimeInputs = [ pkgs.sway ]; };
  fileAlias = nuLauncher {
    name = "lumen-file-alias";
    body = ''
      if ($env.LUMEN_LAUNCH_SCOPES? | default "") == "1" {
        exec ${launchApp}/bin/lumen-launch-app -- ${fileAliasCommand} --gio ${pkgs.glib}/bin/gio ...$args
      }
      exec ${fileAliasCommand} --gio ${pkgs.glib}/bin/gio ...$args
    '';
  };
  dockDrop = nuLauncher {
    name = "lumen-dock-drop";
    body = ''
      if ($env.LUMEN_LAUNCH_SCOPES? | default "") == "1" {
        exec ${launchApp}/bin/lumen-launch-app -- ${dockDropRust}/bin/lumen-dock-drop ...$args
      }
      exec ${dockDropRust}/bin/lumen-dock-drop ...$args
    '';
  };
  focusWindow = pkgs.callPackage ./focus-window.nix { };
  windowGeometryRust = pkgs.callPackage ./window-geometry.nix { };
in {
  inherit hotCorners spaces windowOverview wallpaperPreferences inputPreferences displayLayout
    networkLocations trashActions fileOperations applicationLifecycle applicationControl fileAlias
    dockDrop focusWindow windowGeometryRust;
}
