{ pkgs, system, quickshell, session, auth, privateBus, ... }:
{
  lock-launcher = let
    launcher = import ../packages/lock-launcher.nix { inherit pkgs; };
    fakeQuickshell = pkgs.writeTextFile {
      name = "fixture-lock-quickshell";
      destination = "/bin/quickshell";
      executable = true;
      text = ''
        #!${pkgs.nushell}/bin/nu
        def --wrapped main [...args: string] {
          if "--daemonize" in $args {
            if $env.LUMEN_LOCK_FIXTURE_MODE == "start-failed" { exit 1 }
            $args | to json | save --force $env.LUMEN_LOCK_FIXTURE_START
            exit 0
          }
          if "secure" in $args {
            print ($env.LUMEN_LOCK_FIXTURE_MODE == "covered")
            exit 0
          }
          exit 2
        }
      '';
    };
    fakeSwaylock = pkgs.writeTextFile {
      name = "fixture-swaylock";
      destination = "/bin/swaylock";
      executable = true;
      text = ''
        #!${pkgs.nushell}/bin/nu
        def --wrapped main [...args: string] {
          $args | to json | save --force $env.LUMEN_LOCK_FIXTURE_FALLBACK
        }
      '';
    };
  in builtins.derivation {
    name = "lumen-lock-launcher-fixture";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [
      "${../tests/auth/lock_launcher.nu}"
      "${launcher}/bin/lumen-lock-launcher"
      "${fakeQuickshell}/bin/quickshell"
      "${fakeSwaylock}/bin/swaylock"
    ];
    PATH = pkgs.lib.makeBinPath [ pkgs.nushell pkgs.coreutils ];
  };
  private-bus = builtins.derivation {
    name = "lumen-private-bus-fixture";
    inherit system;
    builder = "${privateBus}/bin/dbus-run-session";
    args = [ "--" "${pkgs.nushell}/bin/nu" "${../tests/project/private_bus.nu}" ];
    PATH = pkgs.lib.makeBinPath [ pkgs.dbus pkgs.nushell pkgs.coreutils ];
  };
  authorization-appearance = import ../tests/auth/polkit-appearance.nix { inherit pkgs; };
}
