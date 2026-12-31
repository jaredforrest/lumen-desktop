# Desktop mechanisms and opt-in session integrations. Host policy belongs to consumers.
{ config, pkgs, lib, ... }:
let
  cfg = config.services.lumen-desktop;
  recovery = cfg.integrations.shellRecovery;
  sessionOwners = [ "graphical-session.target" ] ++ lib.optional recovery.supervise "sway-session.target";
  guard = pkgs.callPackage ../packages/session-lock-status.nix { };
  guardPath = lib.makeBinPath [ pkgs.systemd pkgs.coreutils pkgs.procps hostSwayPackage pkgs.wayland-utils auth.lock ];
  desktopUser = cfg.user;
  settingsPackage = cfg.settingsPackage;
  hostGvfsPackage = config.services.gvfs.package;
  hostSwayPackage = config.programs.sway.package;
  assets = import ../packages/assets.nix { inherit pkgs; inherit (cfg.appearance) icons wallpaper brandMark; };
  desktopTimeZone = config.time.timeZone;
  authorizationAgent = import ../packages/lumen-authorization-agent.nix { inherit pkgs; };
  auth = import ../packages/lumen-auth.nix {
    inherit pkgs lib assets;
    quickshellPackage = import ../packages/quickshell-runtime.nix { pkgs = cfg.packageSet; };
    inherit (cfg.integrations.greeter) greeterExtraConfig allowUnsupportedGpu;
    user = desktopUser;
    displayName = cfg.displayName;
    swayPackage = config.programs.sway.package;
  };
in {
  options.services.lumen-desktop = import ./desktop-options.nix { inherit lib cfg pkgs; };
  config = lib.mkIf cfg.enable {
    systemd.services.lumen-lock-before-sleep = lib.mkIf recovery.requireLockBeforeSleep
      (import ./lock-before-sleep.nix { inherit guard guardPath desktopUser lib; });
    assertions = [ {
      assertion = !recovery.terminateOnFailure || recovery.supervise;
      message = "Automatic logout requires shellRecovery.supervise.";
    } {
      assertion = !cfg.integrations.clipboard.enable || (cfg.integrations.clipboard.retentionSeconds != null &&
              cfg.integrations.clipboard.maxItems != null);
      message = "Clipboard integration requires an explicit consumer retentionSeconds and maxItems policy.";
    } {
      assertion = !cfg.integrations.networkLocations.enable || config.services.gvfs.enable;
      message = "Network locations require the consumer to enable services.gvfs explicitly.";
    } ];
    services.gnome.at-spi2-core.enable = lib.mkIf cfg.integrations.accessibility.enable true;
    services.gnome.gnome-online-accounts.enable = lib.mkIf cfg.integrations.calendar.enable true;
    services.gnome.evolution-data-server.enable = lib.mkIf cfg.integrations.calendar.enable true;
    environment.systemPackages = lib.optionals cfg.integrations.calendar.enable [ pkgs.gnome-online-accounts-gtk ]
      ++ lib.optionals cfg.integrations.greeter.enable [ auth.activateLogin ];
    services.blueman.enable = lib.mkIf cfg.integrations.bluetooth.enable true;
    services.greetd.settings.default_session.command = lib.mkIf cfg.integrations.greeter.enable
      (lib.mkDefault "${auth.greeter}/bin/lumen-greeter");
    # Never interrupt an active session when changing greeter packaging.
    systemd.services.greetd.restartIfChanged = lib.mkIf cfg.integrations.greeter.enable false;
    systemd.services.greetd.stopIfChanged = lib.mkIf cfg.integrations.greeter.enable false;

    home-manager.users.${desktopUser} = import ./desktop-home.nix {
      inherit cfg recovery sessionOwners guard guardPath settingsPackage hostGvfsPackage hostSwayPackage
        assets desktopTimeZone authorizationAgent auth;
    };
  };
}
