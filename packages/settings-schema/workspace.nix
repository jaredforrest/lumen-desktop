{ lib, primaryDisplayType }:
let inherit (lib) mkOption types;
in {
  spaces = mkOption {
    type = types.submodule { options = {
      separateDisplays = mkOption { type = types.bool; default = true; };
      primaryDisplay = mkOption { type = types.nullOr primaryDisplayType; default = null;
        description = "Main display identity; null retains the automatically selected stable identity."; };
    }; };
    default = {};
  };
  desktop = mkOption {
    type = types.submodule { options = {
      showFiles = mkOption { type = types.bool; default = false; };
      fileSort = mkOption { type = types.enum [ "name" "modified" "size" "kind" ]; default = "name"; };
      fileDescending = mkOption { type = types.bool; default = false; };
    }; };
    default = {};
  };
  windows = mkOption {
    type = types.submodule { options = {
      rememberOwnedGeometry = mkOption { type = types.bool; default = false; };
      groupWindowMode = mkOption { type = types.enum [ "all_together" "one_at_a_time" ]; default = "all_together"; };
      tileMargins = mkOption { type = types.bool; default = true; };
      tileGap = mkOption { type = types.ints.between 0 32; default = 8; };
      edgeTiling = mkOption { type = types.bool; default = true; };
      optionTiling = mkOption { type = types.bool; default = true; };
      topEdgeFill = mkOption { type = types.bool; default = true; };
      topEdgeOverview = mkOption { type = types.bool; default = true; };

      titlebarDoubleClick = mkOption { type = types.enum [ "fill" "zoom" "minimize" "none" ]; default = "fill"; };
    }; };
    default = {};
  };
  menuBar = mkOption {
    type = types.submodule { options = let
      ids = [ "battery" "sound" "focus" "search" "controls" ];
    in {
      order = mkOption { type = types.addCheck (types.listOf (types.enum ids)) (items:
                  lib.length items == lib.length ids && lib.length items == lib.length (lib.unique items));
          default = ids; };
      visibility = mkOption { type = types.enum [ "always" "desktop" "fullscreen" "auto_hide" ]; default = "desktop";
          description = "Contexts where the menu remains visible; auto_hide reveals at the top edge everywhere."; };
      hourCycle = mkOption { type = types.enum [ "locale" "12" "24" ]; default = "locale"; };
      locale = mkOption { type = types.strMatching "^$|[a-z]{2,3}(_[A-Z]{2})?"; default = ""; };
      showDate = mkOption { type = types.bool; default = true; };
      showWeekday = mkOption { type = types.bool; default = true; };
      showSeconds = mkOption { type = types.bool; default = false; };
    }; };
    default = {};
  };
}
