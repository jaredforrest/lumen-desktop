{ pkgs, system, self, nixpkgs, quickshell, session, office, privateBus, ... }:
{
  exec-launcher = import ../tests/desktop/exec-launcher.nix { inherit pkgs; };
  shell-launcher = session.shellLauncher;
  login-resources = import ../packages/login-profile.nix { inherit pkgs; };
  artifact-staging = pkgs.callPackage ../packages/artifact-staging.nix { };
  recovery-policy-vm = import ../tests/desktop/recovery-policy-vm.nix { inherit nixpkgs system; };
  document-history-safety = import ../packages/document-history.nix { inherit pkgs; };
  fixture-providers = import ../tests/desktop/provider-isolation { inherit pkgs; };
  capture-observation-shim = import ../tests/desktop/capture-observation-shim { inherit pkgs; };
  gi-deprecation-rust = import ../tests/desktop/gi-deprecation-rust { inherit pkgs; };
  application-isolation = import ../tests/desktop/application-isolation { inherit pkgs; };
  remote-peer-identity = import ../tests/desktop/remote-peer-identity-rust { inherit pkgs; };
  file-jobs-rust = import ../packages/file-jobs-rust.nix { inherit pkgs; };
  ci-native-namespace-policy = import ../packages/ci-native-namespace-policy.nix { inherit pkgs; };
  office-capability-records = import ../packages/office-capability-records.nix { inherit pkgs; };
  file-tags = import ../packages/file-tags.nix { inherit pkgs; };
  file-surfaces-rust-wip = import ../packages/file-surfaces-rust-wip.nix { inherit pkgs; };
  file-watch = import ../packages/file-watch.nix { inherit pkgs; };
  launch-app = session.launchApp;
  open-folder = session.openFolder;
  extract-archive = session.archiveLauncher;
  file-jobs = pkgs.callPackage ../packages/file-jobs-rust.nix { };
  shortcut-registry = import ../tests/project/shortcuts.nix { inherit nixpkgs system; };
  shortcut-hints = let
    defaults = import ../tests/project/shortcuts.nix { inherit nixpkgs system; bundle = true; editable = true; };
    rebound = import ../tests/project/shortcuts.nix { inherit nixpkgs system; bundle = true; editable = true;
        settingsValues.shortcuts.rebindings."window.fullscreen.toggle" = "Mod4+Control+x"; };
    removed = import ../tests/project/shortcuts.nix { inherit nixpkgs system; extraBindings."Mod4+Control+f" = null; };
    replaced = import ../tests/project/shortcuts.nix { inherit nixpkgs system;
        extraBindings."Mod4+Control+f" = "exec printf consumer"; };
  in builtins.derivation {
    name = "lumen-shortcut-hint-fixture";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [ "${../tests/project/shortcut_hints.nu}" "${defaults}" "${rebound}" "${removed}" "${replaced}" ];
  };
  reference-icon-cache = import ../tests/desktop/icon-cache.nix { inherit pkgs; };
  offscreen-qml = builtins.derivation {
    name = "lumen-offscreen-qml";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [ "${../tests/project/offscreen_qml.nu}"
      "${import ../packages/model-source.nix { inherit pkgs; root = self; }}" ];
    PATH = pkgs.lib.makeBinPath [ pkgs.rustc pkgs.stdenv.cc pkgs.quickshell pkgs.coreutils privateBus pkgs.dbus (
            pkgs.callPackage ../packages/appearance-rust.nix {}) (pkgs.callPackage ../packages/shortcuts.nix {}) (
            pkgs.callPackage ../packages/desktop-layout.nix {}) ];
    LUMEN_TEST_TRUE = "${pkgs.coreutils}/bin/true";
    LUMEN_TEST_FONTCONFIG = (import ../packages/font-configuration.nix { inherit pkgs; }) {
      fontDirectories = [ "${pkgs.dejavu_fonts}/share/fonts" ];
    };
    QML_IMPORT_PATH = "${pkgs.qt6.qtmultimedia}/lib/qt-6/qml";
    QT_PLUGIN_PATH = "${pkgs.qt6.qtmultimedia}/lib/qt-6/plugins";
    LUMEN_FILES_BIN = "${pkgs.callPackage ../packages/file-surfaces-rust-wip.nix {}}/bin/lumen-files-rust-wip";
    LUMEN_FILE_JOBS_BIN = "${pkgs.callPackage ../packages/file-jobs-rust.nix {}}/bin/lumen-file-jobs";
    LUMEN_FILE_TAGS_BIN = "${pkgs.callPackage ../packages/file-tags.nix {}}/bin/lumen-file-tags";
    TZDIR = "${pkgs.tzdata}/share/zoneinfo";
  };
}
