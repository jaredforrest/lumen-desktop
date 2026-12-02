{ pkgs }:
let
  readerAtspi = import ./screen_reader_atspi.nix { inherit pkgs; };
  desktopPython = import ../../packages/python-runtime.nix { inherit pkgs; };
  readerPython = pkgs.python3.override {
    packageOverrides = final: previous: {
      inherit (desktopPython.pkgs) pygobject3 dbus-python;
      at-spi2-core = readerAtspi;
      dasbus = previous.dasbus.overrideAttrs (_: {
        src = pkgs.fetchFromGitHub {
          owner = "jaredforrest";
          repo = "dasbus";
          rev = "10b27ed31e7d867dde70ef016eafefff26d7137e";
          hash = "sha256-TWqt2nzkiJyVDygZyto540UdQHsjuFCuZjTRuMHiuec=";
        };
      });
    };
  };
in (pkgs.orca.override { python3 = readerPython; at-spi2-core = readerAtspi; }).overrideAttrs (old: {
  patches = (old.patches or [ ]) ++ [ ./orca-glib-unix.patch ];
  preFixup = (old.preFixup or "") + ''
    makeWrapperArgs+=(--prefix GI_TYPELIB_PATH : ${readerAtspi}/lib/girepository-1.0)
  '';
})
