# Keep the package, test filter and execution order explicit in each provider.
{ pkgs }:
checks:
let
  target = pkgs.stdenv.hostPlatform.rust.rustcTarget;
  command =
    { package, test }:
    "cargo test --offline --profile release --target ${target} "
    + "--package ${pkgs.lib.escapeShellArg package} --lib ${pkgs.lib.escapeShellArg test} "
    + ''-j "$NIX_BUILD_CORES"'';
in
pkgs.lib.concatMapStringsSep "\n" command checks + "\n"
