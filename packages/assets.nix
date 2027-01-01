{ pkgs, icons ? null, wallpaper ? ../res/lumen-desktop/shell/wallpaper.png, brandMark ? null }:
assert builtins.pathExists wallpaper;
assert icons == null || builtins.pathExists icons;
assert brandMark == null || builtins.pathExists brandMark;
let
  svgFiles = directory: if directory == null then { } else pkgs.lib.listToAttrs (
    map (file: {
      name = pkgs.lib.removePrefix "${toString directory}/" (toString file);
      value = file;
    }) (builtins.filter (file: pkgs.lib.hasSuffix ".svg" (toString file))
      (pkgs.lib.filesystem.listFilesRecursive directory))
  );
  sources = svgFiles ../res/lumen-desktop/shell/reference-icons // svgFiles icons;
  cacheable = name:
    let
      svg = pkgs.lib.toLower (builtins.readFile sources.${name});
      localReferences = pkgs.lib.replaceStrings [ "href=\"#" "href=\"data:" "url(#" ]
        [ "local=\"#" "local=\"data:" "local(#" ] svg;
    in pkgs.lib.hasInfix "<svg" svg
      && !(pkgs.lib.any (word: pkgs.lib.hasInfix word svg)
      [ "<text" ":text" "<foreignobject" ":foreignobject" "<!doctype" "<!entity" "@import" "data:image/svg" ])
      && builtins.length (builtins.split "href[[:space:]]*=" localReferences) == 1
      && builtins.length (builtins.split "url[[:space:]]*\\(" localReferences) == 1;
in
builtins.derivation {
  name = "lumen-desktop-assets";
  system = pkgs.stdenv.hostPlatform.system;
  builder = "${pkgs.nushell}/bin/nu";
  args = [
    "${./assets.nu}"
    "${import ./model-source.nix { inherit pkgs; }}"
    "${wallpaper}"
    (if brandMark == null then "" else "${brandMark}")
    (if icons == null then "" else "${icons}")
    "${pkgs.quickshell}/bin/quickshell"
    "${./render-reference-icons.qml}"
    "${pkgs.dbus}/bin/dbus-run-session"
  ];
  PATH = pkgs.lib.makeBinPath [
    pkgs.coreutils
    pkgs.dbus
  ];
  # Font-dependent or external artwork keeps its original runtime rendering.
  referenceIconCache = builtins.toJSON (builtins.filter cacheable (builtins.attrNames sources));
} // {
  # A shell-only revision must not change the greeter embedded in a boot image.
  authSource = ../res/lumen-desktop/auth;
  authWallpaper = wallpaper;
}
