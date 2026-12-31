{ lib }:
let inherit (lib) mkOption types;
in {
  controlCentre = mkOption {
    type = types.submodule {
      options = let
        ids = [ "wifi" "bluetooth" "sharing" "media" "displays" "appearance" "focus" "brightness" "sound" ];
        idList = types.listOf (types.enum ids);
        unique = items: lib.length items == lib.length (lib.unique items);
      in {
        order = mkOption { type = types.addCheck idList (items: unique items && lib.length items == lib.length ids);
            default = ids; };
        hidden = mkOption { type = types.addCheck idList unique; default = []; };
      };
    };
    default = {};
  };
  search = mkOption {
    type = types.submodule { options = {
      queryHistory = mkOption { type = types.bool; default = false; };
      disabledProviders = mkOption {
        type = types.addCheck (types.listOf (types.enum [ "applications" "files" "actions" "clipboard" ])) (items:
                lib.length items == lib.length (lib.unique items));
        default = [];
      };
    }; };
    default = {};
  };
  screenSaver = mkOption {
    type = types.submodule { options = {
      enabled = mkOption { type = types.bool; default = false; };
      idleSeconds = mkOption { type = types.ints.between 15 7200; default = 300; };
      motion = mkOption { type = types.bool; default = true; };
    }; };
    default = {};
  };
  wallpaper = mkOption {
    type = types.submodule { options = let
      imagePath = types.addCheck types.str (value: lib.hasPrefix "/" value && !lib.hasInfix "\n" value &&
              !lib.hasInfix "\r" value);
    in {
      defaultImage = mkOption { type = types.nullOr imagePath; default = null; };
      displays = mkOption { type = types.attrsOf (types.submodule { options = {
        identity = mkOption { type = types.str; };
        image = mkOption { type = imagePath; };
      }; }); default = {}; };
    }; };
    default = {};
  };
}
