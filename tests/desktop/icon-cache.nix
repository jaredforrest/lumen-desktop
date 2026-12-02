{ pkgs }:
let
  assets = import ../../packages/assets.nix { inherit pkgs; };
  policy = pkgs.writeText "icon-test-bus.conf" ''
    <busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>
    <policy context="default"><allow send_destination="*"/>
    <allow receive_sender="*"/><allow own="*"/></policy></busconfig>
  '';
in pkgs.runCommand "lumen-reference-icon-cache-check" {
  nativeBuildInputs = [ pkgs.rustc pkgs.stdenv.cc pkgs.quickshell pkgs.imagemagick pkgs.dbus ];
  LUMEN_TEST_ASSETS = assets;
  FONTCONFIG_FILE = (import ../../packages/font-configuration.nix { inherit pkgs; }) {
    fontDirectories = [ "${pkgs.dejavu_fonts}/share/fonts" ];
  };
} ''
  rustc --edition=2024 -Dwarnings --test ${./.}/icon_cache_qml.rs -o icon-test
  dbus-run-session --config-file ${policy} -- ./icon-test --nocapture
  touch "$out"
''
