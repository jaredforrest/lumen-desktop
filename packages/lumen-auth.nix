{ pkgs, lib ? pkgs.lib, swayPackage ? pkgs.sway, user ? "user", displayName ? user, assets ? ../res/lumen-desktop,
    greeterExtraConfig ? "", allowUnsupportedGpu ? false, startupTiming ? false, quickshellPackage ? null }:
let
  quickshell = if quickshellPackage == null then import ./quickshell-runtime.nix {
      inherit pkgs; } else quickshellPackage;
  lockLauncher = import ./lock-launcher.nix { inherit pkgs; };
  authAssets = builtins.derivation {
    name = "lumen-auth-assets";
    system = pkgs.stdenv.hostPlatform.system;
    builder = "${pkgs.nushell}/bin/nu";
    args = [
      "${./auth-assets.nu}"
      (assets.authSource or "${assets}/auth")
      (assets.authWallpaper or "${assets}/shell/wallpaper.png")
    ];
    PATH = pkgs.lib.makeBinPath [ pkgs.coreutils ];
  };
  fontConfig = (import ./font-configuration.nix { inherit pkgs; }) {
    fontDirectories = [
      "${pkgs.callPackage ./interlude.nix {}}/share/fonts"
      "${pkgs.dejavu_fonts}/share/fonts"
    ];
  };
  lock = pkgs.writeTextFile {
    name = "lumen-lock";
    destination = "/bin/lumen-lock";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      def main [] {
        $env.FONTCONFIG_FILE = "${fontConfig}"
        $env.LUMEN_AUTH_NAME = ${builtins.toJSON displayName}
        exec ${lockLauncher}/bin/lumen-lock-launcher ${quickshell}/bin/quickshell ${
          pkgs.swaylock
        }/bin/swaylock ${authAssets}/lock.qml
      }
    '';
  };
  inherit (import ./greeter.nix {
    inherit pkgs lib swayPackage user displayName authAssets fontConfig
      quickshell greeterExtraConfig allowUnsupportedGpu startupTiming;
  }) greeter greeterClient;
  activateLogin = import ./activate-login.nix { inherit pkgs greeter; };
in { inherit lock greeter greeterClient fontConfig activateLogin; assets = authAssets; }
