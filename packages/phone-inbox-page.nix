# Offline review vectors must exercise exactly the document included by Cargo.
{ pkgs }:
builtins.derivation {
  name = "lumen-phone-inbox-review.html";
  system = pkgs.stdenv.hostPlatform.system;
  builder = "${pkgs.nushell}/bin/nu";
  args = [ "${./phone-inbox-page.nu}" "${../res/lumen-desktop/phone-inbox}" ];
  PATH = pkgs.lib.makeBinPath [ pkgs.typescript pkgs.rustc pkgs.stdenv.cc pkgs.coreutils pkgs.nodejs ];
}
