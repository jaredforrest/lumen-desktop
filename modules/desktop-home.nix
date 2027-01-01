{ cfg, recovery, sessionOwners, guard, guardPath, settingsPackage, hostGvfsPackage, hostSwayPackage,
  assets, desktopTimeZone, authorizationAgent, auth }:
{ config, lib, ... }:
let
  pkgs = cfg.packageSet;
  lockStatus = pkgs.callPackage ../packages/session-lock-status.nix { };
  session = import ../packages/session.nix {
    desktopVaultPackage = cfg.integrations.wifiDesktopPackage;
    inherit pkgs settingsPackage assets;
    readerCommandsEnabled = cfg.integrations.readerCommands.enable;
    nearbySharingProvider = cfg.integrations.nearbySharing.providerPackage;
    nearbySharingLabel = cfg.integrations.nearbySharing.label;
    shareProviders = cfg.integrations.sharing.providers;
    networkProviderPackage = if cfg.integrations.networkLocations.enable then hostGvfsPackage else null;
    emojiFamily = cfg.appearance.emojiFamily;
    clipboardRetentionSeconds = if cfg.integrations.clipboard.retentionSeconds == null then 3600 else cfg.integrations
        .clipboard.retentionSeconds;
    clipboardMaxItems = if cfg.integrations.clipboard.maxItems == null then 100 else cfg.integrations.clipboard
        .maxItems;
    user = config.home.username;
    displayName = cfg.displayName;
    homeDirectory = config.home.homeDirectory;
    timeZone = desktopTimeZone;
    swayPackage = hostSwayPackage;
    rofiPackage = config.programs.rofi.package;
  };
  inherit (session) shellLauncher;
  shellCache = if lib.versions.majorMinor pkgs.qt6.qtdeclarative.version == "6.12" then
    import ../packages/compiled-shell-cache.nix {
      inherit pkgs assets;
      launcher = shellLauncher;
      quickshell = import ../packages/quickshell-runtime.nix { inherit pkgs; cache = true; };
    } else null;
  shellCachePath = "%C/lumen/qml/${builtins.baseNameOf shellCache}";
  shellRecovery = if cfg.integrations.shellRecovery
      .fallbackPackage == null then import ../packages/session-recovery.nix {
      inherit pkgs; } else cfg.integrations.shellRecovery.fallbackPackage;
  context = session // {
    inherit lib config cfg recovery sessionOwners guard guardPath settingsPackage hostGvfsPackage
      hostSwayPackage assets desktopTimeZone authorizationAgent auth pkgs lockStatus session shellCache
      shellCachePath shellRecovery;
  };
  home = context // import ./desktop-shortcuts.nix context;
  result = builtins.foldl' lib.recursiveUpdate {} [
    (import ./home-appearance.nix home)
    (import ./home-sync.nix home)
    (import ./home-entries.nix home)
    (import ./home-session.nix home)
    {
      systemd.user.services = (import ./guard-services.nix home)
        // (import ./desktop-services.nix home)
        // (import ./shell-services.nix home);
    }
  ];
  policy = import ./app-policy.nix { inherit assets lib; entries = result.xdg.desktopEntries; };
in result // {
  assertions = result.assertions ++ [{
    assertion = policy.ok;
    message = "Check Lumen launcher identity, name and icon: ${lib.concatStringsSep ", " (policy.invalid ++ policy.missing)}";
  }];
}
