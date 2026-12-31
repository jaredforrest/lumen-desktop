{ lib }:
let inherit (lib) mkOption types;
in {
  inputs = mkOption {
    type = types.addCheck (types.attrsOf (types.submodule {
      options = let
        optional = type: mkOption { type = types.nullOr type; default = null; };
        fields = {
          repeat_rate = optional (types.ints.between 0 60);
          repeat_delay = optional (types.ints.between 100 2000);
          pointer_accel = optional (types.addCheck types.number (v: v >= -1 && v <= 1));
          scroll_factor = optional (types.addCheck types.number (v: v >= 0.1 && v <= 5));
          natural_scroll = optional types.bool;
          left_handed = optional types.bool;
          tap = optional types.bool;
          dwt = optional types.bool;
        };
      in {
        identity = mkOption { type = types.submodule { options = {
          identifier = mkOption { type = types.strMatching "[0-9]+:[0-9]+:[A-Za-z0-9_.:+()-]+"; };
          name = mkOption { type = types.str; };
          type = mkOption { type = types.enum [ "keyboard" "pointer" "touchpad" ]; };
        }; }; };
        values = mkOption { type = types.submodule { options = fields; }; default = {}; };
        baseline = mkOption { type = types.submodule { options = fields; }; default = {}; };
      };
    })) (profiles: lib.all (key: key == builtins.hashString "sha256" (builtins.toJSON profiles.${key}.identity)) (
        builtins.attrNames profiles));
    default = {};
  };
  displays = mkOption {
    type = types.attrsOf (types.submodule {
      options = {
        name = mkOption { type = types.str; };
        identity = mkOption { type = types.listOf (types.nullOr types.str); };
        mode = mkOption { type = types.strMatching "[0-9]+x[0-9]+(@[0-9.]+Hz)?"; };
        scale = mkOption { type = types.enum [ 1 1.25 1.5 1.75 2 2.5 3 ]; };
        x = mkOption { type = types.ints.between (-32768) 32767; };
        y = mkOption { type = types.ints.between (-32768) 32767; };
      };
    });
    default = {};
  };
}
