{ pkgs, timeZone ? "Europe/London" }:
let
  setupPath = builtins.toJSON (pkgs.lib.makeBinPath [ pkgs.vdirsyncer pkgs.libsecret ]);
  calendarPath = builtins.toJSON (pkgs.lib.makeBinPath [ googleSync setup pkgs.vdirsyncer pkgs.libsecret ]);
  inherit (import ./calendar-runtimes.nix { inherit pkgs; }) calendarRuntime setupRuntime;
  setup = pkgs.writeTextFile {
    name = "lumen-icloud-setup";
    destination = "/bin/lumen-icloud-setup";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      def --wrapped main [...args] {
        $env.PATH = ((${setupPath} | split row ':') ++ $env.PATH)
        exec ${setupRuntime}/bin/lumen-icloud-setup ...$args
      }
    '';
  };
  calendar = pkgs.writeTextFile {
    name = "lumen-calendar";
    destination = "/bin/lumen-calendar";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      def --wrapped main [...args] {
        $env.PATH = (["${calendarRuntime}/bin"] ++ (${calendarPath} | split row ':') ++ $env.PATH)
        $env.CALENDAR_DESKTOP_PREFIX = "lumen"
        $env.CALENDAR_UID_SUFFIX = "@lumen-desktop.local"
        $env.LUMEN_CALENDAR_TIMEZONE = ${builtins.toJSON timeZone}
        exec ${calendarRuntime}/bin/desktop-calendar ...$args
      }
    '';
  };
  googleSync = pkgs.writeTextFile {
    name = "lumen-google-calendar-sync";
    destination = "/bin/lumen-google-calendar-sync";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      def --wrapped main [...args] {
        $env.LUMEN_CALENDAR_TIMEZONE = ${builtins.toJSON timeZone}
        exec ${calendarRuntime}/bin/desktop-google-calendar-sync ...$args
      }
    '';
  };
  googleSetup = pkgs.writeTextFile {
    name = "lumen-google-calendar-setup";
    destination = "/bin/lumen-google-calendar-setup";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      def main [] {
        exec ${pkgs.gnome-online-accounts-gtk}/bin/gnome-online-accounts-gtk
      }
    '';
  };
in pkgs.symlinkJoin {
  name = "lumen-personal-services";
  paths = [ calendar googleSync setup googleSetup ];
  passthru = { inherit calendarRuntime; };
}
