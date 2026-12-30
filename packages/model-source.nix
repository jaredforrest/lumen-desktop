# Runtime assets and offscreen Rust fixtures must consume the same generated
# files. The latter use include_str!, so preserve the source tree layout.
{ pkgs, root ? null }:
let
  scripts = import ./model-scripts.nix { inherit pkgs; };
  source = if root == null then ../res/lumen-desktop else root;
in builtins.derivation {
  name = if root == null then "lumen-model-assets" else "lumen-offscreen-source";
  system = pkgs.stdenv.hostPlatform.system;
  builder = "${pkgs.nushell}/bin/nu";
  args = [ "${./model-source.nu}" "${source}" "${scripts}"
    (if root == null then "." else "res/lumen-desktop") ];
  PATH = pkgs.lib.makeBinPath [ pkgs.coreutils ];
}
