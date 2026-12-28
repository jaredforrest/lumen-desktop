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
  c = evaluated.config;
  optedIn = (evaluated.extendModules {
    modules = [ { services.lumen-desktop.integrations.authorization.enable = true; } ];
  }).config;
  sharingConfigured = (evaluated.extendModules {
    modules = [ ({ pkgs, ... }: {
      services.lumen-desktop.integrations.nearbySharing = {
        providerPackage = pkgs.hello;
        label = "Fixture Sharing";
      };
    }) ];
  }).config;
  withRecovery = settings: (evaluated.extendModules { modules = [ {
    services.lumen-desktop.integrations.shellRecovery = settings;
  } ]; }).config;
  unsupervised = withRecovery { supervise = false; };
  manual = withRecovery { terminateOnFailure = false; };
  noSleepGate = withRecovery { requireLockBeforeSleep = false; };
  units = (readerHome c).systemd.user.services;
  legacy = (readerHome unsupervised).systemd.user.services;
  recoveryDisabled = (evaluated.extendModules { modules = [ {
    services.lumen-desktop.integrations.shellRecovery.enableFallback = false;
  } ]; }).config;
  recoveryDisabledHome = recoveryDisabled.home-manager.users.test-user { config = {}; lib = nixpkgs.lib; };
  destinationConfigured = (evaluated.extendModules {
    modules = [ ({ pkgs, ... }: {
      services.lumen-desktop.integrations.sharing.providers = [ {
        id = "fixture"; label = "Fixture destination"; providerPackage = pkgs.hello;
      } ];
    }) ];
  }).config;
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
  readerHome = settings: settings.home-manager.users.test-user {
    config = { home.username = "test-user"; home.homeDirectory = "/home/test-user"; };
    lib = nixpkgs.lib;
  };
  statusDisabled = (evaluated.extendModules { modules = [ {
    services.lumen-desktop.integrations.sessionLockStatus.enable = false;
  } ]; }).config;
  statusUnit = defaultHome.systemd.user.services.lumen-session-lock-status;
  defaultHome = c.home-manager.users.test-user { config = {}; lib = nixpkgs.lib; };
  optedInHome = optedIn.home-manager.users.test-user { config = {}; lib = nixpkgs.lib; };
in
assert statusUnit.condition;
assert !(readerHome statusDisabled).systemd.user.services.lumen-session-lock-status.condition;
assert statusUnit.content.Service.Type == "dbus";
assert statusUnit.content.Service.BusName == "org.freedesktop.ScreenSaver";
assert statusUnit.content.Install.WantedBy == [ "sway-session.target" ];
assert builtins.elem "lumen-desktop-shell.service" statusUnit.content.Unit.Before;
assert (defaultHome.wayland.windowManager.sway.config.input or {}) == {};
assert defaultHome.systemd.user.services.lumen-desktop-shell.Unit.StartLimitIntervalSec == 60;
assert defaultHome.systemd.user.services.lumen-desktop-shell.Unit.StartLimitBurst == 3;
assert defaultHome.systemd.user.services.lumen-desktop-shell.Unit.OnFailure == [ "lumen-desktop-recovery.service" ];
assert units.lumen-session-guard.condition;
assert nixpkgs.lib.hasSuffix " recover" units.lumen-session-guard.content.Service.ExecStart;
assert !legacy.lumen-session-guard.condition;
assert legacy.lumen-desktop-shell.Service.Restart == "on-failure";
assert !unsupervised.services.lumen-desktop.integrations.shellRecovery.terminateOnFailure;
assert unsupervised.systemd.services ? lumen-lock-before-sleep;
assert (readerHome manual).systemd.user.services.lumen-session-guard.condition;
assert nixpkgs.lib.hasSuffix " monitor" (readerHome manual).systemd.user.services.lumen-session-guard.content.Service.ExecStart;
assert !(noSleepGate.systemd.services ? lumen-lock-before-sleep);
assert noSleepGate.services.lumen-desktop.integrations.shellRecovery.terminateOnFailure;
assert units.lumen-desktop-shell.Service.Restart == "always";
assert builtins.elem "sway-session.target" units.lumen-desktop-shell.Unit.PartOf;
assert units.lumen-session-guard.content.Service.WatchdogSec == 24;
assert c.systemd.services.lumen-lock-before-sleep.serviceConfig.User == "test-user";
assert builtins.elem "sleep.target" c.systemd.services.lumen-lock-before-sleep.requiredBy;
assert c.services.lumen-desktop.integrations.shellRecovery.enableFallback;
assert recoveryDisabledHome.systemd.user.services.lumen-desktop-shell.Unit.OnFailure == [];
assert recoveryDisabledHome.systemd.user.services.lumen-desktop-shell.Unit.StartLimitBurst == 3;
assert c.services.lumen-desktop.integrations.shellRecovery.fallbackPackage == null;
assert c.boot.kernel.sysctl."vm.swappiness" == 73;
assert !c.services.lumen-desktop.integrations.readerCommands.enable;
assert !((readerHome readerDisabled).wayland.windowManager.sway.config.keybindings.content ? "Mod4+Control+F8");
assert nixpkgs.lib.hasSuffix " where-am-i" (readerHome readerEnabled).wayland.windowManager.sway.config.keybindings.content."Mod4+Control+F8";
assert builtins.all (entry: entry.assertion) (readerHome readerEnabled).assertions;
assert map (entry: entry.message) (builtins.filter (entry: !entry.assertion) (readerHome readerCollision).assertions)
  == [ "Reader command bindings must not replace desktop shortcuts." ];
assert c.services.lumen-desktop.integrations.nearbySharing.providerPackage == null;
assert c.services.lumen-desktop.integrations.nearbySharing.label == "Nearby Sharing";
assert sharingConfigured.services.lumen-desktop.integrations.nearbySharing.label == "Fixture Sharing";
assert nixpkgs.lib.getName sharingConfigured.services.lumen-desktop.integrations.nearbySharing.providerPackage == "hello";
assert sharingConfigured.services.gvfs.enable == c.services.gvfs.enable;
assert sharingConfigured.services.greetd.enable == c.services.greetd.enable;
assert sharingConfigured.services.blueman.enable == c.services.blueman.enable;
assert c.services.lumen-desktop.integrations.sharing.providers == [];
assert (builtins.head destinationConfigured.services.lumen-desktop.integrations.sharing.providers).id == "fixture";
assert destinationConfigured.services.gvfs.enable == c.services.gvfs.enable;
assert destinationConfigured.services.greetd.enable == c.services.greetd.enable;
assert destinationConfigured.services.blueman.enable == c.services.blueman.enable;
assert destinationConfigured.networking.firewall.allowedTCPPorts == c.networking.firewall.allowedTCPPorts;
assert !c.hardware.i2c.enable;
assert !c.programs.hyprland.enable;
assert !c.services.greetd.enable;
assert !c.services.lumen-desktop.integrations.authorization.enable;
assert defaultHome.wayland.windowManager.sway.config.startup == [];
assert builtins.length optedInHome.wayland.windowManager.sway.config.startup == 1;
assert optedIn.security.polkit.enable == c.security.polkit.enable;
assert optedIn.security.polkit.extraConfig == c.security.polkit.extraConfig;
assert !c.services.gvfs.enable;
assert !c.services.lumen-desktop.integrations.networkLocations.enable;
assert !c.services.blueman.enable;
assert !c.services.gnome.gnome-online-accounts.enable;
assert !c.services.gnome.evolution-data-server.enable;
assert !(c.environment.etc ? "polkit-1/actions/com.bitwarden.Bitwarden.policy");
true
