{ pkgs, emojiFamily, services, tools, sharing }:
let
  inherit (services) nixSettings textTools;
  inherit (tools) notificationRuntime nuLauncher nuExec;
  inherit (sharing) shellIpc;
  audioKey = nuLauncher {
    name = "lumen-audio-key";
    body = ''
      let action = ($args.0? | default "")
      if $action not-in [up down mute] { exit 2 }
      let ipc = (^${shellIpc}/bin/lumen-shell-ipc call desktop audioKey $action | complete)
      if $ipc.exit_code == 0 { exit 0 }
      match $action {
        up => { exec ${pkgs.wireplumber}/bin/wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+ }
        down => { exec ${pkgs.wireplumber}/bin/wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%- }
        mute => { exec ${pkgs.wireplumber}/bin/wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle }
      }
    '';
  };
  mediaKey = pkgs.callPackage ./media-key.nix { };
  notifications = nuExec {
    name = "lumen-notifications";
    command = "${notificationRuntime}/bin/lumen-notifications";
    setup = ''$env.LUMEN_NIX_SETTINGS_BIN = "${nixSettings}/bin/lumen-nix-settings"'';
  };
  menuCommand = textTools;
  desktopDoctor = import ./doctor.nix { inherit pkgs emojiFamily; };
  desktopAction = nuLauncher {
    name = "lumen-desktop-action";
    body = ''
      let action = ($args.0? | default "")
      match $action {
        show-desktop => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop showDesktop }
        window-layout => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop windowLayout }
        window-next => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop cycleWindow next }
        window-previous => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop cycleWindow previous }
        app-switcher => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop appSwitcher next }
        app-switcher-reverse => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop appSwitcher previous }
        app-switcher-commit => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop appSwitcher commit }
        window-groups => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop windowGroups }
        overview => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop overview false }
        app-windows => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop overview true }
        text-tools => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop textTools }
        recognize-image => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop recognizeImage ($args.1? | default "") }
        notifications-open => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop notificationCentre open }
        notifications-close => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop notificationCentre close }
        notifications-toggle => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop notificationCentre toggle }
        controls => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop menu Controls }
        dock => { exec ${shellIpc}/bin/lumen-shell-ipc call desktop focusDock }
        _ => { exit 2 }
      }
    '';
  };
in {
  inherit audioKey mediaKey notifications menuCommand desktopDoctor desktopAction;
}
