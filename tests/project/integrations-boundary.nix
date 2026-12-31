{ nixpkgs, c, optedIn, sharingConfigured, destinationConfigured, readerDisabled, readerEnabled, readerCollision,
    readerHome, defaultHome, optedInHome }:
assert !c.services.lumen-desktop.integrations.readerCommands.enable;
assert !((readerHome readerDisabled).wayland.windowManager.sway.config.keybindings.content ? "Mod4+Control+F8");
assert nixpkgs.lib.hasSuffix " where-am-i" (readerHome readerEnabled).wayland.windowManager.sway.config.keybindings
    .content."Mod4+Control+F8";
assert builtins.all (entry: entry.assertion) (readerHome readerEnabled).assertions;
assert map (entry: entry.message) (builtins.filter (entry: !entry.assertion) (readerHome readerCollision).assertions)
  == [ "Reader command bindings must not replace desktop shortcuts." ];
assert c.services.lumen-desktop.integrations.nearbySharing.providerPackage == null;
assert c.services.lumen-desktop.integrations.nearbySharing.label == "Nearby Sharing";
assert sharingConfigured.services.lumen-desktop.integrations.nearbySharing.label == "Fixture Sharing";
assert nixpkgs.lib.getName sharingConfigured.services.lumen-desktop.integrations.nearbySharing
    .providerPackage == "hello";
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
