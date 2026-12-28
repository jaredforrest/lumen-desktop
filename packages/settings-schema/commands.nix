{ lib }:
let inherit (lib) mkOption types;
in {
  textTools = mkOption {
    type = types.submodule {
      options = {
        automaticReplacements = mkOption { type = types.bool; default = true; };
        language = mkOption { type = types.enum [ "en_GB" "en_US" ]; default = "en_GB"; };
      };
    };
    default = {};
  };
  menuShortcuts = mkOption {
    type = types.attrsOf (types.submodule {
      options = {
        app = mkOption { type = types.str; };
        path = mkOption { type = types.str; };
      };
    });
    default = {};
  };
  shortcuts = mkOption { type = import ../shortcut-preferences-type.nix { inherit lib; }; default = {}; };
  notifications = mkOption {
    type = types.submodule { options = {
      preview = mkOption { type = types.enum [ "always" "when_unlocked" "never" ]; default = "when_unlocked"; };
      policies = mkOption { type = types.attrsOf (types.enum [ "banners" "silent" "off" ]); default = {}; };
    }; };
    default = {};
  };
}
