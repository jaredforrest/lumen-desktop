export def package [repository: path, name: string] {
    ^nix build ($repository + '#' + $name) --no-link --print-out-paths | lines | last
}

export def private-dirs [root: path, --bin] {
    let directories = [home runtime state config cache data]
    for directory in (if $bin { $directories | append bin } else { $directories }) {
        let path = ($root | path join $directory)
        mkdir $path
        ^chmod 700 $path
    }
}

export def environment [root: path, font?: path] {
    let base = {
        HOME: ($root | path join home)
        XDG_RUNTIME_DIR: ($root | path join runtime)
        XDG_STATE_HOME: ($root | path join state)
        XDG_CONFIG_HOME: ($root | path join config)
        XDG_CACHE_HOME: ($root | path join cache)
        XDG_DATA_HOME: ($root | path join data)
        QT_QPA_PLATFORM: offscreen
        QT_QPA_PLATFORMTHEME: generic
        QT_QUICK_BACKEND: software
        QT_ACCESSIBILITY: '0'
        NO_AT_BRIDGE: '1'
        GTK_A11Y: none
        LUMEN_APPEARANCE_STATE: ($root | path join appearance.json)
    }
    if $font == null { $base } else { $base | insert FONTCONFIG_FILE $font }
}

export def appearance [palette: record, mode: string = 'light'] {
    {font: $palette.font, palette: ($palette | get $mode), preferences: {reduceMotion: true}} | to json
}

export def invalid-log [run: record, log: string, failure: string] {
    $run.exit_code != 0 or ([$failure ReferenceError TypeError 'binding loop'] | any {|s| $log | str contains $s })
}

export def frame-grid [small: record, large: record] {
    [light dark] | each {|mode|
        [$small $large] | each {|size|
            [1.0 1.15 1.3 1.5] | each {|scale|
                {mode: $mode, width: $size.width, height: $size.height, scale: $scale}
            }
        } | flatten
    } | flatten
}
