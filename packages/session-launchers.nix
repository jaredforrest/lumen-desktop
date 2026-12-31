{ pkgs, rofiPackage, services, tools, sharing }:
let
  inherit (services) fileJobsRust;
  inherit (tools) nuLauncher nuExec;
  inherit (sharing) shellIpc openFolder;
  appLauncher = nuLauncher {
    name = "lumen-app-launcher";
    body = ''
      let ipc = (^${shellIpc}/bin/lumen-shell-ipc call desktop launcher | complete)
      if $ipc.exit_code == 0 { exit 0 }
      exec ${rofiPackage}/bin/rofi -show drun
    '';
  };
  archiveLauncher = nuExec { name = "lumen-extract-archive"; command = "${fileJobsRust}/bin/lumen-extract-archive";
      arguments = "--files-launcher ${filesLauncher}/bin/lumen-files ...$args"; runtimeInputs = [ pkgs.libnotify ]; };
  filesLauncher = nuExec { name = "lumen-files"; command = "${openFolder}/bin/lumen-open-folder";
      arguments = "--ipc-command ${shellIpc}/bin/lumen-shell-ipc -- ...$args"; };
  remoteDesktopLauncher = nuExec { name = "lumen-remote-desktop"; command = "${shellIpc}/bin/lumen-shell-ipc";
      arguments = "call desktop remoteDesktop"; };
  calendarLauncher = nuExec { name = "lumen-calendar-app"; command = "${shellIpc}/bin/lumen-shell-ipc";
      arguments = "call desktop calendar"; };
  settingsLauncher = nuExec { name = "lumen-system-settings"; command = "${shellIpc}/bin/lumen-shell-ipc";
      arguments = "call desktop settings \"\""; };
in {
  inherit appLauncher archiveLauncher filesLauncher remoteDesktopLauncher calendarLauncher
    settingsLauncher;
}
