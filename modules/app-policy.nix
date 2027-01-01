{ lib, assets, entries }:
let
  # Each entry binds its runtime identity to the reviewed label, executable and artwork.
  apps = {
    lumen-files = [ "Files" "lumen-files" "reference-icons/files.svg" ];
    lumen-system-settings = [ "System Settings" "lumen-system-settings" "reference-icons/settings.svg" ];
    lumen-calendar-app = [ "Calendar" "lumen-calendar-app" "reference-icons/calendar.svg" ];
    xfreerdp = [ "Remote Desktop" "lumen-remote-desktop" "dock-icons/lumen-remote-desktop.svg" ];
  };
  helpers = [ "lumen-extract-archive" ];
  valid = id: entry:
    if builtins.elem id helpers then entry.noDisplay or false
    else let
      spec = apps.${id} or null;
      executable = builtins.head (lib.splitString " " (entry.exec or ""));
      label = entry.name or "";
    in builtins.all (condition: condition) [
      (spec != null)
      (!(entry.noDisplay or false))
      (builtins.match "[A-Za-z0-9][A-Za-z0-9._-]*" id != null)
      (label == builtins.elemAt spec 0)
      (builtins.match ".*[[:alnum:]].*" label != null)
      (builtins.match "(app|application|unknown|untitled)" (lib.toLower label) == null)
      (builtins.match "(reference-icons|dock-icons)/[a-z0-9-]+[.]svg" (builtins.elemAt spec 2) != null)
      (!(builtins.elem (builtins.baseNameOf (builtins.elemAt spec 2))
        [ "application.svg" "application-x-executable.svg" "image-missing.svg" ]))
      (builtins.baseNameOf executable == builtins.elemAt spec 1)
      ((entry.settings.StartupWMClass or id) == id)
      ((entry.icon or "") == "${assets}/shell/${builtins.elemAt spec 2}")
    ];
  invalid = lib.filter (id: !(valid id entries.${id})) (builtins.attrNames entries);
  missing = lib.subtractLists (builtins.attrNames entries) (builtins.attrNames apps);
  icons = map (spec: builtins.elemAt spec 2) (builtins.attrValues apps);
in {
  inherit invalid missing icons;
  ok = invalid == [] && missing == [] && lib.length (lib.unique icons) == lib.length icons;
}
