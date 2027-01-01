{ pkgs, quickshell, privateBus, browserPipeChild, settings }:
pkgs.mkShell {
  shellHook = "${pkgs.nushell}/bin/nu ${./develop-models.nu} ${
    import ./model-scripts.nix { inherit pkgs; }
  }";
  buildInputs = [ (pkgs.callPackage ./artifact-staging.nix { }) ];
  packages = [
    pkgs.nodejs
    pkgs.nushell
    pkgs.bubblewrap
    (import ../tests/desktop/portal-permission-provider-rust { inherit pkgs; })
    (import ../tests/desktop/portal-pane-rust { inherit pkgs; })
    (pkgs.callPackage ../tests/desktop/provider-isolation { inherit pkgs; })
    (import ../tests/desktop/capture-observation-shim { inherit pkgs; })
    (import ../tests/desktop/application-isolation { inherit pkgs; })
    (pkgs.callPackage ./ci-native-namespace-policy.nix { })
    (pkgs.callPackage ./office-capability-records.nix { })
    privateBus
    browserPipeChild
    settings
    (pkgs.callPackage ./file-preview.nix { })
    (pkgs.callPackage ./shell-ipc.nix { })
    (pkgs.callPackage ./power-status.nix { })
    (pkgs.callPackage ./portal-permissions.nix { })
    pkgs.nix
    pkgs.git
    pkgs.dbus
    quickshell
    pkgs.sway
    pkgs.grim
    pkgs.wtype
    pkgs.foot
    pkgs.imagemagick
    pkgs.gitleaks
    pkgs.util-linux
  ];
  __EGL_VENDOR_LIBRARY_FILENAMES = "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json";
  QML_IMPORT_PATH = "${pkgs.qt6.qtmultimedia}/lib/qt-6/qml";
  QT_PLUGIN_PATH = "${pkgs.qt6.qtmultimedia}/lib/qt-6/plugins";
  LUMEN_TEST_SETTINGS_COMMAND = "${settings}/bin/lumen-nix-settings";
}
