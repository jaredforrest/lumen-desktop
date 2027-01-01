{ pkgs, lib, swayPackage, user, displayName, authAssets, fontConfig,
  quickshell, greeterExtraConfig, allowUnsupportedGpu, startupTiming }:
let
  greeterClient = pkgs.writeTextFile {
    name = "lumen-greeter-client";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      def main [] {
        $env.FONTCONFIG_FILE = "${fontConfig}"
        try {
          ${if startupTiming then ''
            $env.LUMEN_AUTH_STARTUP_TIMING = "1"
            ^${pkgs.systemd}/bin/systemd-cat --identifier=lumen-greeter-startup -- ${
              quickshell
            }/bin/quickshell --no-color --path ${authAssets}/greeter.qml
          '' else ''^${quickshell}/bin/quickshell --path ${authAssets}/greeter.qml''}
          ^${pkgs.coreutils}/bin/touch $env.LUMEN_AUTH_SUCCESS
        } catch {}
        ^${swayPackage}/bin/swaymsg exit
      }
    '';
  };
  swayConfig = pkgs.writeText "lumen-greeter-sway.conf" ''
    xwayland disable
    output * bg #080b0f solid_color
    ${greeterExtraConfig}
    seat * hide_cursor 3000
    exec ${greeterClient}
  '';
  greeter = pkgs.writeTextFile {
    name = "lumen-greeter";
    destination = "/bin/lumen-greeter";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      def main [] {
        $env.LUMEN_AUTH_NAME = ${builtins.toJSON displayName}
        $env.LUMEN_AUTH_USER = ${builtins.toJSON user}
        $env.LUMEN_AUTH_SESSION = "${swayPackage}/bin/sway"
        $env.LUMEN_AUTH_UNSUPPORTED_GPU = "${if allowUnsupportedGpu then "1" else "0"}"
        ${lib.optionalString allowUnsupportedGpu ''$env.SWAY_UNSUPPORTED_GPU = "1"''}
        $env.XDG_CURRENT_DESKTOP = "sway"
        let marker = (^${pkgs.coreutils}/bin/mktemp | str trim)
        $env.LUMEN_AUTH_SUCCESS = $marker
        ^${pkgs.coreutils}/bin/rm $marker
        try { ^${swayPackage}/bin/sway ${
          lib.optionalString allowUnsupportedGpu "--unsupported-gpu"
        } --config ${swayConfig} } catch {}
        if ($marker | path exists) {
          ^${pkgs.coreutils}/bin/rm -f $marker
          exit 0
        }
        ^${pkgs.coreutils}/bin/rm -f $marker
        exec ${pkgs.tuigreet}/bin/tuigreet --time --remember --asterisks --cmd ${swayPackage}/bin/sway
      }
    '';
  };
in { inherit greeter greeterClient; }
