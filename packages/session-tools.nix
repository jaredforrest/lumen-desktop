{ pkgs, lib, services }:
let
  inherit (services) nixSettings shortcutLayout shortcutSettingsRust shortcutValidator;
  shortcutSettings = nuExec { name = "lumen-shortcut-settings";
      command = "${shortcutSettingsRust}/bin/lumen-shortcut-settings";
      runtimeInputs = [ nixSettings shortcutValidator shortcutLayout ]; };
  wallpaperSettingsRust = pkgs.callPackage ./wallpaper-settings.nix { };
  notificationRuntime = pkgs.callPackage ./notifications-runtime.nix { };
  hotCornersRust = pkgs.callPackage ./hot-corners.nix { };
  desktopLayoutRust = pkgs.callPackage ./desktop-layout.nix { };
  remoteDesktopRust = pkgs.callPackage ./remote-desktop.nix { };
  windowPairRust = pkgs.callPackage ./window-pair.nix { };
  captureObservationRust = pkgs.callPackage ./capture-observation.nix { };
  portalPermissionsRust = pkgs.callPackage ./portal-permissions.nix { };
  groupControlRust = pkgs.callPackage ./group-control.nix { };
  applicationControlRust = pkgs.callPackage ./application-control.nix { };
  applicationLifecycleRust = pkgs.callPackage ./application-lifecycle.nix { };
  spacesRust = pkgs.callPackage ./spaces.nix { };
  stateRust = pkgs.callPackage ./desktop-state.nix { };
  nuLauncher = { name, runtimeInputs ? [ ], body }: pkgs.writeTextFile {
    inherit name;
    destination = "/bin/${name}";
    executable = true;
    text = "#!${pkgs.nushell}/bin/nu\n" + ''
      def --wrapped main [...args] {
        ${
          lib.optionalString (runtimeInputs != [ ])
            "$env.PATH = ((${builtins.toJSON (lib.makeBinPath runtimeInputs)} | split row ':') ++ $env.PATH)"
        }
        ${body}
      }
    '';
  };
  nuExec = { name, command, runtimeInputs ? [ ], arguments ? "...$args", setup ? "" }:
    if arguments == "...$args" && setup == "" then
      (import ./exec-launcher.nix { inherit pkgs; }) { inherit name command runtimeInputs; }
    else nuLauncher {
      inherit name runtimeInputs;
      body = ''
        ${setup}
        exec ${command} ${arguments}
      '';
    };
in {
  inherit shortcutSettings wallpaperSettingsRust notificationRuntime hotCornersRust desktopLayoutRust
    remoteDesktopRust windowPairRust captureObservationRust portalPermissionsRust groupControlRust
    applicationControlRust applicationLifecycleRust spacesRust stateRust nuLauncher nuExec;
}
