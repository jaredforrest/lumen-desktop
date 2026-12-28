{ pkgs, launcher, quickshell, assets }:
let
  policy = pkgs.writeText "cache-seed-bus.conf" ''
    <busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>
    <policy context="default"><allow send_destination="*"/>
    <allow receive_sender="*"/><allow own="*"/></policy></busconfig>
  '';
  seed = import ./shell-cache-seed.nix { inherit pkgs launcher quickshell assets; };
in pkgs.runCommand "lumen-compiled-shell-cache" {
  nativeBuildInputs = [ pkgs.coreutils pkgs.findutils pkgs.diffutils pkgs.jq pkgs.dbus ];
} ''
  mkdir "$TMPDIR/cold" "$TMPDIR/warm" "$TMPDIR/copied-cache"
  runSeed() {
    env TMPDIR="$1" LOCALE_ARCHIVE=${pkgs.glibcLocales}/lib/locale/locale-archive LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8 \
    timeout --kill-after=5 60 ${pkgs.dbus}/bin/dbus-run-session --config-file ${policy} -- ${seed} "$2"
  }
  runSeed "$TMPDIR/cold" "$out"
  install -m600 "$out"/* "$TMPDIR/copied-cache/"
  snapshot() {
    (cd "$TMPDIR/copied-cache"; sha256sum *; stat --format="%n %Y %y" *)
  }
  snapshot > "$TMPDIR/before"
  runSeed "$TMPDIR/warm" "$TMPDIR/copied-cache"
  snapshot > "$TMPDIR/after"
  cmp "$TMPDIR/before" "$TMPDIR/after"
''
