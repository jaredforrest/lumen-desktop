#!/usr/bin/env nu
use typography_environment.nu *
use typography_ink.nu ink-count

def main [] {
    let repository = ($env.FILE_PWD | path join .. .. | path expand)
    let font_config = (package $repository 'test-owned-font-config')
    let provider_package = (package $repository 'test-desktop-policy-fixture')
    let sandbox = (^mktemp -d -t lumen-calendar-detail-text.XXXXXX | str trim)
    cp -r ($repository | path join res lumen-desktop shell) ($sandbox | path join desktop)
    private-dirs $sandbox --bin
    ln -s ($provider_package | path join bin calendar_detail_provider) ($sandbox | path join bin lumen-calendar)
    let palette = (open ($repository | path join res lumen-desktop appearance palette.json))
    mut identities = []
    for mode in [light dark] {
        for scale in [1.0 1.15 1.3 1.5] {
            for readonly in [false true] {
                let output = ($sandbox | path join $'($mode)-($scale)-($readonly)')
                mkdir $output
                private-dirs $output
                let run = (capture $repository $sandbox $output $palette
                    $font_config $mode $scale $readonly)
                $identities = (check-frames $run $output $palette $identities $mode $scale $readonly)
            }
        }
    }
    if ($identities | length) != 192 { error make {msg: 'Calendar detail corpus omitted cases'} }
    rm --recursive --force $sandbox
    print 'PASS 192 production Calendar detail typography frames with readonly states and painted ink'
}

def check-frames [run, output, palette, identities, mode, scale, readonly] {
    mut seen = $identities
    let log = ($run.stdout + $run.stderr)
    if (invalid-log $run $log DETAIL_TEXT_FAILURE) {
        error make {msg: $'Calendar detail typography failed ($mode) ($scale) ($readonly): ($log)'}
    }
    let receipt = ($log | lines | where {|line| $line | str contains 'DETAIL_TEXT_RESULT '})
    if ($receipt | length) != 1 { error make {msg: $'Calendar detail result missing: ($log)'} }
    let rows = ($receipt | first | split row 'DETAIL_TEXT_RESULT ' | last | from json)
    if ($rows | length) != 12 { error make {msg: $'Calendar detail segment expected 12 frames, got ($rows | length)'} }
    for index in 0..11 {
        let row = ($rows | get $index)
        let entry = $row.entry
        let identity = $'($entry.mode):($entry.scale):($entry.small):($entry.readonly):($row.phase)'
        if $identity in $seen or $row.resolvedFamily != $palette.font or $row.pixelSize <= 0 {
            error make {msg: $'Calendar detail role or identity wrong: ($identity)'}
        }
        $seen = ($seen | append $identity)
        let frame = ($output | path join $'(($index / 6 | math floor | into int))-($row.phase).png')
        if not ($frame | path exists) { error make {msg: $'Missing Calendar detail frame: ($frame)'} }
        ink-count $frame $row.textBounds $row.color 2
    }
    $seen
}

def capture [repository sandbox output palette font_config mode scale readonly] {
    let cases = ([false true]
        | each {|small|
            {mode: $mode, scale: $scale, readonly: $readonly, small: $small} })
    (open --raw ($repository | path join tests desktop calendar_detail_typography_qml.qml)
        | str replace '__CASES__' ($cases | to json --raw)
        | str replace '__PALETTES__' ($palette | to json --raw)
        | str replace '__OUTPUT__' $output) | save --force ($sandbox | path join fixture.qml)
    appearance $palette $mode | save --force ($output | path join appearance.json)
    let settings = (environment $output $font_config | merge {
        PATH: ($env.PATH | prepend ($sandbox | path join bin))
        LUMEN_FIXTURE_CALENDAR_READONLY: ($readonly | into string)
    })
    (with-env $settings { ^timeout 40s quickshell -p ($sandbox | path join fixture.qml) | complete })
}
