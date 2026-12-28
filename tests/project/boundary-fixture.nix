{ nixpkgs, system }:
let
  evaluated = nixpkgs.lib.nixosSystem {
    inherit system;
    modules = [ ../../modules/desktop.nix ({ lib, pkgs, ... }: {
      options.home-manager.users = lib.mkOption { type = lib.types.attrsOf lib.types.raw; default = {}; };
      config = {
        system.stateVersion = "26.05";
        services.lumen-desktop = { enable = true; user = "test-user"; settingsPackage = pkgs.hello; };
        boot.kernel.sysctl."vm.swappiness" = 73;
      };
    }) ];
  };
  readerBinding = { "Mod4+Control+F8" = "where-am-i"; };
  readerDisabled = (evaluated.extendModules { modules = [ {
    services.lumen-desktop.shortcuts.readerBindings = readerBinding;
  } ]; }).config;
  readerEnabled = (evaluated.extendModules { modules = [ {
    services.lumen-desktop.integrations.readerCommands.enable = true;
    services.lumen-desktop.shortcuts.readerBindings = readerBinding;
  } ]; }).config;
  readerCollision = (evaluated.extendModules { modules = [ {
    services.lumen-desktop.integrations.readerCommands.enable = true;
    services.lumen-desktop.shortcuts.readerBindings."Mod4+Tab" = "where-am-i";
  } ]; }).config;
in { inherit evaluated readerDisabled readerEnabled readerCollision; }
