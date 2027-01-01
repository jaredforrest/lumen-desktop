#!/usr/bin/env nu
use typography_environment.nu *
use typography_ink.nu ink-count

def main [] {
    let repository = ($env.FILE_PWD | path join .. .. | path expand)
    let font_config = (package $repository 'test-owned-font-config')
    let provider_package = (package $repository 'test-desktop-policy-fixture')
    let sandbox = (^mktemp -d -t lumen-shared-control-text.XXXXXX | str trim)
    cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join desktop)
    mkdir ($sandbox | path join bin)
    ln -s ($provider_package | path join bin shared_control_calendar_provider) ($sandbox | path join bin lumen-calendar)
    let provider = ($provider_package | path join bin shared_control_display_provider)
    ln -s $provider ($sandbox | path join bin lumen-system-controls)
    let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
    mut identities = []
    for consumer in [Audio Brightness Date Spin CalendarEditor] {
        for mode in [light dark] {
            let output = ($sandbox | path join $'($consumer)-($mode)')
            mkdir $output
            ln -s ($sandbox | path join desktop) ($output | path join desktop)
            private-dirs $output
            let run = (capture $repository $sandbox $output $palette
                $font_config $consumer $mode)
            $identities = (check-frames $run $output $palette $identities $consumer $mode)
        }
    }
    if ($identities | length) != 96 { error make {msg: 'Shared control corpus omitted cases'} }
    rm --recursive --force $sandbox
    print 'PASS 96 production shared control typography frames with focus and painted ink'
}

def check-frames [run, output, palette, identities, consumer, mode] {
    mut seen = $identities
    let log = ($run.stdout + $run.stderr)
    if (invalid-log $run $log SHARED_TEXT_FAILURE) {
        error make {msg: $'Shared control typography failed ($consumer) ($mode): ($log)'}
    }
    let receipt = ($log | lines | where {|line| $line | str contains 'SHARED_TEXT_RESULT '})
    if ($receipt | length) != 1 { error make {msg: $'Shared control result missing: ($log)'} }
    let rows = ($receipt | first | split row 'SHARED_TEXT_RESULT ' | last | from json)
    if ($rows | length) != (if $consumer == CalendarEditor {16} else {8}) {
        error make {msg: $'Shared control segment frame count wrong: ($rows | length)'}
    }
    for index in 0..(($rows | length) - 1) {
        let row = ($rows | get $index)
        let entry = $row.entry
        let identity = $'($entry.consumer):($entry.mode):($entry.scale):($entry.small):($row.phase)'
        if $identity in $seen or $row.resolvedFamily != $palette.font or $row.pixelSize <= 0 {
            error make {msg: $'Shared control role or identity wrong: ($identity)'}
        }
        $seen = ($seen | append $identity)
        let frame_index = (if $consumer == CalendarEditor { $index / 2 | math floor | into int } else { $index })
        let frame = ($output | path join $'($frame_index)-($row.phase).png')
        if not ($frame | path exists) { error make {msg: $'Missing shared control frame: ($frame)'} }
        ink-count $frame (if $row.textOnly {null} else {$row.textBounds}) $row.color 2
    }
    $seen
}

def capture [repository sandbox output palette font_config consumer mode] {
    let cases = ([1.0 1.15 1.3 1.5]
        | each {|scale| [false true]
        | each {|small|
            {consumer: $consumer, mode: $mode, scale: $scale, small: $small}
        } } | flatten)
    (open --raw ($repository | path join tests desktop shared_control_typography_qml.qml)
        | str replace '__CASES__' ($cases | to json --raw)
        | str replace '__PALETTES__' ($palette | to json --raw)
        | str replace '__OUTPUT__' $output) | save ($output | path join fixture.qml)
    appearance $palette $mode | save ($output | path join appearance.json)
    let settings = (environment $output $font_config | merge {
        PATH: ($env.PATH | prepend ($sandbox | path join bin))
    })
    (with-env $settings { ^timeout 40s quickshell -p ($output | path join fixture.qml) | complete })
}
