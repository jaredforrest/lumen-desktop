{ lib }:
let
  inherit (lib) mkOption types;
  displayText = types.addCheck (types.strMatching "[^[:cntrl:]]+") (value: lib.stringLength value <= 512);
  validConnector = value:
    (value.name or null) != null && (value.make or null) == null
    && (value.model or null) == null && (value.serial or null) == null;
  validDisplay = value:
    (value.kind or "") == "display" && (value.name or null) == null
    && (value.make or null) != null && (value.model or null) != null
    && (value.serial or null) != null && !(builtins.elem value.serial [ "Unknown" "0" ]);
  validPrimaryDisplay = value: builtins.isAttrs value &&
    (if (value.kind or "") == "connector" then validConnector value else validDisplay value);
  primaryDisplayType = types.addCheck (types.submodule { options = {
    kind = mkOption { type = types.enum [ "connector" "display" ]; };
    name = mkOption { type = types.nullOr displayText; default = null; };
    make = mkOption { type = types.nullOr displayText; default = null; };
    model = mkOption { type = types.nullOr displayText; default = null; };
    serial = mkOption { type = types.nullOr displayText; default = null; };
  }; }) validPrimaryDisplay;
in { inherit validPrimaryDisplay primaryDisplayType; }
