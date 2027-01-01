{ lib, recovery }:
{
  wifiVault.enable = lib.mkEnableOption "Bitwarden-authoritative Wi-Fi passwords with a NetworkManager offline cache";
  wifiDesktopPackage = lib.mkOption { type = lib.types.nullOr lib.types.package; default = null;
      description = "Bitwarden Desktop with Lumen Wi-Fi enrollment support. Requires an independent machine policy."; };
  greeter = {
    enable = lib.mkEnableOption "Lumen greetd greeter";
    greeterExtraConfig = lib.mkOption { type = lib.types.lines; default = ""; };
    allowUnsupportedGpu = lib.mkOption { type = lib.types.bool; default = false; };
  };
  clipboard = {
    enable = lib.mkEnableOption "opt-in clipboard history integration";
    retentionSeconds = lib.mkOption { type = lib.types.nullOr (lib.types.ints.between 60 86400); default = null;
        description = "Consumer-selected ephemeral history lifetime; required when enabled."; };
    maxItems = lib.mkOption { type = lib.types.nullOr (lib.types.ints.between 1 1000); default = null;
        description = "Consumer-selected history bound; required when enabled."; };
  };
  nearbySharing = {
    providerPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = null;
      description =
        "Optional consumer provider exposing bin/lumen-nearby-provider status and open. Does"
        + " not install or enable a receiver service.";
    };
    label = lib.mkOption { type = lib.types.str; default = "Nearby Sharing";
        description = "Consumer-selected sharing control label."; };
  };
  shellRecovery = import ./recovery-options.nix { inherit lib recovery; };
  sharing.providers = lib.mkOption {
    default = [];
    description =
      "Consumer-selected share endpoints. Providers advertise capabilities and own recipient"
      + " consent; no receiver service is enabled.";
    type = lib.types.listOf (lib.types.submodule {
      options = {
        id = lib.mkOption { type = lib.types.strMatching "[a-z][a-z0-9-]{0,47}";
            description = "Stable destination identity; nearby is reserved when the nearby adapter is configured."; };
        label = lib.mkOption { type = lib.types.addCheck (lib.types.strMatching "[^[:cntrl:]]+") (value:
                    builtins.stringLength value <= 80);
            description = "Fallback label while the provider is unavailable."; };
        providerPackage = lib.mkOption { type = lib.types.package;
            description = "Package exposing bin/lumen-share-provider share-describe and share-files."; };
      };
    });
  };
  authorization.enable = lib.mkEnableOption "session authorization dialog appearance integration";
  calendar.enable = lib.mkEnableOption "calendar account services";
  bluetooth.enable = lib.mkEnableOption "Bluetooth UI integration";
  networkLocations.enable = lib.mkEnableOption "network location providers supplied by the host GVfs service";
  accessibility.enable = lib.mkEnableOption "desktop accessibility bus";
  readerCommands.enable = lib.mkEnableOption "typed commands to an already running session reader";
  sessionLockStatus.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description =
        "Report compositor locks over the session bus. Disable when another service owns org.freedesktop.ScreenSaver.";
  };
  replaceExistingShell = lib.mkEnableOption "replacement of existing bar and notification services";
}
