{ pkgs }:
# The desktop only needs single-file processing, never the optional web server.
(pkgs.python3Packages.rembg.override { withCli = false; }).overridePythonAttrs (old: {
  src = assert old.version == "2.0.86"; pkgs.fetchFromGitHub {
    owner = "jaredforrest";
    repo = "rembg";
    rev = "076e795f0eb79f3c22f046f97da917e6316b68a2";
    hash = "sha256-he2t0ZFA4QdcVDZK2F8jjfzzswffEOOmGL2tpf7sRIQ=";
  };
  dependencies = (old.dependencies or [ ]) ++ [ pkgs.python3Packages.click ];
  postInstall = "";
  postInstallCheck = (old.postInstallCheck or "") + ''
    "$out/bin/rembg" --version
    "$out/bin/rembg" i --help > "$TMPDIR/rembg-image-help"
    grep -q -- '--model' "$TMPDIR/rembg-image-help"
  '';
})
