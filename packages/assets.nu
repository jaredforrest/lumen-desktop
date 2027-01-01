def main [source: path, wallpaper: path, mark: string, icons: string,
    quickshell: path, renderer: path, private_bus: path] {
    ^cp -r $source $env.out
    ^chmod -R u+w $env.out
    ^cp --remove-destination $wallpaper ($env.out | path join shell wallpaper.png)
    if not ($mark | is-empty) {
        ^cp --remove-destination $mark ($env.out | path join shell icons lumen.svg)
    }
    if not ($icons | is-empty) {
        ^cp -r $"($icons)/." ($env.out | path join shell reference-icons)
    }
    let scratch = ($env.TMPDIR | path join reference-icon-render)
    mkdir $scratch
    prepare-renderer $scratch
    render $scratch $private_bus $quickshell $renderer
}

def --env prepare-renderer [scratch: path] {
    for directory in [home runtime config cache state data] {
        mkdir ($scratch | path join $directory)
        ^chmod 700 ($scratch | path join $directory)
    }
    $env.HOME = ($scratch | path join home)
    $env.XDG_RUNTIME_DIR = ($scratch | path join runtime)
    $env.XDG_CONFIG_HOME = ($scratch | path join config)
    $env.XDG_CACHE_HOME = ($scratch | path join cache)
    $env.XDG_STATE_HOME = ($scratch | path join state)
    $env.XDG_DATA_HOME = ($scratch | path join data)
    $env.DBUS_SYSTEM_BUS_ADDRESS = $"unix:path=($scratch)/no-system-bus"
    $env.QT_QPA_PLATFORM = "offscreen"
    $env.QT_QPA_PLATFORMTHEME = ""
    $env.QT_QUICK_BACKEND = "software"
    $env.QT_ACCESSIBILITY = "0"
    $env.QT_LINUX_ACCESSIBILITY_ALWAYS_ON = "0"
    $env.NO_AT_BRIDGE = "1"
    $env.GTK_A11Y = "none"
    hide-env -i SWAYSOCK WAYLAND_DISPLAY DISPLAY AT_SPI_BUS_ADDRESS
}

def render [scratch: path, private_bus: path, quickshell: path, renderer: path] {
    let jobs = ($env.referenceIconCache | from json | each {|name|
        let file = ($env.out | path join shell reference-icons $name)
        {source: $file, target: $"($file).png"}
    })
    $env.LUMEN_ICON_RENDER_JOBS = ($jobs | to json --raw)
    let policy = ($scratch | path join bus.conf)
    [
        '<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>'
        '<policy context="default"><allow send_destination="*"/><allow receive_sender="*"/>'
        '<allow own="*"/></policy></busconfig>'
    ] | str join | save $policy
    let result = (^timeout 60 $private_bus --config-file $policy -- $quickshell --no-duplicate --path $renderer
        | complete)
    let log = $"($result.stdout)\n($result.stderr)"
    if ($result.exit_code != 0 or
        ($log | str contains "ICON_RENDER_FAIL") or
        not ($log | str contains $"ICON_RENDER_PASS ($jobs | length)")) {
        error make {msg: $"Reference icon cache failed:\n($log)"}
    }
}
