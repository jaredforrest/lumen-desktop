{ pkgs, qt6 ? true, shell ? false }:
# Refresh the palette of already-open Qt applications when GTK's theme changes.
# Kept separate so the adapter can be validated before session-wide activation.
assert !shell || qt6;
(if qt6 then pkgs.qgnomeplatform-qt6 else pkgs.qgnomeplatform).overrideAttrs (
  old:
  {
    src =
      assert old.version == "0.8.4";
      pkgs.fetchFromGitHub {
        owner = "jaredforrest";
        repo = "QGnomePlatform";
        rev = if shell then "b0a72276f4cffac18e2a34db2b4e103eb25d4307" else "4f0072ca0a11f1a5a179ce62d2e905c9138a5a10";
        hash =
          if shell then
            "sha256-8RD32RtLYH4LZlA0uVA9MxdJyvUq9zWiNoKzuumS8Mo="
          else
            "sha256-Lizn5PbsSpmpkLgkv7DC8QDVB6Y0prD7yHGY+rp4Doo=";
      };
  }
  // pkgs.lib.optionalAttrs shell {
    # The Nixpkgs schema patch ends with three context lines from the old
    # unconditional gtk_init. Relax only that patch and verify both lookups.
    patches = builtins.tail old.patches;
    prePatch = (old.prePatch or "") + ''
      patch -p1 --fuzz=3 < ${builtins.head old.patches}
      grep -Fq 'm_gnomeDesktopSettings = g_settings_new_full(' src/common/gnomesettings.cpp
      grep -Fq 'm_settings = g_settings_new_full(' src/common/gnomesettings.cpp
    '';
  }
)
