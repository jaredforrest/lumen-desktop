{ lib }:
{
  editable = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description =
      "Enable the owned shortcut editor only when the consumer wires its authoritative"
      + " settings.shortcuts.rebindings into this module's rebindings option and its settings"
      + " adapter rebuilds this configuration.";
  };
  rebindings = lib.mkOption {
    type = ((import ../packages/shortcut-preferences-type.nix { inherit lib; }).getSubOptions []).rebindings.type;
    default = {};
    description =
      "Authoritative owned shortcut overrides, keyed by stable default registry identity."
      + " Null disables; omission restores.";
  };
  readerBindings = lib.mkOption {
    default = {};
    type = lib.types.attrsOf (lib.types.enum [ "where-am-i" "read-all" "stop" ]);
    description = "Explicit consumer key chords for the opt-in typed reader adapter. No keys are reserved by default.";
  };
  applicationBindings = lib.mkOption {
    default = [];
    description =
        "Selected application adapter shortcuts used for overlap validation; does not rewrite application input.";
    type = lib.types.listOf (lib.types.submodule {
      options = {
        id = lib.mkOption { type = lib.types.str; };
        action = lib.mkOption { type = lib.types.str; };
        chord = lib.mkOption { type = lib.types.str; };
        appId = lib.mkOption { type = lib.types.str; description = "Exact application identity for this adapter."; };
        mode = lib.mkOption { type = lib.types.str; default = "default"; };
        enabled = lib.mkOption { type = lib.types.bool; default = true; };
      };
    });
  };
  reservedBindings = lib.mkOption {
    default = [];
    description =
        "Consumer reservations, including security shortcuts. Any overlapping active binding fails validation.";
    type = lib.types.listOf (lib.types.submodule {
      options = {
        id = lib.mkOption { type = lib.types.str; };
        action = lib.mkOption { type = lib.types.str; };
        chord = lib.mkOption { type = lib.types.str; };
        mode = lib.mkOption { type = lib.types.str; default = "default"; };
      };
    });
  };
}
