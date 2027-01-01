# Keep the build input of each runtime limited to its crate and explicit shared files.
{ pkgs, crate, support, extra ? [ ] }:
let
  root = ../res/lumen-desktop;
  files = [ (root + "/${crate}") ] ++ extra
    ++ map (name: root + "/runtime-support/${name}.rs") support;
in {
  src = pkgs.lib.fileset.toSource {
    inherit root;
    fileset = pkgs.lib.fileset.unions files;
  };
  sourceRoot = "source/${crate}";
}
