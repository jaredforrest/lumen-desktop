{ pkgs, launcher, quickshell, assets }:
let
  policy = pkgs.writeText "cache-seed-bus.conf" ''
    <busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>
    <policy context="default"><allow send_destination="*"/>
    <allow receive_sender="*"/><allow own="*"/></policy></busconfig>
  '';
  seed = pkgs.writeShellScript "compile-shell-cache" ''
    set -euo pipefail
    out=$1
    export HOME="$TMPDIR/home" XDG_RUNTIME_DIR="$TMPDIR/runtime"
    export XDG_CONFIG_HOME="$TMPDIR/config" XDG_DATA_HOME="$TMPDIR/data"
    export XDG_CACHE_HOME="$TMPDIR/cache" XDG_STATE_HOME="$TMPDIR/state"
    mkdir -m700 -p "$HOME" "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME/applications" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$out"
    export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$TMPDIR/no-system-bus"
    unset SWAYSOCK WAYLAND_DISPLAY DISPLAY
    unset QML_DISABLE_DISK_CACHE QML_FORCE_DISK_CACHE
    cat > "$XDG_DATA_HOME/applications/lumen-files.desktop" <<'DESKTOP'
    [Desktop Entry]
    Type=Application
    Name=Cache fixture
    Exec=false
    DESKTOP
    printf 'output HEADLESS-1 resolution 1280x720\nseat seat0 fallback true\n' > "$TMPDIR/sway.conf"
    WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
      ${pkgs.sway}/bin/sway --unsupported-gpu -c "$TMPDIR/sway.conf" > "$TMPDIR/sway.log" 2>&1 &
    compositor=$!
    shell_pid=
    trap 'test -z "$shell_pid" || kill "$shell_pid" 2>/dev/null || :; kill "$compositor" 2>/dev/null || :; wait || :' EXIT
    for attempt in {1..150}; do
      display=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' -print -quit)
      socket=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'sway-ipc*.sock' -print -quit)
      if [[ -n $display && -n $socket ]]; then break; fi
      sleep 0.1
    done
    test -n "$display" && test -n "$socket"
    ${launcher}/bin/lumen-desktop-shell --print-env0 > "$TMPDIR/launch-env"
    mapfile -d "" -t launch_env < "$TMPDIR/launch-env"
    export SWAYSOCK="$socket" WAYLAND_DISPLAY="''${display##*/}"
    env -i "''${launch_env[@]}" SWAYSOCK="$SWAYSOCK" WAYLAND_DISPLAY="$WAYLAND_DISPLAY" \
      QT_QUICK_BACKEND=software QT_ACCESSIBILITY=0 \
      QT_LINUX_ACCESSIBILITY_ALWAYS_ON=0 NO_AT_BRIDGE=1 GTK_A11Y=none \
      PIPEWIRE_REMOTE=no-pipewire PULSE_SERVER="unix:$TMPDIR/no-audio" \
      QML_DISK_CACHE_PATH="$out" LUMEN_SEARCH_ROOTS="[]" GH_CONFIG_DIR="$TMPDIR/no-github" \
      ${quickshell}/bin/quickshell --no-duplicate --path ${assets}/shell > "$TMPDIR/shell.log" 2>&1 &
    shell_pid=$!
    for attempt in {1..200}; do
      if ${quickshell}/bin/quickshell ipc --pid "$shell_pid" call desktop status > "$TMPDIR/status.json" 2> "$TMPDIR/status.err" \
          && jq -e '(.screens | length > 0) and (.referenceDock | any(.assigned))' "$TMPDIR/status.json" >/dev/null; then
        test "$(find "$out" -maxdepth 1 -type f | wc -l)" -gt 50
        exit 0
      fi
      if ! kill -0 "$shell_pid" 2>/dev/null; then cat "$TMPDIR/shell.log"; exit 1; fi
      sleep 0.1
    done
    cat "$TMPDIR/shell.log"
    cat "$TMPDIR/status.json" "$TMPDIR/status.err"
    exit 1
  '';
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
