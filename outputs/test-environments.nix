{ pkgs, compositorPkgs, quickshell, profileBridge, office, ... }:
{
  test-group-presentation-environment = pkgs.buildEnv {
    name = "lumen-group-presentation-environment";
    paths = [ pkgs.coreutils pkgs.dbus pkgs.grim pkgs.wtype pkgs.nushell ];
  };
  test-space-transfer-environment = pkgs.buildEnv {
    name = "lumen-space-transfer-environment";
    paths = [ pkgs.coreutils pkgs.dbus pkgs.grim pkgs.wtype pkgs.nushell pkgs.bashInteractive pkgs.foot ];
  };
  test-switcher-fixture = import ../tests/desktop/switcher-rust { inherit pkgs; };
  test-spaces-placement-fixture = import ../tests/desktop/spaces-placement-rust { inherit pkgs; };
  test-notification-native-fixture = import ../tests/desktop/notification-rust { inherit pkgs; };
  test-desktop-policy-fixture = import ../tests/desktop/desktop-policy-rust { inherit pkgs; };
  test-text-sizing-fixture = import ../tests/desktop/text-sizing-rust { inherit pkgs; };
  test-power-provider-fixture = import ../tests/desktop/power-provider-fixture { inherit pkgs; };
  test-network-connectivity-provider-fixture = import ../tests/desktop/network-connectivity-provider-fixture {
      inherit pkgs; };
  test-effects-software-render = import ../tests/desktop/effects-software-render { inherit pkgs; };
  test-office-tools = pkgs.poppler-utils;
  test-office-dialog-tools = pkgs.writeText "lumen-office-dialog-tools.json" (builtins.toJSON {
    portal = "${pkgs.xdg-desktop-portal}/libexec/xdg-desktop-portal";
    backend = "${pkgs.xdg-desktop-portal-gtk}/libexec/xdg-desktop-portal-gtk";
    backendData = "${pkgs.xdg-desktop-portal-gtk}/share";
    iconData = [ "${pkgs.adwaita-icon-theme}/share" "${pkgs.hicolor-icon-theme}/share" ];
    fontConfig = (import ../packages/font-configuration.nix { inherit pkgs; }) {
      fontDirectories = [ "${pkgs.dejavu_fonts}/share/fonts" ];
    };
    bus = "${pkgs.dbus}/bin/dbus-daemon";
  });
  test-offscreen-font-config = (import ../packages/font-configuration.nix { inherit pkgs; }) {
    fontDirectories = [ "${pkgs.dejavu_fonts}/share/fonts" ];
  };
  test-owned-font-config = (import ../packages/font-configuration.nix { inherit pkgs; }) {
    fontDirectories =
        [ "${pkgs.callPackage ../packages/interlude.nix {}}/share/fonts" "${pkgs.dejavu_fonts}/share/fonts" ];
  };
  test-application-software-driver = pkgs.mesa;
  shell-runtime = quickshell;
  test-owned-geometry-legacy-compositor = import ../packages/sway-window-controls.nix { pkgs = compositorPkgs;
      ownedGeometryEvents = false; };
  test-owned-geometry-legacy-effects = import ../packages/sway-window-controls.nix { pkgs = compositorPkgs;
      effects = true; ownedGeometryEvents = false; };
  test-physical-keyboard = import ../tests/desktop/physical_keyboard_driver.nix { inherit pkgs; };
  test-application-font = pkgs.callPackage ../packages/interlude.nix {};
  test-pointer = import ../tests/desktop/pointer_driver.nix { inherit pkgs; };
  test-click-pointer = import ../tests/desktop/click_pointer.nix { inherit pkgs; };
  test-drag-pointer = import ../tests/desktop/drag_pointer.nix { inherit pkgs; };
  inherit (office) wordcraft gridcraft deckcraft;
  profile-bridge = profileBridge;
  profile-audit = import ../packages/lumen-profile-audit.nix { inherit pkgs; };
  asar-patch = import ../packages/asar-patch.nix { inherit pkgs; };
  prism = import ../packages/prism-nix-profile.nix { inherit pkgs profileBridge; };
}
