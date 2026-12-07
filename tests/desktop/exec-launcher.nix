{ pkgs }:
let
  fixture = pkgs.runCommand "exec-launcher-fixture" {
    nativeBuildInputs = [ pkgs.rustc pkgs.stdenv.cc ];
  } ''
    mkdir -p "$out/bin"
    rustc --edition=2024 -Dwarnings ${./exec-launcher.rs} -o "$out/bin/probe"
  '';
  launcher = (import ../../packages/exec-launcher.nix { inherit pkgs; }) {
    name = "exec-launcher-check";
    command = "${fixture}/bin/probe";
    runtimeInputs = [ pkgs.coreutils ];
  };
  plainLauncher = (import ../../packages/exec-launcher.nix { inherit pkgs; }) {
    name = "exec-launcher-plain-check";
    command = "${fixture}/bin/probe";
  };
in pkgs.runCommand "exec-launcher-behavior" { } ''
  ${fixture}/bin/probe ${launcher}/bin/exec-launcher-check ${pkgs.coreutils}/bin
  ${fixture}/bin/probe ${plainLauncher}/bin/exec-launcher-plain-check ""
  touch "$out"
''
