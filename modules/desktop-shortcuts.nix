context@{ lib, config, cfg, pkgs, ... }:
let
  inherit (import ./desktop-bindings.nix context) readerBindings baseDesktopKeybindings;
  shortcutValidator = pkgs.callPackage ../packages/shortcuts.nix { };
  shortcutSettings = pkgs.callPackage ../packages/shortcut-settings.nix { };
  shortcutDefaults = (builtins.fromJSON (builtins.readFile ../res/lumen-desktop/runtime/shortcut-defaults.json))
      .bindings;
  rebound = import ../packages/shortcut-rebindings.nix { inherit lib; base = baseDesktopKeybindings;
      defaults = shortcutDefaults; rebindings = cfg.shortcuts.rebindings; };
  desktopKeybindings = rebound.bindings // readerBindings;
  effectiveShortcutBindings = lib.mapAttrsToList (key: command:
    let known = lib.findFirst (item: builtins.hasAttr item.chord baseDesktopKeybindings &&
            command == baseDesktopKeybindings.${item.chord}) null shortcutDefaults;
        readerKey = lib.findFirst (name: command == readerBindings.${name}) null (builtins.attrNames readerBindings);
        owned = builtins.hasAttr key desktopKeybindings && command == desktopKeybindings.${key};
    in { id = "sway:" + key; chord = key; scope = "global";
      action = if readerKey != null then "reader." +
          cfg.shortcuts.readerBindings.${readerKey} else if known != null then known.action else "consumer.binding";
      owner = if owned then "desktop" else "consumer";
      fallback = if known != null then known.fallback else "Consumer-defined binding";
    }) (lib.filterAttrs (_: command: command != null) config.wayland.windowManager.sway.config.keybindings);
  shortcutRegistryInput = pkgs.writeText "lumen-shortcut-declarations.json" (builtins.toJSON {
    version = 1;
    bindings = effectiveShortcutBindings ++ map (item: item // { scope = "application";
            owner = "application-adapter"; }) cfg.shortcuts.applicationBindings
      ++ map (item: item // { scope = "global"; owner = "reserved"; }) cfg.shortcuts.reservedBindings;
  });
  shortcutRequests = pkgs.writeText "lumen-shortcut-requests.json" (builtins.toJSON { version = 1;
          bindings = rebound.requested; });
  shortcutEditor = pkgs.writeText "lumen-shortcut-editor.json" (builtins.toJSON {
    version = 1; editable = cfg.shortcuts.editable;
    registrySource = shortcutRegistry;
    bindings = map (row: {
      inherit (row) id action defaultChord enabled;
      chord = row.chord;
      editable = cfg.shortcuts.editable &&
          (if row.enabled then (config.wayland.windowManager.sway.config.keybindings.${row.chord}
          or null) == row.command
        else (config.wayland.windowManager.sway.config.keybindings.${row.defaultChord} or null) == null);
    }) rebound.rows;
  });
  shortcutRegistry = builtins.derivation {
    name = "lumen-effective-shortcuts.json";
    system = pkgs.stdenv.hostPlatform.system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [
      "${../packages/effective-shortcuts.nu}"
      "${shortcutValidator}/bin/lumen-shortcuts"
      "${../res/lumen-desktop/runtime/shortcut-defaults.json}"
      "${shortcutRegistryInput}"
      "${shortcutRequests}"
    ];
  };
in {
  inherit readerBindings baseDesktopKeybindings shortcutSettings desktopKeybindings shortcutEditor
    shortcutRegistry;
}
