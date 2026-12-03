{ pkgs, qt6 ? true }:
# Refresh the palette of already-open Qt applications when GTK's theme changes.
# Kept separate so the adapter can be validated before session-wide activation.
(if qt6 then pkgs.qgnomeplatform-qt6 else pkgs.qgnomeplatform).overrideAttrs (old: {
  src = assert old.version == "0.8.4"; pkgs.fetchFromGitHub {
    owner = "jaredforrest";
    repo = "QGnomePlatform";
    rev = "${qt[0]}";
    hash = "${qt[1]}";
  };
})
