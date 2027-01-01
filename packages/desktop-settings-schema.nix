{ lib, values, defaults ? import ../config/application-profiles.nix }:
let
  inherit (lib) mkOption;
  valueType = import ./settings-schema/preference-type.nix { inherit lib; };
  inherit (import ./settings-schema/primary-display.nix { inherit lib; })
    validPrimaryDisplay primaryDisplayType;
  normalizedValues = if values ? menuBar.fullscreenVisibility then
    if values.menuBar ?
        visibility then throw "Use only menuBar.visibility; remove the legacy fullscreenVisibility alias"
    else if !(builtins.elem values.menuBar.fullscreenVisibility [
            "automatic" "always" ]) then throw "Invalid legacy menu visibility"
    else values // { menuBar = builtins.removeAttrs values.menuBar [ "fullscreenVisibility" ] // {
      visibility = if values.menuBar.fullscreenVisibility == "always" then "always" else "desktop";
    }; } else values;
  schema = {
    options = {
      applicationPreferences = mkOption { type = valueType defaults; default = defaults; };
    }
      // import ./settings-schema/appearance.nix { inherit lib; }
      // import ./settings-schema/workspace.nix { inherit lib primaryDisplayType; }
      // import ./settings-schema/services.nix { inherit lib; }
      // import ./settings-schema/devices.nix { inherit lib; }
      // import ./settings-schema/commands.nix { inherit lib; };
  };
in let
  result = (lib.evalModules { modules = [ schema { config = normalizedValues; } ]; }).config;
  folders = result.appearance.dockFolders;
  # Submodule list merges validate their members individually. Enforce the
  # collection invariant on the fully evaluated result as well.
  distinctFolders = lib.length folders == lib.length (lib.unique (map (folder: folder.path) folders));
  inputFields = kind: if kind == "keyboard" then [ "repeat_rate" "repeat_delay" ]
    else [ "pointer_accel" "scroll_factor" "natural_scroll" "left_handed" ] ++ lib.optionals (kind == "touchpad") [
        "tap" "dwt" ];
  validInputs = lib.all (key: let
    profile = result.inputs.${key};
    active = builtins.filter (field: profile.values.${field} != null) (builtins.attrNames profile.values);
  in key == builtins.hashString "sha256" (builtins.toJSON profile.identity)
    && lib.all (field: builtins.elem field (inputFields profile.identity.type) && profile.baseline.${field}
    != null) active
  ) (builtins.attrNames result.inputs);
  validWallpapers = lib.all (key: key == builtins.hashString "sha256" result.wallpaper.displays.${key}.identity) (
    builtins.attrNames result.wallpaper.displays
  );
in
if result.spaces.primaryDisplay != null && !validPrimaryDisplay result.spaces.primaryDisplay then
  throw "Primary display fields must match their identity kind"
else if !validWallpapers then
  throw "Wallpaper display keys must match their identities"
else if !distinctFolders then
  throw "Dock folder paths must be distinct"
else if !validInputs then
  throw "Input profile keys, device option scope and previous values must match their identities"
else
  result
