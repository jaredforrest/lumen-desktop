{ nixpkgs, system }:
let
  inherit (import ./boundary-fixture.nix { inherit nixpkgs system; })
    evaluated readerDisabled readerEnabled readerCollision;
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
assert import ./session-boundary.nix {
  inherit nixpkgs c unsupervised manual noSleepGate units legacy recoveryDisabledHome readerHome
    statusDisabled statusUnit defaultHome;
};
assert import ./integrations-boundary.nix {
  inherit nixpkgs c optedIn sharingConfigured destinationConfigured readerDisabled readerEnabled
    readerCollision readerHome defaultHome optedInHome;
};
true
