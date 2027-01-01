{ pkgs }:
# Keep the compatibility correction inside desktop runtimes and their tests.
pkgs.python3.override {
  packageOverrides = final: previous: {
    dbus-python = previous.dbus-python.overrideAttrs (old: {
      src = assert old.version == "1.4.0"; pkgs.fetchzip {
        url = "https://codeload.github.com/jaredforrest/dbus-python/legacy.tar.gz/"
          + "3d2feac9b9ac75a7d0253c8cd2e65e8646bcb27e";
        extension = "tar.gz";
        hash = "sha256-0W5GjLf4C7XC+7K1w7TJhBVslkr5WdA3A2cREj43eSM=";
      };
    });
    pygobject3 = previous.pygobject3.overrideAttrs (old: {
      src = assert old.version == "3.58.1"; pkgs.fetchFromGitHub {
        owner = "jaredforrest";
        repo = "pygobject";
        rev = "1b45efbd597d60983484dadd484cd9459206514a";
        hash = "sha256-f+A7gBbU2rth0DMRTJiHxK+LsV89yviM6jUI3TIZc7Y=";
      };
      nativeBuildInputs = (old.nativeBuildInputs or [ ]) ++ [ pkgs.nushell ];
      postPatch = (old.postPatch or "") + ''
        ${pkgs.nushell}/bin/nu ${./check-pygobject-test-scope.nu} .
      '';
    });
  };
}
