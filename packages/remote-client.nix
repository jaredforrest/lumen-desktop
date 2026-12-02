{ pkgs }:
let
  vnc = pkgs.libvncserver.overrideAttrs (old: {
    src = assert old.version == "0.9.15"; pkgs.fetchFromGitHub {
      owner = "jaredforrest";
      repo = "libvncserver";
      rev = "ac5fea4618421ac558a39a1a72fef4abdc420eab";
      hash = "sha256-xtL69u/PMjPURvJQB/t6QXEWxMg2nrQ+bzUObUwsRCo=";
    };
  });
in (pkgs.remmina.override { libvncserver = vnc; }).overrideAttrs (old: {
  src = assert old.version == "1.4.44"; pkgs.fetchzip {
    url = "https://codeload.github.com/jaredforrest/remmina/legacy.tar.gz/669b1dc56f03369ffc27c0e065841c68c94a7495";
    extension = "tar.gz";
    hash = "sha256-MCTCyC92tFP88Sqh8TbAafrU3lfvHO39BSYBIkKtwJg=";
  };
  passthru = (old.passthru or {}) // { lumenVnc = vnc; };
})
