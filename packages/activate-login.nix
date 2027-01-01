{ pkgs, greeter }:
let
  greeterConfig = (pkgs.formats.toml {}).generate "greetd.toml" {
    default_session = { command = "${greeter}/bin/lumen-greeter"; user = "greeter"; };
    terminal.vt = 1;
  };
  activateLogin = pkgs.writeTextFile {
    name = "lumen-auth-activate-login";
    destination = "/bin/lumen-auth-activate-login";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      def --wrapped main [...args] {
        if (^${pkgs.coreutils}/bin/id -u | str trim) != "0" {
          print --stderr "Run this command with administrator privileges."
          exit 1
        }
        let directory = "/run/systemd/system/greetd.service.d"
        ^${pkgs.coreutils}/bin/install -d -m 0755 $directory
        $"[Service]\nExecStart=\nExecStart=${pkgs.greetd}/bin/greetd --config ${
          greeterConfig
        }\n" | save --force ($directory | path join 90-lumen-auth.conf)
        ^${pkgs.systemd}/bin/systemctl daemon-reload
        print "Login screen configured for the next greetd restart."
        if ($args.0? | default "") == "--restart" {
          ^${pkgs.systemd}/bin/systemctl restart greetd
        }
      }
    '';
  };
in activateLogin
