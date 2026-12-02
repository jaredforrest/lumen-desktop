{ pkgs, effects ? false, displaySpaces ? true, ownedGeometryEvents ? true, nativeFocusGuard ? true, allDesktopProjection ? (nativeFocusGuard && displaySpaces && ownedGeometryEvents) }:
let
  pins = import ./compositor-source-pins.nix;
  fetchSource = repo: variant: pkgs.fetchFromGitHub ({
    owner = "jaredforrest";
    inherit repo;
  } // pins.${repo}.${variant});
  repo = if effects then "swayfx" else "sway";
  variant =
    if !displaySpaces then "no-spaces"
    else if !nativeFocusGuard then "no-focus"
    else if !ownedGeometryEvents then "no-geometry"
    else if !allDesktopProjection then "no-projection"
    else if effects then "integration"
    else "default";
  alignedWlroots = pkgs.wlroots_0_20.overrideAttrs {
    src = pkgs.fetchzip {
      url = "https://codeload.github.com/jaredforrest/wlroots/legacy.tar.gz/${pins.wlroots.integration.rev}";
      extension = "tar.gz";
      inherit (pins.wlroots.integration) hash;
    };
  };
  compositor = if effects then pkgs.swayfx-unwrapped.override {
    inherit (pkgs) json_c;
    wlroots_0_20 = alignedWlroots;
    scenefx = (pkgs.scenefx.override { wlroots_0_20 = alignedWlroots; }).overrideAttrs {
      src = fetchSource "scenefx" "integration";
    };
  } else pkgs.sway-unwrapped.override { inherit (pkgs) json_c; wlroots_0_20 = alignedWlroots; };
  expectedVersion = if effects then "0.6.1" else "1.12";
in
assert pkgs.lib.assertMsg (compositor.version == expectedVersion && pkgs.wlroots_0_20.version == "0.20.2" && (!effects || pkgs.scenefx.version == "0.5"))
  "Revalidate Lumen's compositor source pins before upgrading Sway, wlroots, or SceneFX.";
assert pkgs.lib.assertMsg (builtins.hasAttr variant pins.${repo}
  && builtins.length (builtins.filter (enabled: !enabled) [ displaySpaces nativeFocusGuard ownedGeometryEvents ]) <= 1
  && (!allDesktopProjection || (displaySpaces && nativeFocusGuard && ownedGeometryEvents)))
  "This Lumen compositor variant has no matching source pin.";
pkgs.sway.override {
  sway-unwrapped = compositor.overrideAttrs (old: {
    src = fetchSource repo variant;
    postPatch = (old.postPatch or "") + pkgs.lib.optionalString (nativeFocusGuard && displaySpaces) ''
      ${pkgs.stdenv.cc}/bin/cc -std=c11 -Wall -Wextra -Werror -pedantic -Iinclude -I${pkgs.json_c.dev}/include/json-c test/lumen_transfer_policy_test.c -L${pkgs.json_c}/lib -Wl,-rpath,${pkgs.json_c}/lib -ljson-c -o .lumen-transfer-boundary-test
      ./.lumen-transfer-boundary-test
    '';
    mesonFlags = (old.mesonFlags or [ ]) ++ [ "-Dwerror=true" ];
    buildInputs = (old.buildInputs or [ ]) ++ pkgs.lib.optional nativeFocusGuard pkgs.openssl;
  });
}
