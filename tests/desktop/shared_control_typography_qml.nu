#!/usr/bin/env nu
use typography_ink.nu ink-count

def main [] {
    let repository = ($env.FILE_PWD | path join .. .. | path expand)
    let font_config = (^nix build ($repository + '#test-owned-font-config') --no-link --print-out-paths | lines | last)
    let provider_package = (^nix build ($repository + '#test-desktop-policy-fixture') --no-link --print-out-paths | lines | last)
    let sandbox = (^mktemp -d -t lumen-shared-control-text.XXXXXX | str trim)
    cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join desktop)
    mkdir ($sandbox | path join bin)
    ln -s ($provider_package | path join bin shared_control_calendar_provider) ($sandbox | path join bin lumen-calendar)
    ln -s ($provider_package | path join bin shared_control_display_provider) ($sandbox | path join bin lumen-system-controls)
    let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
    mut identities = []
    for consumer in [Audio Brightness Date Spin CalendarEditor] {
        for mode in [light dark] {
            let output = ($sandbox | path join $'($consumer)-($mode)')
            mkdir $output
            ln -s ($sandbox | path join desktop) ($output | path join desktop)
            for directory in [home runtime state config cache data] {
                let path = ($output | path join $directory)
                mkdir $path
                ^chmod 700 $path
            }
            let cases = ([1.0 1.15 1.3 1.5] | each {|scale| [false true] | each {|small| {consumer: $consumer, mode: $mode, scale: $scale, small: $small} } } | flatten)
            (open --raw ($repository | path join tests desktop shared_control_typography_qml.qml)
                | str replace '__CASES__' ($cases | to json --raw)
                | str replace '__PALETTES__' ($palette | to json --raw)
                | str replace '__OUTPUT__' $output) | save ($output | path join fixture.qml)
            {font: $palette.font, palette: ($palette | get $mode), preferences: {reduceMotion: true}} | to json | save ($output | path join appearance.json)
            let run = (with-env {
                HOME: ($output | path join home)
                XDG_RUNTIME_DIR: ($output | path join runtime)
                XDG_STATE_HOME: ($output | path join state)
                XDG_CONFIG_HOME: ($output | path join config)
                XDG_CACHE_HOME: ($output | path join cache)
                XDG_DATA_HOME: ($output | path join data)
                PATH: ($env.PATH | prepend ($sandbox | path join bin))
                QT_QPA_PLATFORM: offscreen
                QT_QPA_PLATFORMTHEME: generic
                QT_QUICK_BACKEND: software
                QT_ACCESSIBILITY: '0'
                NO_AT_BRIDGE: '1'
                GTK_A11Y: none
                FONTCONFIG_FILE: $font_config
                LUMEN_APPEARANCE_STATE: ($output | path join appearance.json)
            } { ^timeout 40s quickshell -p ($output | path join fixture.qml) | complete })
            let log = ($run.stdout + $run.stderr)
            if $run.exit_code != 0 or ($log | str contains SHARED_TEXT_FAILURE) or ($log | str contains ReferenceError) or ($log | str contains TypeError) or ($log | str contains 'binding loop') {
                error make {msg: $'Shared control typography failed ($consumer) ($mode): ($log)'}
            }
            let receipt = ($log | lines | where {|line| $line | str contains 'SHARED_TEXT_RESULT '})
            if ($receipt | length) != 1 { error make {msg: $'Shared control result missing: ($log)'} }
            let rows = ($receipt | first | split row 'SHARED_TEXT_RESULT ' | last | from json)
            if ($rows | length) != (if $consumer == CalendarEditor {16} else {8}) { error make {msg: $'Shared control segment frame count wrong: ($rows | length)'} }
            for index in 0..(($rows | length) - 1) {
                let row = ($rows | get $index)
                let entry = $row.entry
                let identity = $'($entry.consumer):($entry.mode):($entry.scale):($entry.small):($row.phase)'
                if $identity in $identities or $row.resolvedFamily != $palette.font or $row.pixelSize <= 0 {
                    error make {msg: $'Shared control role or identity wrong: ($identity)'}
                }
                $identities = ($identities | append $identity)
                let frame_index = (if $consumer == CalendarEditor { $index / 2 | math floor | into int } else { $index })
                let frame = ($output | path join $'($frame_index)-($row.phase).png')
                if not ($frame | path exists) { error make {msg: $'Missing shared control frame: ($frame)'} }
                ink-count $frame (if $row.textOnly {null} else {$row.textBounds}) $row.color 2
            }
        }
    }
    if ($identities | length) != 96 { error make {msg: 'Shared control corpus omitted cases'} }
    rm --recursive --force $sandbox
    print 'PASS 96 production shared control typography frames with focus and painted ink'
}
