{ pkgs, launcher, quickshell, assets }:
let
  policy = pkgs.writeText "cache-seed-bus.conf" ''
    <busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>
    <policy context="default"><allow send_destination="*"/>
    <allow receive_sender="*"/><allow own="*"/></policy></busconfig>
  '';
in builtins.derivation {
  name = "lumen-compiled-shell-cache";
  system = pkgs.stdenv.hostPlatform.system;
  builder = "${pkgs.nushell}/bin/nu";
  args = [ "${./compiled-shell-cache.nu}" "${./shell-cache-seed.rs}" "${policy}" ];
  PATH = pkgs.lib.makeBinPath [
    pkgs.coreutils pkgs.jq pkgs.dbus pkgs.rustc pkgs.stdenv.cc pkgs.sway launcher
  ];
  SHELL_ASSETS = "${assets}/shell";
  QUICKSHELL = "${quickshell}/bin/quickshell";
  LOCALE_ARCHIVE = "${pkgs.glibcLocales}/lib/locale/locale-archive";
}
