{ pkgs }:
let
  source = ../res/lumen-desktop;
  inputs = pkgs.lib.fileset.toSource {
    root = source;
    fileset = pkgs.lib.fileset.fileFilter
      (file: file.hasExt "ts" || file.name == "tsconfig.json") source;
  };
in builtins.derivation {
  name = "lumen-model-scripts";
  system = pkgs.stdenv.hostPlatform.system;
  builder = "${pkgs.nushell}/bin/nu";
  args = [ "${./model-scripts.nu}" "${inputs}" ];
  PATH = pkgs.lib.makeBinPath [ pkgs.typescript pkgs.nodejs ];
}
