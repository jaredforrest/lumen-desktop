{ pkgs, system, compositorPkgs, settings, session, privateBus, ... }:
{
  test-screen-reader = import ../tests/desktop/screen_reader_package.nix { inherit pkgs; };
  test-screen-reader-tools = pkgs.symlinkJoin { name = "screen-reader-test-tools";
      paths = [ pkgs.glib.dev pkgs.util-linux ]; };
  test-speech-source = pkgs.speechd.src;
  test-speech-dispatcher = import ../tests/desktop/speech_dispatcher_package.nix { inherit pkgs; };
  test-session-lock = import ../tests/desktop/wayland-fixtures { inherit pkgs; };
  test-session-bus = pkgs.dbus;
  clipboard-observer = import ../packages/clipboard-wire.nix { inherit pkgs; };
  test-clipboard-producer = import ../tests/desktop/wayland-fixtures { inherit pkgs; };
  test-window-relationships = import ../tests/desktop/window_relationship_client.nix { inherit pkgs; };
  test-xwayland-server = compositorPkgs.xwayland;
  test-xwayland-relationships = import ../tests/desktop/xwayland_relationship_client.nix { inherit pkgs; };
  test-constraint-client = import ../tests/desktop/constraint_client.nix { inherit pkgs; };
  test-typography = import ../tests/desktop/typography_probe.nix { inherit pkgs; };
  test-calendar-qa = import ../tests/desktop/calendar-qa { inherit pkgs; };
  test-calendar-runtime = session.personalServices.calendarRuntime;
  test-fixture-providers = import ../tests/desktop/provider-isolation { inherit pkgs; };
  test-typography-corpus = import ../tests/desktop/typography-corpus { inherit pkgs; };
  test-capture-observation-shim = import ../tests/desktop/capture-observation-shim { inherit pkgs; };
  test-application-isolation = import ../tests/desktop/application-isolation { inherit pkgs; };
  test-speech-transport-fixture = import ../tests/desktop/speech-transport-rust { inherit pkgs; };
  test-force-quit-native = import ../tests/desktop/force-quit-native { inherit pkgs privateBus; };
  test-application-control = pkgs.callPackage ../packages/application-control.nix { };
  test-input-pane-fixture = import ../tests/desktop/input-pane-rust { inherit pkgs; };
  test-transport-frame-fixture = import ../tests/desktop/transport-frame-rust { inherit pkgs; };
  test-portal-permission-provider-fixture = import ../tests/desktop/portal-permission-provider-rust { inherit pkgs; };
  test-portal-pane-fixture = import ../tests/desktop/portal-pane-rust { inherit pkgs; };
  test-portal-permissions-native-fixture = import ../tests/desktop/portal-permissions-native-rust { inherit pkgs; };
  test-mpris-mock-fixture = import ../tests/desktop/mpris-mock-rust { inherit pkgs; };
  test-menu-exporter-fixture = import ../tests/desktop/fixtures/menu-exporter-rust { inherit pkgs; };
  test-menu-native-fixture = import ../tests/desktop/menu-native-rust { inherit pkgs; };
  test-lifecycle-native-fixture = import ../tests/desktop/lifecycle-native-rust { inherit pkgs; };
  test-toplevel-identity-wire = import ../tests/desktop/toplevel-identity-wire-rust { inherit pkgs; };
  test-toplevel-identity-environment = pkgs.coreutils;
  test-window-inventory-environment = pkgs.buildEnv { name = "lumen-window-inventory-environment";
      paths = [ pkgs.coreutils privateBus pkgs.glib (import ../tests/desktop/provider-isolation { inherit pkgs; }) ]; };
  test-projection-environment = pkgs.buildEnv { name = "lumen-projection-environment";
      paths = [ pkgs.coreutils privateBus pkgs.glib pkgs.grim (import ../tests/desktop/projection_pointer_driver.nix {
              inherit pkgs; }) (import ../tests/desktop/projection-client-rust {
              inherit pkgs; }) (import ../tests/desktop/wayland-fixtures { inherit pkgs; }) (
              import ../tests/desktop/provider-isolation { inherit pkgs; }) ]; };
  test-projection-protocol-client = import ../tests/desktop/projection-client-rust { inherit pkgs; };
  test-toplevel-identity-legacy-compositor = compositorPkgs.sway;
  test-media-control-fixture = import ../tests/desktop/media-control-rust { inherit pkgs; };
  test-system-popover-fixture = import ../tests/desktop/system-popover-rust { inherit pkgs; };
  test-owned-window-context-fixture = import ../tests/desktop/owned-window-context-rust { inherit pkgs; };
  test-search-history-fixture = import ../tests/desktop/search-history-rust { inherit pkgs; };
  test-consumer-fit-fixture = import ../tests/desktop/consumer-fit-rust { inherit pkgs; };
  test-settings-search-fixture = import ../tests/desktop/settings-search-rust { inherit pkgs; };
  test-native-groups-fixture = import ../tests/desktop/native-groups-rust { inherit pkgs; };
}
