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
  options.services.lumen-desktop = {
    enable = lib.mkEnableOption "Lumen desktop session";
    packageSet = lib.mkOption {
      type = lib.types.pkgs;
      default = pkgs;
      description = "Package set for the desktop session, independently of the host OS package set.";
    };
    user = lib.mkOption { type = lib.types.str; description = "Desktop login user."; };
    displayName = lib.mkOption { type = lib.types.str; default = cfg.user; description = "Name shown by the greeter and lock screen."; };
    diagnostics.profileLogin = lib.mkEnableOption "one private QML login trace (subsequent logins run normally)";
    settingsPackage = lib.mkOption { type = lib.types.package; description = "Host settings command implementing the settings JSON contract."; };
    shortcuts = {
      editable = lib.mkOption { type = lib.types.bool; default = false; description = "Enable the owned shortcut editor only when the consumer wires its authoritative settings.shortcuts.rebindings into this module's rebindings option and its settings adapter rebuilds this configuration."; };
      rebindings = lib.mkOption { type = ((import ../packages/shortcut-preferences-type.nix { inherit lib; }).getSubOptions []).rebindings.type; default = {}; description = "Authoritative owned shortcut overrides, keyed by stable default registry identity. Null disables; omission restores."; };
      readerBindings = lib.mkOption {
        default = {};
        type = lib.types.attrsOf (lib.types.enum [ "where-am-i" "read-all" "stop" ]);
        description = "Explicit consumer key chords for the opt-in typed reader adapter. No keys are reserved by default.";
      };
      applicationBindings = lib.mkOption {
        default = [];
        description = "Selected application adapter shortcuts used for overlap validation; does not rewrite application input.";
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
        description = "Consumer reservations, including security shortcuts. Any overlapping active binding fails validation.";
        type = lib.types.listOf (lib.types.submodule {
          options = {
            id = lib.mkOption { type = lib.types.str; };
            action = lib.mkOption { type = lib.types.str; };
            chord = lib.mkOption { type = lib.types.str; };
            mode = lib.mkOption { type = lib.types.str; default = "default"; };
          };
        });
      };
    };
    appearance = {
      icons = lib.mkOption { type = lib.types.nullOr lib.types.path; default = null; description = "Optional icon directory; supplied by the consumer, never bundled by this module."; };
      brandMark = lib.mkOption { type = lib.types.nullOr lib.types.path; default = null; };
      wallpaper = lib.mkOption { type = lib.types.path; default = ../res/lumen-desktop/shell/wallpaper.png; };
      emojiFamily = lib.mkOption { type = lib.types.str; default = "Noto Color Emoji"; };
    };
    integrations = {
      wifiVault.enable = lib.mkEnableOption "Bitwarden-authoritative Wi-Fi passwords with a NetworkManager offline cache";
      wifiDesktopPackage = lib.mkOption { type = lib.types.nullOr lib.types.package; default = null; description = "Bitwarden Desktop with Lumen Wi-Fi enrollment support. Requires an independent machine policy."; };
      greeter = {
        enable = lib.mkEnableOption "Lumen greetd greeter";
        greeterExtraConfig = lib.mkOption { type = lib.types.lines; default = ""; };
        allowUnsupportedGpu = lib.mkOption { type = lib.types.bool; default = false; };
      };
      clipboard = {
        enable = lib.mkEnableOption "opt-in clipboard history integration";
        retentionSeconds = lib.mkOption { type = lib.types.nullOr (lib.types.ints.between 60 86400); default = null; description = "Consumer-selected ephemeral history lifetime; required when enabled."; };
        maxItems = lib.mkOption { type = lib.types.nullOr (lib.types.ints.between 1 1000); default = null; description = "Consumer-selected history bound; required when enabled."; };
      };
      nearbySharing = {
        providerPackage = lib.mkOption { type = lib.types.nullOr lib.types.package; default = null; description = "Optional consumer provider exposing bin/lumen-nearby-provider status and open. Does not install or enable a receiver service."; };
        label = lib.mkOption { type = lib.types.str; default = "Nearby Sharing"; description = "Consumer-selected sharing control label."; };
      };
      shellRecovery = {
        supervise = lib.mkOption {
          type = lib.types.bool;
          default = true;
          description = "Supervise Lumen shell recovery and retire session-owned applications on logout.";
        };
        terminateOnFailure = lib.mkOption {
          type = lib.types.bool;
          default = recovery.supervise;
          defaultText = lib.literalExpression "config.services.lumen-desktop.integrations.shellRecovery.supervise";
          description = "End the affected login after sustained compositor failure or shell restart exhaustion. Unsaved work can be lost.";
        };
        requireLockBeforeSleep = lib.mkOption {
          type = lib.types.bool;
          default = true;
          description = "Require a confirmed Lumen compositor lock before systemd sleep.";
        };
        enableFallback = lib.mkOption { type = lib.types.bool; default = true; description = "Open an independent recovery terminal when the shell exhausts its restart limit."; };
        fallbackPackage = lib.mkOption { type = lib.types.nullOr lib.types.package; default = null; description = "Optional consumer package exposing bin/lumen-session-recovery. The default terminal only explains recovery and never restarts the session automatically."; };
      };
      sharing.providers = lib.mkOption {
        default = [];
        description = "Consumer-selected share endpoints. Providers advertise capabilities and own recipient consent; no receiver service is enabled.";
        type = lib.types.listOf (lib.types.submodule {
          options = {
            id = lib.mkOption { type = lib.types.strMatching "[a-z][a-z0-9-]{0,47}"; description = "Stable destination identity; nearby is reserved when the nearby adapter is configured."; };
            label = lib.mkOption { type = lib.types.addCheck (lib.types.strMatching "[^[:cntrl:]]+") (value: builtins.stringLength value <= 80); description = "Fallback label while the provider is unavailable."; };
            providerPackage = lib.mkOption { type = lib.types.package; description = "Package exposing bin/lumen-share-provider share-describe and share-files."; };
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
        description = "Report compositor locks over the session bus. Disable when another service owns org.freedesktop.ScreenSaver.";
      };
      replaceExistingShell = lib.mkEnableOption "replacement of existing bar and notification services";
    };
  };
  config = lib.mkIf cfg.enable {
  systemd.services.lumen-lock-before-sleep = lib.mkIf recovery.requireLockBeforeSleep {
    description = "Require compositor lock before sleep";
    requiredBy = [ "sleep.target" ];
    before = [ "sleep.target" ];
    serviceConfig = {
      User = desktopUser;
      Type = "oneshot";
      ExecStart = "${guard}/bin/lumen-session-guard prepare";
      TimeoutStartSec = 12;
      NoNewPrivileges = true;
    };
    environment.PATH = lib.mkForce guardPath;
  };
  assertions = [ {
    assertion = !recovery.terminateOnFailure || recovery.supervise;
    message = "Automatic logout requires shellRecovery.supervise.";
  } {
    assertion = !cfg.integrations.clipboard.enable || (cfg.integrations.clipboard.retentionSeconds != null && cfg.integrations.clipboard.maxItems != null);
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

  home-manager.users.${desktopUser} = { config, lib, ... }:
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
      clipboardRetentionSeconds = if cfg.integrations.clipboard.retentionSeconds == null then 3600 else cfg.integrations.clipboard.retentionSeconds;
      clipboardMaxItems = if cfg.integrations.clipboard.maxItems == null then 100 else cfg.integrations.clipboard.maxItems;
      user = config.home.username;
      displayName = cfg.displayName;
      homeDirectory = config.home.homeDirectory;
      timeZone = desktopTimeZone;
      swayPackage = hostSwayPackage;
      rofiPackage = config.programs.rofi.package;
    };
    inherit (session) readerCommand hotCorners spaces wallpaperPreferences inputPreferences networkLocations quickshell nixSettings appearance qtTheme qtTheme5 palette menuRuntime personalServices fileClipboard displayLayout fileOperations focusWindow desktopState clipboardHistory launchApp shellLauncher audioKey mediaKey notifications menuCommand desktopDoctor desktopAction appLauncher filesLauncher archiveLauncher remoteDesktopLauncher calendarLauncher settingsLauncher;
    shellCache = if lib.versions.majorMinor pkgs.qt6.qtdeclarative.version == "6.12" then
      import ../packages/compiled-shell-cache.nix {
        inherit pkgs assets;
        launcher = shellLauncher;
        quickshell = import ../packages/quickshell-runtime.nix { inherit pkgs; cache = true; };
      } else null;
    shellCachePath = "%C/lumen/qml/${builtins.baseNameOf shellCache}";
    shellRecovery = if cfg.integrations.shellRecovery.fallbackPackage == null then import ../packages/session-recovery.nix { inherit pkgs; } else cfg.integrations.shellRecovery.fallbackPackage;
    readerBindings = lib.optionalAttrs cfg.integrations.readerCommands.enable (lib.mapAttrs (_: command:
      "exec ${readerCommand}/bin/lumen-reader-command ${command}") cfg.shortcuts.readerBindings);
    baseDesktopKeybindings = {
      "Mod4+Tab" = "exec ${desktopAction}/bin/lumen-desktop-action app-switcher";
      "Mod4+Shift+Tab" = "exec ${desktopAction}/bin/lumen-desktop-action app-switcher-reverse";
      "--release Super_L" = "exec ${desktopAction}/bin/lumen-desktop-action app-switcher-commit";
      "--release Super_R" = "exec ${desktopAction}/bin/lumen-desktop-action app-switcher-commit";
      "Control+Left" = "exec ${spaces}/bin/lumen-spaces switch previous";
      "Control+Right" = "exec ${spaces}/bin/lumen-spaces switch next";
      "Mod4+Control+g" = "exec ${desktopAction}/bin/lumen-desktop-action window-groups";
      "Control+Up" = "exec ${desktopAction}/bin/lumen-desktop-action overview";
      "Control+Down" = "exec ${desktopAction}/bin/lumen-desktop-action app-windows";
      "Mod4+Control+Shift+d" = "exec ${desktopAction}/bin/lumen-desktop-action dock";
      "Mod4+Control+Shift+n" = "exec ${desktopAction}/bin/lumen-desktop-action notifications-toggle";
      "Mod4+Control+Shift+c" = "exec ${desktopAction}/bin/lumen-desktop-action controls";
      "Mod4+Control+Shift+f" = "exec ${hostSwayPackage}/bin/swaymsg lumen_window fill";
      "Mod4+Control+d" = "exec ${desktopAction}/bin/lumen-desktop-action show-desktop";
      "Mod4+Control+l" = "exec ${desktopAction}/bin/lumen-desktop-action window-layout";
      "Mod4+Control+f" = "exec ${hostSwayPackage}/bin/swaymsg fullscreen toggle";
      "Mod4+grave" = "exec ${desktopAction}/bin/lumen-desktop-action window-next";
      "Mod4+Shift+grave" = "exec ${desktopAction}/bin/lumen-desktop-action window-previous";
      "Mod4+Mod1+t" = "exec ${desktopAction}/bin/lumen-desktop-action text-tools";
      "Mod4+n" = "exec ${desktopAction}/bin/lumen-desktop-action notifications-toggle";
      "Control+F3" = "exec ${desktopAction}/bin/lumen-desktop-action dock";
      "XF86AudioRaiseVolume" = "exec ${audioKey}/bin/lumen-audio-key up";
      "XF86AudioLowerVolume" = "exec ${audioKey}/bin/lumen-audio-key down";
      "XF86AudioMute" = "exec ${audioKey}/bin/lumen-audio-key mute";
      "XF86AudioPlay" = "exec ${mediaKey}/bin/lumen-media-key play-pause";
      "XF86AudioNext" = "exec ${mediaKey}/bin/lumen-media-key next";
      "XF86AudioPrev" = "exec ${mediaKey}/bin/lumen-media-key previous";
    } // builtins.listToAttrs (map (n: { name = "Mod4+Mod1+F${toString n}"; value = "exec ${menuCommand}/bin/lumen-menu-command slot ${toString n}"; }) (lib.range 1 12));
    shortcutValidator = pkgs.callPackage ../packages/shortcuts.nix { };
    shortcutSettings = pkgs.callPackage ../packages/shortcut-settings.nix { };
    shortcutDefaults = (builtins.fromJSON (builtins.readFile ../res/lumen-desktop/runtime/shortcut-defaults.json)).bindings;
    rebound = import ../packages/shortcut-rebindings.nix { inherit lib; base = baseDesktopKeybindings; defaults = shortcutDefaults; rebindings = cfg.shortcuts.rebindings; };
    desktopKeybindings = rebound.bindings // readerBindings;
    effectiveShortcutBindings = lib.mapAttrsToList (key: command:
      let known = lib.findFirst (item: builtins.hasAttr item.chord baseDesktopKeybindings && command == baseDesktopKeybindings.${item.chord}) null shortcutDefaults;
          readerKey = lib.findFirst (name: command == readerBindings.${name}) null (builtins.attrNames readerBindings);
          owned = builtins.hasAttr key desktopKeybindings && command == desktopKeybindings.${key};
      in { id = "sway:" + key; chord = key; scope = "global";
        action = if readerKey != null then "reader." + cfg.shortcuts.readerBindings.${readerKey} else if known != null then known.action else "consumer.binding";
        owner = if owned then "desktop" else "consumer";
        fallback = if known != null then known.fallback else "Consumer-defined binding";
      }) (lib.filterAttrs (_: command: command != null) config.wayland.windowManager.sway.config.keybindings);
    shortcutRegistryInput = pkgs.writeText "lumen-shortcut-declarations.json" (builtins.toJSON {
      version = 1;
      bindings = effectiveShortcutBindings ++ map (item: item // { scope = "application"; owner = "application-adapter"; }) cfg.shortcuts.applicationBindings
        ++ map (item: item // { scope = "global"; owner = "reserved"; }) cfg.shortcuts.reservedBindings;
    });
    shortcutRequests = pkgs.writeText "lumen-shortcut-requests.json" (builtins.toJSON { version = 1; bindings = rebound.requested; });
    shortcutEditor = pkgs.writeText "lumen-shortcut-editor.json" (builtins.toJSON {
      version = 1; editable = cfg.shortcuts.editable;
      registrySource = shortcutRegistry;
      bindings = map (row: {
        inherit (row) id action defaultChord enabled;
        chord = row.chord;
        editable = cfg.shortcuts.editable && (if row.enabled then (config.wayland.windowManager.sway.config.keybindings.${row.chord} or null) == row.command
          else (config.wayland.windowManager.sway.config.keybindings.${row.defaultChord} or null) == null);
      }) rebound.rows;
    });
    shortcutRegistry = builtins.derivation {
      name = "lumen-effective-shortcuts.json";
      system = pkgs.stdenv.hostPlatform.system;
      builder = "${pkgs.nushell}/bin/nu";
      args = [ "${../packages/effective-shortcuts.nu}" "${shortcutValidator}/bin/lumen-shortcuts" "${../res/lumen-desktop/runtime/shortcut-defaults.json}" "${shortcutRegistryInput}" "${shortcutRequests}" ];
    };
  in {
    assertions = [{
      assertion = cfg.integrations.wifiDesktopPackage == null || !cfg.integrations.wifiVault.enable;
      message = "Choose only one Wi-Fi vault provider.";
    } {
      assertion = cfg.integrations.wifiDesktopPackage == null || (cfg.integrations.wifiDesktopPackage.lumenWifiEnrollmentVersion or null) == 1;
      message = "The selected Bitwarden package must support Lumen Wi-Fi enrollment v1.";
    } {
      assertion = builtins.intersectAttrs readerBindings baseDesktopKeybindings == {};
      message = "Reader command bindings must not replace desktop shortcuts.";
    }];
    # Session UI only: the consumer retains all authentication policy.
    wayland.windowManager.sway.config.startup = lib.optionals cfg.integrations.authorization.enable [
      { command = "${authorizationAgent}/libexec/polkit-gnome-authentication-agent-1"; }
    ] ++ lib.optional cfg.shortcuts.editable { command = "${shortcutSettings}/bin/lumen-shortcut-runtime-witness ${shortcutRegistry}"; always = true; };
    # Own the theme declaratively, rather than keeping temporary config links.
    wayland.windowManager.sway.extraConfig = lib.mkAfter (builtins.readFile ../res/lumen-desktop/sway.conf + ''
      # libinput exposes three-finger swipes; two-finger edge gestures are not available in Sway.
      bindgesture swipe:3:left exec ${desktopAction}/bin/lumen-desktop-action notifications-open
      bindgesture swipe:3:right exec ${desktopAction}/bin/lumen-desktop-action notifications-close
    '');
    wayland.windowManager.sway.config.menu = lib.mkForce "${appLauncher}/bin/lumen-app-launcher";
    programs.rofi.theme = lib.mkForce "${config.xdg.stateHome}/lumen-desktop/launcher.rasi";
    programs.rofi.settings.display-drun = lib.mkForce "⌕";
    programs.rofi.settings.drun-display-format = lib.mkForce "{name}";
    gtk.theme = { name = lib.mkDefault "WhiteSur-Light"; package = lib.mkDefault pkgs.whitesur-gtk-theme; };
    gtk.gtk4.theme = config.gtk.theme;
    gtk.font = { name = "Interlude Variable"; size = 10; };
    # GTK reads both its own settings and the desktop portal's GSettings value.
    gtk.gtk3.extraConfig.gtk-decoration-layout = "close,minimize,maximize:";
    gtk.gtk4.extraConfig.gtk-decoration-layout = "close,minimize,maximize:";
    dconf.settings."org/gnome/desktop/wm/preferences".button-layout = "close,minimize,maximize:";
    dconf.settings."org/gnome/desktop/interface".toolkit-accessibility = true;
    dconf.settings."org/gnome/desktop/interface".font-name = "Interlude Variable 10";
    dconf.settings."org/gnome/desktop/interface".document-font-name = "Interlude Variable 10";
    dconf.settings."org/gnome/desktop/interface".color-scheme = lib.mkDefault "default";
    home.activation.lumenAppearance = lib.hm.dag.entryAfter [ "dconfSettings" ] ''
      $DRY_RUN_CMD ${appearance}/bin/lumen-appearance
    '';
    systemd.user.services.lumen-appearance = {
      Unit = { Description = "Scheduled desktop appearance"; After = [ "graphical-session.target" ]; PartOf = sessionOwners; };
      Service = { Type = "oneshot"; ExecStart = "${appearance}/bin/lumen-appearance"; };
    };
    systemd.user.timers.lumen-appearance = {
      Unit.PartOf = sessionOwners;
      Timer = { OnActiveSec = "2s"; OnUnitActiveSec = "60s"; AccuracySec = "1s"; };
      Install.WantedBy = [ "graphical-session.target" ];
    };
    systemd.user.services.lumen-wifi-vault-sync = lib.mkIf cfg.integrations.wifiVault.enable {
      Unit = { Description = "Sync Bitwarden Wi-Fi passwords to the offline network cache"; After = [ "graphical-session.target" ]; };
      Service = { Type = "oneshot"; ExecStart = "${session.systemControls}/bin/lumen-system-controls wifi-vault-retry"; UMask = "0077"; TimeoutStartSec = "5min"; StandardOutput = "null"; };
    };
    # Adopt the same owned unit names after a live, per-user installation.
    xdg.configFile = {
      "systemd/user/app-lumen-desktop-.scope.d/session.conf" = lib.mkIf recovery.supervise {
        text = ''
          [Unit]
          PartOf=sway-session.target
          Requisite=sway-session.target
          After=sway-session.target
        '';
      };
      "foot/foot.ini".source = "${assets}/foot.ini";
      "lumen-desktop/shortcuts.json".source = shortcutRegistry;
      "lumen-desktop/shortcut-editor.json".source = shortcutEditor;
    } // lib.optionalAttrs cfg.integrations.wifiVault.enable {
      "systemd/user/lumen-wifi-vault-sync.service".force = true;
      "systemd/user/lumen-wifi-vault-sync.timer".force = true;
    };
    systemd.user.timers.lumen-wifi-vault-sync = lib.mkIf cfg.integrations.wifiVault.enable {
      Unit.Description = "Retry Wi-Fi password sync when Bitwarden is unlocked";
      Timer = { OnBootSec = "2min"; OnUnitInactiveSec = "5min"; RandomizedDelaySec = "15s"; };
      Install.WantedBy = [ "graphical-session.target" ];
    };
    systemd.user.services.lumen-calendar-sync = lib.mkIf cfg.integrations.calendar.enable {
      Unit = {
        Description = "Sync connected iCloud and Google calendars";
        After = [ "graphical-session.target" ];
        PartOf = sessionOwners;
      };
      Service = {
        Type = "oneshot";
        ExecStart = "${personalServices}/bin/lumen-calendar --sync-background";
        TimeoutStartSec = "125s";
        UMask = "0077";
      };
    };
    systemd.user.timers.lumen-calendar-sync = lib.mkIf cfg.integrations.calendar.enable {
      Unit.PartOf = sessionOwners;
      Timer = { OnActiveSec = "2min"; OnUnitInactiveSec = "15min"; RandomizedDelaySec = "30s"; };
      Install.WantedBy = [ "graphical-session.target" ];
    };
    xdg.desktopEntries.lumen-files = {
      name = "Files"; genericName = "File browser";
      exec = "${filesLauncher}/bin/lumen-files %U";
      mimeType = [ "inode/directory" ];
      icon = "${assets}/shell/reference-icons/files.svg";
      terminal = false; categories = [ "System" "FileManager" ];
    };
    xdg.mimeApps.defaultApplications = lib.genAttrs
      [ "application/zip" "application/x-zip" "application/x-zip-compressed" ]
      (_: lib.mkDefault [ "lumen-extract-archive.desktop" ]);
    xdg.desktopEntries.lumen-extract-archive = {
      name = "Extract ZIP";
      genericName = "Extract an archive in Files";
      exec = "${archiveLauncher}/bin/lumen-extract-archive %U";
      mimeType = [ "application/zip" "application/x-zip" "application/x-zip-compressed" ];
      icon = "${assets}/shell/reference-icons/files.svg";
      terminal = false; noDisplay = true;
    };
    xdg.desktopEntries.lumen-system-settings = {
      name = "System Settings";
      genericName = "Desktop preferences";
      exec = "${settingsLauncher}/bin/lumen-system-settings";
      icon = "${assets}/shell/reference-icons/settings.svg";
      terminal = false;
      categories = [ "Settings" ];
    };
    xdg.desktopEntries.lumen-remote-desktop = {
      name = "Remote Desktop";
      exec = "${remoteDesktopLauncher}/bin/lumen-remote-desktop";
      icon = "preferences-desktop-remote-desktop";
      terminal = false;
      categories = [ "Network" "RemoteAccess" ];
    };
    xdg.desktopEntries.lumen-calendar-app = {
      name = "Calendar";
      exec = "${calendarLauncher}/bin/lumen-calendar-app";
      icon = "${assets}/shell/reference-icons/calendar.svg";
      categories = [ "Office" "Calendar" ];
      terminal = false;
    };
    wayland.windowManager.sway.config.keybindings = lib.mkOptionDefault (desktopKeybindings // {
      "Mod4+n" = lib.mkForce desktopKeybindings."Mod4+n";
    });

    # Use HM's Qt plugin discovery, but let the patched adapter choose its style
    # dynamically. HM's gnome preset requires a static QT_STYLE_OVERRIDE.
    qt.enable = true;
    home.sessionVariables.QT_QPA_PLATFORMTHEME = "gnome";
    systemd.user.sessionVariables.QT_QPA_PLATFORMTHEME = "gnome";
    home.packages = [ readerCommand networkLocations clipboardHistory desktopState remoteDesktopLauncher auth.lock calendarLauncher personalServices qtTheme qtTheme5 desktopDoctor menuCommand desktopAction launchApp notifications audioKey pkgs.trash-cli filesLauncher archiveLauncher settingsLauncher pkgs.ddcutil pkgs.foot quickshell shellLauncher appearance nixSettings appLauncher ] ++ lib.optionals (cfg.integrations.wifiDesktopPackage != null) [ cfg.integrations.wifiDesktopPackage (import ../packages/wifi-enrollment.nix { inherit pkgs; }) ];
    # Consumers explicitly opt in to replacing competing bar services.
    programs.waybar.systemd.enable = lib.mkIf cfg.integrations.replaceExistingShell (lib.mkForce false);
    wayland.windowManager.sway.config.output."*".bg = lib.mkDefault "${assets}/shell/wallpaper.png fill";
    services.mako.enable = lib.mkIf cfg.integrations.replaceExistingShell (lib.mkForce false);
    xdg.dataFile."dbus-1/services/org.freedesktop.Notifications.service".text = ''
      [D-BUS Service]
      Name=org.freedesktop.Notifications
      Exec=${notifications}/bin/lumen-notifications serve
      SystemdService=lumen-notifications.service
    '';

    # Sway's idle manager issues swaymsg commands, so keep it in the Sway session.
    services.swayidle.systemdTargets = [ "sway-session.target" ];
    systemd.user.services = {
      lumen-session-guard = lib.mkIf recovery.supervise {
        Unit = {
          Description = "Supervise the active Lumen desktop";
          PartOf = [ "sway-session.target" ];
          After = [ "sway-session.target" ];
        };
        Service = {
          ExecStart = "${guard}/bin/lumen-session-guard ${if recovery.terminateOnFailure then "recover" else "monitor"}";
          Environment = [ "PATH=${quickshell}/bin:${guardPath}" ];
          WatchdogSec = 24;
          WatchdogSignal = "SIGKILL";
          Restart = "on-failure";
          RestartSec = 3;
          TimeoutStopSec = 4;
          NoNewPrivileges = true;
          UMask = "0077";
        };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-session-lock-status = lib.mkIf cfg.integrations.sessionLockStatus.enable {
        Unit = {
          Description = "Publish Lumen session lock state";
          PartOf = [ "sway-session.target" ];
          After = [ "graphical-session-pre.target" ];
          Before = [ "sway-session.target" "lumen-desktop-shell.service" ];
        };
        Service = {
          Type = "dbus";
          BusName = "org.freedesktop.ScreenSaver";
          ExecStart = "${lockStatus}/bin/lumen-session-lock-status";
          Restart = "on-failure";
          RestartSec = 2;
          TimeoutStartSec = 5;
          TimeoutStopSec = 4;
          NoNewPrivileges = true;
          RestrictAddressFamilies = "AF_UNIX";
          UMask = "0077";
        };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-hot-corners = {
        Unit = { Description = "Native corner action policy"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" ]; };
        Service = { ExecStart = "${hotCorners}/bin/lumen-hot-corners watch"; Restart = "on-failure"; RestartSec = 2; UMask = "0077"; Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ]; };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-spaces = {
        Unit = { Description = "Application desktop assignments and recent desktop order"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" ]; };
        Service = { ExecStart = "${spaces}/bin/lumen-spaces watch"; Restart = "on-failure"; RestartSec = 2; UMask = "0077"; Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ]; };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-clipboard-history = lib.mkIf cfg.integrations.clipboard.enable {
        Unit = { Description = "Opt-in ephemeral text clipboard history"; PartOf = sessionOwners; After = [ "sway-session.target" ]; ConditionPathExists = "${config.xdg.stateHome}/lumen-desktop/clipboard/consent"; };
        Service = { ExecStart = "${clipboardHistory}/bin/lumen-clipboard-history watch"; Restart = "on-failure"; RestartSec = 2; UMask = "0077"; Environment = [ "XDG_STATE_HOME=${config.xdg.stateHome}" ]; StandardOutput = "null"; };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-nix-settings = {
        Unit = { Description = "Build authoritative desktop Nix settings"; PartOf = sessionOwners; Before = [ "lumen-desktop-shell.service" "lumen-display-layout.service" "lumen-appearance.service" ]; };
        Service = { Type = "oneshot"; ExecStart = "${nixSettings}/bin/lumen-nix-settings sync"; RemainAfterExit = true; };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-wallpaper-preferences = {
        Unit = { Description = "Apply selected per-display backgrounds"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" "lumen-nix-settings.service" ]; Requires = [ "lumen-nix-settings.service" ]; };
        Service = { ExecStart = "${wallpaperPreferences}/bin/lumen-wallpaper-preferences"; Restart = "on-failure"; RestartSec = 3; UMask = "0077"; };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-input-preferences = {
        Unit = { Description = "Apply saved per-device input preferences"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" "lumen-nix-settings.service" ]; Requires = [ "lumen-nix-settings.service" ]; };
        Service = { ExecStart = "${inputPreferences}/bin/lumen-input-preferences"; Restart = "on-failure"; RestartSec = 3; UMask = "0077"; };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-display-layout = {
        Unit = { Description = "Apply Nix monitor layouts"; PartOf = [ "sway-session.target" ]; After = [ "sway-session.target" "lumen-nix-settings.service" ]; Requires = [ "lumen-nix-settings.service" ]; };
        Service = { ExecStart = "${displayLayout}/bin/lumen-display-layout"; Restart = "on-failure"; RestartSec = 3; UMask = "0077"; };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-file-operations = {
        Unit = { Description = "Files background file operations"; PartOf = sessionOwners; };
        Service = { ExecStart = "${fileOperations}/bin/lumen-file-operations"; Restart = "on-failure"; UMask = "0077"; TimeoutStopSec = 120; };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-notifications = {
        Unit = { Description = "Desktop notification service and history"; PartOf = sessionOwners; After = [ "lumen-nix-settings.service" ]; Requires = [ "lumen-nix-settings.service" ]; };
        Service = {
          Type = "dbus";
          BusName = "org.freedesktop.Notifications";
          # Nix wraps Mako as .mako-wrapped; match both executable names.
          ExecStartPre = lib.mkIf cfg.integrations.replaceExistingShell "-${pkgs.procps}/bin/pkill -x (mako|[.]mako-wrapped)";
          ExecStart = "${notifications}/bin/lumen-notifications serve";
          Restart = "on-failure";
          RestartSec = 2;
          UMask = "0077";
        };
        Install.WantedBy = [ "sway-session.target" ];
      };
      # Prepare a new cache alongside settings. A shell started on its own
      # also requests the job. Cache failure leaves Qt free to compile normally.
      lumen-shell-cache = lib.mkIf (shellCache != null) {
        Unit = {
          Description = "Prepare the compiled Lumen shell cache";
          ConditionPathExists = "!${shellCachePath}/.precompiled";
          Before = [ "lumen-desktop-shell.service" ];
        };
        Service = {
          Type = "oneshot";
          Environment = [ "QML_DISK_CACHE_PATH=${shellCachePath}" ];
          ExecStart = pkgs.writeShellScript "seed-compiled-shell-cache" ''
            set -euo pipefail
            cache="$QML_DISK_CACHE_PATH"
            if ! mkdir -p -m700 "$cache"; then
              echo "Compiled cache unavailable; using normal QML compilation." >&2
              exit 0
            fi
            if [[ ! -e "$cache/.precompiled" ]]; then
              if ${pkgs.coreutils}/bin/install -m600 ${shellCache}/* "$cache/"; then
                touch "$cache/.precompiled" || :
              else
                echo "Compiled cache could not be seeded; using normal QML compilation." >&2
              fi
            fi
          '';
        };
        Install.WantedBy = [ "lumen-nix-settings.service" "lumen-desktop-shell.service" ];
      };
      lumen-desktop-shell = {
        Unit = {
          Description = "Lumen-style desktop menu bar and Dock";
          StartLimitIntervalSec = 60;
          StartLimitBurst = 3;
          OnFailure = lib.optional cfg.integrations.shellRecovery.enableFallback "lumen-desktop-recovery.service";
          PartOf = sessionOwners;
          After = [ "graphical-session.target" "lumen-file-operations.service" "lumen-nix-settings.service" ];
          Wants = [ "lumen-notifications.service" "lumen-file-operations.service" ];
          Requires = [ "lumen-nix-settings.service" ];
        };
        Service = {
          ExecStart = if cfg.diagnostics.profileLogin then
            "${import ../packages/login-profile.nix { inherit pkgs; }}/bin/lumen-login-profile launch ${shellLauncher}/bin/lumen-desktop-shell ${pkgs.qt6.qtdeclarative}/bin/qmlprofiler ${pkgs.systemd}/bin/systemctl"
            else "${shellLauncher}/bin/lumen-desktop-shell";
          Restart = if recovery.supervise then "always" else "on-failure";
          TimeoutStopSec = lib.mkIf recovery.supervise 4;
          RestartSec = 2;
        } // lib.optionalAttrs (shellCache != null) {
          Environment = [ "QML_DISK_CACHE_PATH=${shellCachePath}" ];
        };
        Install.WantedBy = [ "sway-session.target" ];
      };
      lumen-desktop-recovery = lib.mkIf cfg.integrations.shellRecovery.enableFallback {
        Unit = { Description = "Independent desktop recovery terminal"; PartOf = sessionOwners; };
        Service = { Environment = lib.optional recovery.terminateOnFailure "LUMEN_RECOVERY_LOGOUT=1"; Type = "exec"; ExecStart = "${shellRecovery}/bin/lumen-session-recovery"; Restart = "no"; UMask = "0077"; };
      };
    };
  };
  };
}
