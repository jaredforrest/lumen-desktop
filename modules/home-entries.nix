{ lib, assets, filesLauncher, archiveLauncher, remoteDesktopLauncher, calendarLauncher,
  settingsLauncher, ... }:
{
  xdg.desktopEntries.lumen-files = {
    name = "Files"; genericName = "File browser";
    exec = "${filesLauncher}/bin/lumen-files %U";
    mimeType = [ "inode/directory" ];
    icon = "${assets}/shell/reference-icons/files.svg";
    terminal = false; categories = [ "System" "FileManager" ];
  };
  xdg.mimeApps.defaultApplications = lib.genAttrs
    [ "application/zip" "application/x-zip" "application/x-zip-compressed" ]
    (_: lib.mkDefault [ "lumen-extract-archive.desktop" ]);
  xdg.desktopEntries.lumen-extract-archive = {
    name = "Extract ZIP";
    genericName = "Extract an archive in Files";
    exec = "${archiveLauncher}/bin/lumen-extract-archive %U";
    mimeType = [ "application/zip" "application/x-zip" "application/x-zip-compressed" ];
    icon = "${assets}/shell/reference-icons/files.svg";
    terminal = false; noDisplay = true;
  };
  xdg.desktopEntries.lumen-system-settings = {
    name = "System Settings";
    genericName = "Desktop preferences";
    exec = "${settingsLauncher}/bin/lumen-system-settings";
    icon = "${assets}/shell/reference-icons/settings.svg";
    terminal = false;
    categories = [ "Settings" ];
  };
  xdg.desktopEntries.lumen-remote-desktop = {
    name = "Remote Desktop";
    exec = "${remoteDesktopLauncher}/bin/lumen-remote-desktop";
    icon = "${assets}/shell/dock-icons/lumen-remote-desktop.svg";
    settings.StartupWMClass = "xfreerdp";
    terminal = false;
    categories = [ "Network" "RemoteAccess" ];
  };
  xdg.desktopEntries.lumen-calendar-app = {
    name = "Calendar";
    exec = "${calendarLauncher}/bin/lumen-calendar-app";
    icon = "${assets}/shell/reference-icons/calendar.svg";
    categories = [ "Office" "Calendar" ];
    terminal = false;
  };
}
