{ pkgs, pins, repo, displaySpaces, nativeFocusGuard, ownedGeometryEvents, allDesktopProjection, effects }:
let
  variants = [
    { enabled = !displaySpaces; name = "no-spaces"; }
    { enabled = !nativeFocusGuard; name = "no-focus"; }
    { enabled = !ownedGeometryEvents; name = "no-geometry"; }
    { enabled = !allDesktopProjection; name = "no-projection"; }
    { enabled = effects; name = "integration"; }
  ];
  variant = (pkgs.lib.findFirst (v: v.enabled) { name = "default"; } variants).name;
in
assert pkgs.lib.assertMsg (builtins.hasAttr variant pins.${repo}
  && builtins.length (builtins.filter (enabled: !enabled) [ displaySpaces nativeFocusGuard ownedGeometryEvents ]) <= 1
  && (!allDesktopProjection || (displaySpaces && nativeFocusGuard && ownedGeometryEvents)))
  "This Lumen compositor variant has no matching source pin.";
variant
