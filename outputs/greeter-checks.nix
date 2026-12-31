{ pkgs, system, auth, ... }:
{
  greeter-wrapper = let
    fakeSway = pkgs.writeTextFile {
      name = "fixture-sway";
      destination = "/bin/sway";
      executable = true;
      text = ''
        #!${pkgs.nushell}/bin/nu
        def --wrapped main [...args: string] {
          if ($env.LUMEN_TEST_SWAY_SUCCESS? | default "") == "1" {
            ^${pkgs.coreutils}/bin/touch $env.LUMEN_AUTH_SUCCESS
            exit 0
          }
          exit 1
        }
      '';
    };
    fakeTuigreet = pkgs.writeTextFile {
      name = "fixture-tuigreet";
      destination = "/bin/tuigreet";
      executable = true;
      text = ''
        #!${pkgs.nushell}/bin/nu
        def --wrapped main [...args: string] {
          $args | to json | save --force $env.LUMEN_TEST_LOG
        }
      '';
    };
    fixtureAuth = import ../packages/lumen-auth.nix { pkgs = pkgs // { tuigreet = fakeTuigreet; };
        swayPackage = fakeSway; };
  in builtins.derivation {
    name = "lumen-greeter-wrapper-fixture";
    inherit system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [ "${../tests/auth/greeter_wrapper.nu}" "${fixtureAuth.greeter}/bin/lumen-greeter" ];
    PATH = pkgs.lib.makeBinPath [ pkgs.nushell pkgs.coreutils ];
  };
}
