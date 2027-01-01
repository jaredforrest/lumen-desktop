{ pkgs, session }:
let
  inherit (pkgs) lib;
  assets = ../../res/lumen-desktop;
  entries = (import ../../modules/home-entries.nix (session // { inherit assets lib; })).xdg.desktopEntries;
  check = entries: import ../../modules/app-policy.nix { inherit lib assets entries; };
  result = check entries;
  rejected = change: !(check (entries // { lumen-files = entries.lumen-files // change; })).ok;
  paths = map (icon: "${assets}/shell/${icon}") result.icons;
in
assert result.ok;
assert rejected { icon = "application-x-executable"; };
assert rejected { icon = ""; };
assert rejected { name = "lumen-files"; };
assert rejected { settings.StartupWMClass = "different"; };
assert rejected { exec = "wrong"; };
assert rejected { noDisplay = true; };
assert !(check (entries // { unreviewed = entries.lumen-files; })).ok;
assert !(check (entries // { lumen-extract-archive.noDisplay = false; })).ok;
builtins.derivation {
  name = "lumen-launcher-artwork";
  inherit (pkgs.stdenv.hostPlatform) system;
  builder = "${pkgs.nushell}/bin/nu";
  args = [ "-n" "${./app-artwork.nu}" ] ++ paths;
  PATH = lib.makeBinPath [ pkgs.librsvg pkgs.imagemagick ];
}
