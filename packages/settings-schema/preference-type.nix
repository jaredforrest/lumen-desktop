{ lib }:
let
  inherit (lib) mkOption types;
  valueType = value:
    if builtins.isAttrs value then types.submodule {
      options = lib.mapAttrs (_: item: mkOption { type = valueType item; default = item; }) value;
    }
    else scalarTypes.${builtins.typeOf value} or types.anything;
  scalarTypes = {
    bool = types.bool;
    int = types.int;
    float = types.number;
    string = types.str;
    "null" = types.nullOr types.anything;
  };
in valueType
