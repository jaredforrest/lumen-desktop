def seed [executable: path, policy: path, tmp: path, output: path] {
    let cfg = {
        LANG: en_US.UTF-8, LC_ALL: en_US.UTF-8, TMPDIR: $tmp,
        HOME: ($tmp | path join home), XDG_RUNTIME_DIR: ($tmp | path join runtime),
        XDG_CONFIG_HOME: ($tmp | path join config), XDG_DATA_HOME: ($tmp | path join data),
        XDG_CACHE_HOME: ($tmp | path join cache), XDG_STATE_HOME: ($tmp | path join state),
        DBUS_SYSTEM_BUS_ADDRESS: $"unix:path=($tmp)/no-system-bus"
    }
    ^mkdir -p -m700 $tmp $output $cfg.HOME $cfg.XDG_RUNTIME_DIR $cfg.XDG_CONFIG_HOME $cfg.XDG_CACHE_HOME
    let apps = ($cfg.XDG_DATA_HOME | path join applications)
    ^mkdir -p -m700 $apps $cfg.XDG_STATE_HOME
    "[Desktop Entry]\nType=Application\nName=Cache fixture\nExec=false\n" | save ($apps | path join lumen-files.desktop)
    cd $tmp
    hide-env --ignore-errors SWAYSOCK WAYLAND_DISPLAY DISPLAY QML_DISABLE_DISK_CACHE QML_FORCE_DISK_CACHE
    with-env $cfg {
        ^timeout --kill-after=5 60 dbus-run-session --config-file $policy -- $executable $output
    }
}

def snapshot [directory: path] {
    let files = (glob ($directory | path join '*') | sort)
    { hashes: (^sha256sum ...$files), timestamps: (^stat '--format=%n %Y %y' ...$files) }
}

def main [source: path, policy: path] {
    let tmp = $env.TMPDIR
    let executable = ($tmp | path join seed)
    ^rustc --edition=2024 -Dwarnings $source -o $executable
    seed $executable $policy ($tmp | path join cold) $env.out
    let copy = ($tmp | path join copied-cache)
    mkdir $copy
    ^install -m600 ...(glob ($env.out | path join '*')) $copy
    let before = (snapshot $copy)
    seed $executable $policy ($tmp | path join warm) $copy
    if $before != (snapshot $copy) { error make {msg: 'Warm launch modified the compiled QML cache'} }
}
